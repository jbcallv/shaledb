use crate::classifier::{classify_row, locate_footer_block, RowKind};
use crate::concepts::semantic_header_score;
use crate::plan::{ColumnMap, ColumnSource, ExtractionPlan, TotalCheck};
use crate::Synthesizer;
use shale_connectors::{template_signature, RawCell, RawSheet};
use shale_types::{parse_currency, parse_value, ColumnSpec, DataType, Result, Schema, ShaleError};
use std::collections::{HashMap, HashSet};

const SCORE_EXACT: i32 = 100;
const SCORE_ALL_TOKENS: i32 = 85;
const SCORE_PARTIAL_BASE: i32 = 40;
const SCORE_PARTIAL_SPAN: i32 = 30;
const SCORE_SUBSTRING: i32 = 50;
const SCORE_TYPE_PENALTY: i32 = 50;
const SCORE_HINT_BONUS: i32 = 120;
const SCORE_EXACT_HINT: i32 = 200;
const SCORE_MIN_ACCEPT: i32 = 40;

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
            skip_keywords: Vec::new(),
            end_markers: Vec::new(),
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
            let needle = col_spec.source_hint.as_deref().unwrap_or(&col_spec.name);
            let exact_hint = col_spec.source_hint.is_some();
            if let Some(best_cell) = row
                .iter()
                .filter_map(|c| {
                    let txt = c.as_text();
                    let t = txt.trim();
                    let is_kv = t.split_once(':').is_some_and(|(_, v)| !v.trim().is_empty());
                    if is_kv {
                        return None;
                    }
                    let sc = header_score(t, needle);
                    (sc >= 45).then_some((t.eq_ignore_ascii_case(needle.trim()), sc))
                })
                .max_by_key(|(ex, sc)| (*ex, *sc))
            {
                matched += if exact_hint && best_cell.0 { 200 } else { 100 };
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
    let n = schema.columns.len();
    let mut resolved: Vec<Option<ColumnMap>> = vec![None; n];
    let mut meta_hits: Vec<Option<(ColumnMap, i32)>> = vec![None; n];
    let mut candidates: Vec<(i32, usize, usize)> = Vec::new();

    for (spec_idx, spec) in schema.columns.iter().enumerate() {
        let mut col_cands = scored_table_cols(sheet, header_row, row, spec);
        let meta = if spec.source_hint.is_some() && !col_cands.is_empty() {
            None
        } else {
            find_metadata_anchor(sheet, header_row, spec)
        };
        let best_table_score = col_cands.first().map_or(i32::MIN, |(_, s)| *s);
        if let Some((anchor, m_score)) = meta
            && (col_cands.is_empty() || m_score > best_table_score)
        {
            meta_hits[spec_idx] = Some((anchor, m_score));
        }
        for (col_idx, score) in col_cands.drain(..) {
            candidates.push((score, spec_idx, col_idx));
        }
    }

    // Assign metadata wins first, then greedily assign table columns one-to-one by descending score.
    for (spec_idx, hit) in meta_hits.into_iter().enumerate() {
        if let Some((anchor, _)) = hit {
            resolved[spec_idx] = Some(anchor);
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    let mut used_cols = HashSet::new();
    for (_, spec_idx, col_idx) in candidates {
        if resolved[spec_idx].is_some() || used_cols.contains(&col_idx) {
            continue;
        }
        used_cols.insert(col_idx);
        let spec = &schema.columns[spec_idx];
        resolved[spec_idx] = Some(ColumnMap {
            source: ColumnSource::TableCol(col_idx),
            source_header: row[col_idx].as_text().trim().to_string(),
            target_name: spec.name.clone(),
            dtype: spec.dtype,
            nullable: spec.nullable,
        });
    }

    let avail = sheet_headers_preview(sheet);
    resolved
        .into_iter()
        .enumerate()
        .map(|(idx, opt)| {
            opt.ok_or_else(|| {
                ShaleError::Synthesis(format!(
                    "cannot map column '{}' in '{}' (headers: [{}])",
                    schema.columns[idx].name,
                    sheet.sheet_name,
                    avail.join(", ")
                ))
            })
        })
        .collect()
}

fn scored_table_cols(sheet: &RawSheet, header_row: usize, row: &[RawCell], spec: &ColumnSpec) -> Vec<(usize, i32)> {
    let needle = spec.source_hint.as_deref().unwrap_or(&spec.name);
    let hint_bonus = if spec.source_hint.is_some() { SCORE_HINT_BONUS } else { 0 };

    let mut out: Vec<(usize, i32)> = row
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| {
            let text = cell.as_text();
            let trimmed = text.trim();
            let exact = trimmed.eq_ignore_ascii_case(needle.trim());
            let base = header_score(&text, needle);
            if base < SCORE_MIN_ACCEPT && !(exact && spec.source_hint.is_some()) {
                return None;
            }
            let type_ok = sample_col_matches_type(sheet, header_row + 1, idx, spec);
            let raw_score = base + if exact && spec.source_hint.is_some() { SCORE_EXACT_HINT } else if base >= SCORE_MIN_ACCEPT { hint_bonus } else { 0 };
            let penalty = if (exact && spec.source_hint.is_some()) || type_ok { 0 } else { SCORE_TYPE_PENALTY };
            let score = raw_score - penalty;
            (score >= SCORE_MIN_ACCEPT).then_some((idx, score))
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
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
    let needle = spec.source_hint.as_deref().unwrap_or(&spec.name);
    for (r, row) in sheet.rows.iter().enumerate().take(header_row) {
        for (c, cell) in row.iter().enumerate() {
            let text = cell.as_text();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((key, val)) = trimmed.split_once(':') {
                let score = header_score(key, needle);
                let v_trim = val.trim();
                if score >= 50 && !v_trim.is_empty() && parse_value(v_trim, spec.dtype).is_some() {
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
                if score >= 50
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
                let score = header_score(trimmed, needle);
                if score >= 55 {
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
    let key_norm = normalize_ident(key);
    let is_range_key = key_norm.split('_').any(|w| matches!(w, "date" | "dates" | "period" | "range" | "week" | "term"));
    if !is_range_key {
        return None;
    }
    let (left, right) = split_range_pair(val)?;
    if parse_value(left, spec.dtype).is_none() || parse_value(right, spec.dtype).is_none() {
        return None;
    }
    let name_norm = normalize_ident(&spec.name);
    let part = if name_norm.split('_').any(|w| matches!(w, "start" | "from" | "begin")) {
        0
    } else if name_norm.split('_').any(|w| matches!(w, "end" | "thru" | "through")) {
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
    let rt = raw_header.trim();
    let tt = target_name.trim();
    if !rt.is_empty() && rt.eq_ignore_ascii_case(tt) {
        return SCORE_EXACT;
    }
    let h = normalize_ident(raw_header);
    let t = normalize_ident(target_name);
    if h.is_empty() || t.is_empty() {
        return 0;
    }
    if h == t {
        return SCORE_EXACT;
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

    if overlap == t_tokens.len() && overlap == h_tokens.len() {
        SCORE_ALL_TOKENS + 5
    } else if overlap == t_tokens.len() {
        SCORE_ALL_TOKENS
    } else if overlap > 0 {
        let denom = t_tokens.len().max(h_tokens.len()).max(1);
        SCORE_PARTIAL_BASE + ((overlap * SCORE_PARTIAL_SPAN as usize) / denom) as i32
    } else if h.contains(&t) || t.contains(&h) {
        SCORE_SUBSTRING
    } else {
        semantic_header_score(raw_header, target_name)
    }
}

pub fn sheet_headers_preview(sheet: &RawSheet) -> Vec<String> {
    let header_row = detect_unlabeled_header_row(sheet).unwrap_or(0);
    let Some(row) = sheet.rows.get(header_row) else {
        return Vec::new();
    };
    row.iter()
        .map(|c| c.as_text().trim().to_string())
        .filter(|s| !s.is_empty())
        .take(16)
        .collect()
}

pub fn infer_sheet_schema(sheet: &RawSheet) -> Schema {
    let Some(header_row) = detect_unlabeled_header_row(sheet) else {
        return Schema::new(Vec::new());
    };
    let Some(headers) = sheet.rows.get(header_row) else {
        return Schema::new(Vec::new());
    };

    let data_start = find_data_start(sheet, header_row);
    let footer = locate_footer_block(sheet, data_start, &[]);
    let end = footer.data_end_row;

    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut cols = Vec::new();

    for (idx, cell) in headers.iter().enumerate() {
        let raw = cell.as_text();
        let norm = normalize_ident(raw.trim());
        if norm.is_empty() {
            continue;
        }
        let base = norm.clone();
        let count = seen.entry(norm).and_modify(|n| *n += 1).or_insert(0);
        let name = if *count == 0 { base } else { format!("{base}_{count}") };
        let (dtype, nullable) = infer_column_type_and_null(sheet, data_start, end, idx);
        cols.push(ColumnSpec {
            name,
            dtype,
            nullable,
            source_hint: Some(raw.trim().to_string()),
        });
    }

    Schema::new(cols)
}

fn detect_unlabeled_header_row(sheet: &RawSheet) -> Option<usize> {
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
        let kv_penalty = row
            .iter()
            .filter(|c| {
                let t = c.as_text();
                t.split_once(':').is_some_and(|(_, v)| !v.trim().is_empty())
            })
            .count() as i32
            * 10;
        let next_non_empty = sheet
            .rows
            .get(r + 1)
            .map_or(0, |nr| nr.iter().filter(|c| !c.is_empty()).count() as i32 * 8);
        let multi_bonus = if text_cells >= 2 { 40 } else { 0 };
        let score = multi_bonus + (text_cells as i32 * 10) + next_non_empty - kv_penalty - (r as i32);
        if best.is_none_or(|(_, b)| score > b) {
            best = Some((r, score));
        }
    }
    best.map(|(r, _)| r)
}

fn infer_column_type_and_null(sheet: &RawSheet, start: usize, end: usize, col: usize) -> (DataType, bool) {
    let mut non_empty = 0usize;
    let mut empty = 0usize;
    let mut int_ok = 0usize;
    let mut float_ok = 0usize;
    let mut curr_ok = 0usize;
    let mut date_ok = 0usize;
    let mut bool_ok = 0usize;
    let mut has_currency_sym = false;

    for row in &sheet.rows[start..end] {
        if !matches!(classify_row(row), RowKind::Data) {
            continue;
        }
        let cell = row.get(col).cloned().unwrap_or(RawCell::Empty);
        if cell.is_empty() {
            empty += 1;
            continue;
        }
        non_empty += 1;
        let txt = cell.as_text();
        let trimmed = txt.trim();
        if trimmed.contains(['$', '€', '£', '¥']) {
            has_currency_sym = true;
        }
        if parse_value(trimmed, DataType::Int).is_some_and(|v| !v.is_null()) {
            int_ok += 1;
        }
        if parse_value(trimmed, DataType::Float).is_some_and(|v| !v.is_null()) {
            float_ok += 1;
        }
        if parse_value(trimmed, DataType::Currency).is_some_and(|v| !v.is_null()) {
            curr_ok += 1;
        }
        if parse_value(trimmed, DataType::Date).is_some_and(|v| !v.is_null()) {
            date_ok += 1;
        }
        if matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "t" | "f" | "y" | "n"
        ) {
            bool_ok += 1;
        }
    }

    let nullable = empty > 0 || non_empty == 0;
    if non_empty == 0 {
        return (DataType::String, true);
    }
    let dtype = if date_ok == non_empty {
        DataType::Date
    } else if has_currency_sym && curr_ok == non_empty {
        DataType::Currency
    } else if int_ok == non_empty {
        DataType::Int
    } else if float_ok == non_empty {
        DataType::Float
    } else if curr_ok == non_empty {
        DataType::Currency
    } else if bool_ok == non_empty {
        DataType::Bool
    } else {
        DataType::String
    };
    (dtype, nullable)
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
    let table_cols: Vec<usize> = columns
        .iter()
        .filter_map(|c| match c.source {
            ColumnSource::TableCol(idx) => Some(idx),
            ColumnSource::Metadata { .. } => None,
        })
        .collect();
    let footer = locate_footer_block(sheet, data_start_row, &table_cols);
    let Some(check_row_idx) = footer.subtotal_row.or(footer.total_row) else {
        return Vec::new();
    };
    let row = &sheet.rows[check_row_idx];
    let mut checks = Vec::new();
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
    checks
}

fn parse_numeric_cell(cell: &RawCell) -> Option<f64> {
    match cell {
        RawCell::Int(i) => Some(*i as f64),
        RawCell::Float(f) => Some(*f),
        RawCell::Str(s) => parse_currency(s),
        _ => None,
    }
}
