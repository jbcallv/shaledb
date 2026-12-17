use crate::sheet::{RawCell, RawSheet};
use lopdf::content::Content;
use lopdf::Document;

struct TextSpan {
    x: f32,
    y: f32,
    text: String,
}

const MAX_PDF_SPANS_PER_PAGE: usize = 50_000;

pub fn extract_spatial_tables(bytes: &[u8], source_uri: &str, content_hash: &str) -> Vec<RawSheet> {
    let Ok(doc) = Document::load_mem(bytes) else { return Vec::new() };
    let mut tables = Vec::new();

    for (page_num, page_id) in doc.get_pages().into_iter().take(1_000) {
        let Ok(raw_content) = doc.get_page_content(page_id) else { continue };
        let Ok(content) = Content::decode(&raw_content) else { continue };
        let (spans, garbled) = collect_spans(&content);
        if spans.len() > MAX_PDF_SPANS_PER_PAGE || (garbled > 0 && garbled * 10 >= spans.len()) {
            continue;
        }
        let grid = cluster_to_grid(spans);
        let max_w = grid.iter().map(Vec::len).max().unwrap_or(0);
        if grid.len() >= 2 && (2..=512).contains(&max_w) {
            tables.push(RawSheet {
                source_uri: source_uri.to_string(),
                content_hash: content_hash.to_string(),
                sheet_name: format!("pdf_table_p{page_num}"),
                rows: grid,
            });
        }
    }
    tables
}

fn collect_spans(content: &Content) -> (Vec<TextSpan>, usize) {
    let mut spans = Vec::new();
    let mut garbled = 0usize;
    let (mut x, mut y) = (0.0f32, 0.0f32);

    for op in &content.operations {
        match op.operator.as_str() {
            "BT" => {
                x = 0.0;
                y = 0.0;
            }
            "Tm" if op.operands.len() >= 6 => {
                x = as_f32(&op.operands[4]).unwrap_or(x);
                y = as_f32(&op.operands[5]).unwrap_or(y);
            }
            "Td" | "TD" if op.operands.len() >= 2 => {
                x += as_f32(&op.operands[0]).unwrap_or(0.0);
                y += as_f32(&op.operands[1]).unwrap_or(0.0);
            }
            "Tj" => {
                if let Some(s) = op.operands.first().and_then(pdf_str) {
                    push_span(&mut spans, &mut garbled, x, y, s);
                }
            }
            "TJ" => {
                if let Some(arr) = op.operands.first().and_then(|o| o.as_array().ok()) {
                    let s: String = arr.iter().filter_map(pdf_str).collect();
                    push_span(&mut spans, &mut garbled, x, y, s);
                }
            }
            _ => {}
        }
    }
    (spans, garbled)
}

fn push_span(spans: &mut Vec<TextSpan>, garbled: &mut usize, x: f32, y: f32, text: String) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    if trimmed.chars().any(|c| c == '\0' || c == '\u{FFFD}' || (c.is_control() && !c.is_whitespace())) {
        *garbled += 1;
        return;
    }
    spans.push(TextSpan { x, y, text: trimmed.to_string() });
}

fn cluster_to_grid(mut spans: Vec<TextSpan>) -> Vec<Vec<RawCell>> {
    if spans.is_empty() {
        return Vec::new();
    }
    spans.sort_by(|a, b| b.y.total_cmp(&a.y).then_with(|| a.x.total_cmp(&b.x)));

    let mut row_buckets: Vec<(f32, Vec<TextSpan>)> = Vec::new();
    for sp in spans {
        if let Some(bucket) = row_buckets.last_mut().filter(|(ry, _)| (*ry - sp.y).abs() <= 4.0) {
            bucket.1.push(sp);
        } else {
            row_buckets.push((sp.y, vec![sp]));
        }
    }

    let mut xs: Vec<f32> = row_buckets
        .iter()
        .flat_map(|(_, row)| row.iter().map(|s| s.x))
        .collect();
    xs.sort_by(f32::total_cmp);

    let mut col_anchors = Vec::new();
    for x in xs {
        if col_anchors.last().is_none_or(|&prev: &f32| (x - prev).abs() > 24.0) {
            col_anchors.push(x);
        }
    }
    if col_anchors.len() < 2 {
        return Vec::new();
    }

    let mut grid = Vec::with_capacity(row_buckets.len());
    for (_, mut row_spans) in row_buckets {
        row_spans.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut cells = vec![RawCell::Empty; col_anchors.len()];
        for sp in row_spans {
            let col_idx = col_anchors
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (*a - sp.x).abs().total_cmp(&(*b - sp.x).abs()))
                .map_or(0, |(i, _)| i);
            match &mut cells[col_idx] {
                RawCell::Empty => cells[col_idx] = RawCell::Str(sp.text),
                RawCell::Str(existing) => {
                    existing.push(' ');
                    existing.push_str(&sp.text);
                }
                _ => {}
            }
        }
        if cells.iter().filter(|c| !c.is_empty()).count() >= 2 {
            grid.push(cells);
        }
    }
    grid
}

fn as_f32(obj: &lopdf::Object) -> Option<f32> {
    match obj {
        lopdf::Object::Real(v) => Some(*v),
        lopdf::Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}

fn pdf_str(obj: &lopdf::Object) -> Option<String> {
    let bytes = obj.as_str().ok()?;
    Some(String::from_utf8_lossy(bytes).into_owned())
}
