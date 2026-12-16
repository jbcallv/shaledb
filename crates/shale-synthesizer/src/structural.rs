use crate::plan::{ColumnMap, ColumnSource, ExtractionPlan, TotalCheck};
use crate::Synthesizer;
use shale_connectors::{template_signature, RawCell, RawSheet};
use shale_types::{parse_currency, parse_value, ColumnSpec, DataType, Result, Schema, ShaleError};

const DEFAULT_SKIP_KEYWORDS: &[&str] = &["total", "subtotal", "grand total", "summary", "billable hours"];
const DEFAULT_END_MARKERS: &[&str] = &[
    "total",
    "grand total",
    "total:",
    "billable hours",
    "total hours",
    "net total",
];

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
        if text_cells == 0 {
            continue;
        }

        let mut matched = 0i32;
        for col_spec in &schema.columns {
            if row.iter().any(|c| {
                let txt = c.as_text();
                let t = txt.trim();
                let is_kv = t.split_once(':').is_some_and(|(_, v)| !v.trim().is_empty());
                !is_kv && header_score(t, &col_spec.name) >= 50
            }) {
                matched += 100;
            }
        }
        let multi_col_bonus = if text_cells >= 2 { 30 } else { 0 };
        let next_has_data = sheet
            .rows
            .get(r + 1)
            .map_or(0, |nr| nr.iter().filter(|c| !c.is_empty()).count() as i32 * 5);
        let score = matched + multi_col_bonus + (text_cells as i32 * 4) + next_has_data - (r as i32);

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
        let table_hit = best_matching_col(sheet, header_row, row, spec);
        let meta_hit = find_metadata_anchor(sheet, header_row, spec);

        match (table_hit, meta_hit) {
            (Some((col, t_score)), Some((anchor, m_score))) if m_score > t_score => {
                let _ = col;
                mapped.push(anchor);
            }
            (Some((col, _)), _) => mapped.push(ColumnMap {
                source: ColumnSource::TableCol(col),
                source_header: row[col].as_text().trim().to_string(),
                target_name: spec.name.clone(),
                dtype: spec.dtype,
                nullable: spec.nullable,
            }),
            (None, Some((anchor, _))) => mapped.push(anchor),
            (None, None) => {
                return Err(ShaleError::Synthesis(format!(
                    "cannot map column '{}' in '{}'",
                    spec.name, sheet.sheet_name
                )));
            }
        }
    }
    Ok(mapped)
}

fn best_matching_col(sheet: &RawSheet, header_row: usize, row: &[RawCell], spec: &ColumnSpec) -> Option<(usize, i32)> {
    row.iter()
        .enumerate()
        .filter_map(|(idx, cell)| {
            let text = cell.as_text();
            let base = header_score(&text, &spec.name);
            if base < 40 {
                return None;
            }
            let type_ok = sample_col_matches_type(sheet, header_row + 1, idx, spec);
            let score = if type_ok { base } else { base - 50 };
            (score >= 40).then_some((idx, score))
        })
        .max_by_key(|(_, score)| *score)
}

fn sample_col_matches_type(sheet: &RawSheet, start_row: usize, col: usize, spec: &ColumnSpec) -> bool {
    let is_text_label = matches!(spec.dtype, DataType::String)
        && ["name", "vendor", "company", "client", "details", "notes", "description"]
            .iter()
            .any(|kw| spec.name.to_ascii_lowercase().contains(kw));
    let mut checked = 0;
    let mut non_numeric_text = 0;

    for row in sheet.rows.iter().skip(start_row).take(15) {
        let Some(cell) = row.get(col) else { continue };
        if cell.is_empty() {
            continue;
        }
        checked += 1;
        let text = cell.as_text();
        if is_text_label {
            if parse_currency(text.trim()).is_none() {
                non_numeric_text += 1;
            }
        } else if parse_value(&text, spec.dtype).is_some_and(|v| !v.is_null()) {
            return true;
        }
        if checked >= 5 {
            break;
        }
    }
    if checked == 0 {
        return true;
    }
    if is_text_label {
        non_numeric_text > 0
    } else {
        false
    }
}

