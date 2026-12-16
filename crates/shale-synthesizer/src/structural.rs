use crate::plan::{ColumnMap, ExtractionPlan, TotalCheck};
use crate::Synthesizer;
use shale_connectors::{template_signature, RawCell, RawSheet};
use shale_types::{parse_currency, ColumnSpec, DataType, Result, Schema, ShaleError};

const DEFAULT_SKIP_KEYWORDS: &[&str] = &["total", "subtotal", "grand total", "summary"];
const DEFAULT_END_MARKERS: &[&str] = &["total", "grand total", "total:"];

pub struct StructuralSynthesizer;

impl Synthesizer for StructuralSynthesizer {
    fn synthesize(&self, sheet: &RawSheet, schema: &Schema) -> Result<ExtractionPlan> {
        let header_row = find_header_row(sheet, schema)?;
        let columns = map_columns(sheet, header_row, schema)?;
        let data_start_row = find_data_start(sheet, header_row);
        let total_checks = detect_total_checks(sheet, data_start_row, &columns);

        Ok(ExtractionPlan {
            template_id: template_signature(sheet),
            header_row,
            data_start_row,
            columns,
            skip_keywords: DEFAULT_SKIP_KEYWORDS.iter().map(|s| (*s).to_string()).collect(),
            end_markers: DEFAULT_END_MARKERS.iter().map(|s| (*s).to_string()).collect(),
            total_checks,
        })
    }
}

fn find_header_row(sheet: &RawSheet, schema: &Schema) -> Result<usize> {
    let limit = sheet.rows.len().min(30);
    let mut best: Option<(usize, i32)> = None;

    for r in 0..limit {
        let row = &sheet.rows[r];
        let text_cells = row
            .iter()
            .filter(|c| matches!(c, RawCell::Str(s) if !s.trim().is_empty()))
            .count();
        if text_cells < schema.columns.len().min(2) && text_cells == 0 {
            continue;
        }

        let mut matched = 0i32;
        for col_spec in &schema.columns {
            if row.iter().any(|c| header_score(&c.as_text(), &col_spec.name) >= 50) {
                matched += 100;
            }
        }
        let next_has_data = sheet
            .rows
            .get(r + 1)
            .map_or(0, |nr| nr.iter().filter(|c| !c.is_empty()).count() as i32 * 5);
        let score = matched + (text_cells as i32 * 4) + next_has_data - (r as i32);

        if best.is_none_or(|(_, b)| score > b) {
            best = Some((r, score));
        }
    }

    best.filter(|(_, score)| *score >= 50)
        .map(|(r, _)| r)
        .ok_or_else(|| ShaleError::Synthesis(format!("no matching header row in '{}'", sheet.sheet_name)))
}

fn map_columns(sheet: &RawSheet, header_row: usize, schema: &Schema) -> Result<Vec<ColumnMap>> {
    let row = &sheet.rows[header_row];
    let mut mapped = Vec::with_capacity(schema.columns.len());

    for spec in &schema.columns {
        let col = best_matching_col(row, spec).ok_or_else(|| {
            ShaleError::Synthesis(format!("cannot map column '{}' in '{}'", spec.name, sheet.sheet_name))
        })?;
        mapped.push(ColumnMap {
            source_col: col,
            source_header: row[col].as_text().trim().to_string(),
            target_name: spec.name.clone(),
            dtype: spec.dtype,
            nullable: spec.nullable,
        });
    }
    Ok(mapped)
}

fn best_matching_col(row: &[RawCell], spec: &ColumnSpec) -> Option<usize> {
    row.iter()
        .enumerate()
        .filter_map(|(idx, cell)| {
            let text = cell.as_text();
            let score = header_score(&text, &spec.name);
            (score >= 40).then_some((idx, score))
        })
        .max_by_key(|(_, score)| *score)
        .map(|(idx, _)| idx)
}

pub fn header_score(raw_header: &str, target_name: &str) -> i32 {
    let h = normalize_ident(raw_header);
    let t = normalize_ident(target_name);
    if h.is_empty() || t.is_empty() {
        return 0;
    }
    if h == t {
        return 100;
    }
    let h_tokens: Vec<&str> = h.split('_').filter(|s| !s.is_empty()).collect();
    let t_tokens: Vec<&str> = t.split('_').filter(|s| !s.is_empty()).collect();
    let overlap = t_tokens
        .iter()
        .filter(|tok| h_tokens.iter().any(|ht| ht == *tok || ht.starts_with(*tok) || tok.starts_with(*ht)))
        .count();

    if overlap == t_tokens.len() {
        90
    } else if overlap > 0 {
        40 + (overlap as i32 * 20)
    } else if h.contains(&t) || t.contains(&h) {
        50
    } else {
        0
    }
}

fn normalize_ident(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_sep = true;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn find_data_start(sheet: &RawSheet, header_row: usize) -> usize {
    let mut r = header_row + 1;
    while r < sheet.rows.len() && sheet.non_empty_count(r) == 0 {
        r += 1;
    }
    r
}

fn detect_total_checks(sheet: &RawSheet, data_start_row: usize, columns: &[ColumnMap]) -> Vec<TotalCheck> {
    let mut checks = Vec::new();
    for row in sheet.rows.iter().skip(data_start_row) {
        if !row.iter().any(|c| is_end_marker(&c.as_text())) {
            continue;
        }
        checks.clear();
        for col in columns {
            if !matches!(col.dtype, DataType::Currency | DataType::Float | DataType::Int) {
                continue;
            }
            if row.get(col.source_col).and_then(parse_numeric_cell).is_some() {
                checks.push(TotalCheck {
                    target_col: col.target_name.clone(),
                    cell_col: col.source_col,
                });
            }
        }
    }
    checks
}

fn is_end_marker(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    DEFAULT_END_MARKERS.iter().any(|m| lower == *m || lower.starts_with(m))
}

fn parse_numeric_cell(cell: &RawCell) -> Option<f64> {
    match cell {
        RawCell::Int(i) => Some(*i as f64),
        RawCell::Float(f) => Some(*f),
        RawCell::Str(s) => parse_currency(s),
        _ => None,
    }
}