fn find_metadata_anchor(sheet: &RawSheet, header_row: usize, spec: &ColumnSpec) -> Option<(ColumnMap, i32)> {
    for (r, row) in sheet.rows.iter().enumerate().take(header_row) {
        for (c, cell) in row.iter().enumerate() {
            let text = cell.as_text();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((key, val)) = trimmed.split_once(':') {
                let score = header_score(key, &spec.name);
                let v_trim = val.trim();
                if score >= 60 && !v_trim.is_empty() && parse_value(v_trim, spec.dtype).is_some() {
                    return Some((
                        ColumnMap {
                            source: ColumnSource::Metadata {
                                row: r,
                                col: c,
                                strip_prefix: Some(format!("{key}:")),
                                range_part: None,
                            },
                            source_header: key.trim().to_string(),
                            target_name: spec.name.clone(),
                            dtype: spec.dtype,
                            nullable: spec.nullable,
                        },
                        score,
                    ));
                }
                if let Some((part, range_score)) = match_range_metadata(key, v_trim, spec) {
                    return Some((
                        ColumnMap {
                            source: ColumnSource::Metadata {
                                row: r,
                                col: c,
                                strip_prefix: Some(format!("{key}:")),
                                range_part: Some(part),
                            },
                            source_header: key.trim().to_string(),
                            target_name: spec.name.clone(),
                            dtype: spec.dtype,
                            nullable: spec.nullable,
                        },
                        range_score,
                    ));
                }
                if score >= 60
                    && let Some(vc) = find_adjacent_value(row, c + 1, spec.dtype)
                {
                    return Some((
                        ColumnMap {
                            source: ColumnSource::Metadata {
                                row: r,
                                col: vc,
                                strip_prefix: None,
                                range_part: None,
                            },
                            source_header: key.trim().to_string(),
                            target_name: spec.name.clone(),
                            dtype: spec.dtype,
                            nullable: spec.nullable,
                        },
                        score,
                    ));
                }
            } else {
                let score = header_score(trimmed, &spec.name);
                if score >= 80 {
                    if let Some(vr) = find_below_value(sheet, r + 1, header_row, c, spec.dtype) {
                        return Some((
                            ColumnMap {
                                source: ColumnSource::Metadata {
                                    row: vr,
                                    col: c,
                                    strip_prefix: None,
                                    range_part: None,
                                },
                                source_header: trimmed.to_string(),
                                target_name: spec.name.clone(),
                                dtype: spec.dtype,
                                nullable: spec.nullable,
                            },
                            score,
                        ));
                    }
                    if let Some(vc) = find_adjacent_value(row, c + 1, spec.dtype) {
                        return Some((
                            ColumnMap {
                                source: ColumnSource::Metadata {
                                    row: r,
                                    col: vc,
                                    strip_prefix: None,
                                    range_part: None,
                                },
                                source_header: trimmed.to_string(),
                                target_name: spec.name.clone(),
                                dtype: spec.dtype,
                                nullable: spec.nullable,
                            },
                            score,
                        ));
                    }
                }
            }
        }
    }
    None
}

fn match_range_metadata(key: &str, val: &str, spec: &ColumnSpec) -> Option<(u8, i32)> {
    let (left, right) = split_range_pair(val)?;
    if parse_value(left, spec.dtype).is_none() || parse_value(right, spec.dtype).is_none() {
        return None;
    }
    let name_lower = spec.name.to_ascii_lowercase();
    let part = if name_lower.contains("start") || name_lower.contains("from") || name_lower.contains("begin") {
        0
    } else if name_lower.contains("end") || name_lower.contains("thru") || name_lower.contains("through") {
        1
    } else {
        return None;
    };
    let key_score = header_score(key, &spec.name).max(55);
    Some((part, key_score))
}

fn split_range_pair(val: &str) -> Option<(&str, &str)> {
    for sep in [" - ", " – ", " — ", " to ", " .. "] {
        if let Some((a, b)) = val.split_once(sep) {
            return Some((a.trim(), b.trim()));
        }
    }
    None
}

fn find_adjacent_value(row: &[RawCell], start_col: usize, dtype: DataType) -> Option<usize> {
    for (vc, cell) in row.iter().enumerate().skip(start_col) {
        if cell.is_empty() {
            continue;
        }
        if parse_value(&cell.as_text(), dtype).is_some_and(|v| !v.is_null()) {
            return Some(vc);
        }
    }
    None
}

fn find_below_value(sheet: &RawSheet, start_row: usize, limit_row: usize, col: usize, dtype: DataType) -> Option<usize> {
    for r in start_row..limit_row {
        let cell = sheet.cell(r, col);
        if cell.is_empty() {
            continue;
        }
        if parse_value(&cell.as_text(), dtype).is_some_and(|v| !v.is_null()) {
            return Some(r);
        }
        break;
    }
    None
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
        .filter(|tok| {
            h_tokens.iter().any(|ht| {
                ht == *tok || (ht.len() >= 3 && tok.len() >= 3 && (ht.starts_with(*tok) || tok.starts_with(*ht)))
            })
        })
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
            let ColumnSource::TableCol(src_col) = col.source else { continue };
            if !matches!(col.dtype, DataType::Currency | DataType::Float | DataType::Int) {
                continue;
            }
            if row.get(src_col).and_then(parse_numeric_cell).is_some() {
                checks.push(TotalCheck {
                    target_col: col.target_name.clone(),
                    cell_col: src_col,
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
