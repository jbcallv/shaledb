use serde::{Deserialize, Serialize};
use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{ColumnMap, ColumnSource, ExtractionPlan};
use shale_types::{parse_currency, parse_value, ColumnSpec, ExecutionMode, Provenance, Result, Schema, ShaleError, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub source_uri: String,
    pub sheet_name: String,
    pub rows_extracted: usize,
    pub rows_skipped: usize,
    pub checks_passed: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedTable {
    pub schema: Schema,
    pub rows: Vec<Vec<Value>>,
    pub provenance: Vec<Provenance>,
    pub report: VerificationReport,
}

pub fn verify_and_extract(
    sheet: &RawSheet,
    plan: &ExtractionPlan,
    mode: ExecutionMode,
) -> Result<VerifiedTable> {
    let total_row = find_end_row(sheet, plan);
    let end = total_row.unwrap_or(sheet.rows.len()).min(sheet.rows.len());
    let mut rows = Vec::new();
    let mut provenance = Vec::new();
    let mut rows_skipped = 0usize;
    let mut warnings = Vec::new();

    for r in plan.data_start_row..end {
        if should_skip_row(sheet, r, plan) {
            rows_skipped += 1;
            continue;
        }
        let parsed = parse_row(sheet, r, &plan.columns, mode, &mut warnings)?;
        rows.push(parsed);
        provenance.push(Provenance {
            source_uri: sheet.source_uri.clone(),
            sheet: sheet.sheet_name.clone(),
            row: r + 1,
            content_hash: sheet.content_hash.clone(),
        });
    }

    let checks_passed = verify_totals(sheet, &rows, plan, total_row)?;
    let schema = Schema::new(
        plan.columns
            .iter()
            .map(|c| ColumnSpec {
                name: c.target_name.clone(),
                dtype: c.dtype,
                nullable: c.nullable,
                source_hint: None,
            })
            .collect(),
    );

    Ok(VerifiedTable {
        schema,
        rows: rows.clone(),
        provenance,
        report: VerificationReport {
            source_uri: sheet.source_uri.clone(),
            sheet_name: sheet.sheet_name.clone(),
            rows_extracted: rows.len(),
            rows_skipped,
            checks_passed,
            warnings,
        },
    })
}

fn find_end_row(sheet: &RawSheet, plan: &ExtractionPlan) -> Option<usize> {
    let markers: Vec<(usize, bool)> = (plan.data_start_row..sheet.rows.len())
        .filter_map(|r| {
            let row = sheet.rows.get(r)?;
            let matches = row.iter().any(|cell| {
                let lower = cell.as_text().trim().to_ascii_lowercase();
                plan.end_markers
                    .iter()
                    .any(|m| lower == *m || lower == format!("{m}:") || lower.starts_with(&format!("{m}:")))
            });
            if !matches {
                return None;
            }
            let is_grand = row.iter().any(|cell| {
                let l = cell.as_text().trim().to_ascii_lowercase();
                l.contains("grand total") || l.contains("net total")
            });
            Some((r, is_grand))
        })
        .collect();

    let &(last_r, is_grand) = markers.last()?;
    if markers.len() > 1 && !is_grand {
        return None;
    }
    let data_after = (last_r + 1..sheet.rows.len())
        .filter(|&r| {
            sheet.non_empty_count(r) >= 2 && !row_matches_skip_keywords(sheet, r, plan)
        })
        .count();
    if data_after > 0 && !is_grand {
        return None;
    }
    Some(last_r)
}

fn row_matches_skip_keywords(sheet: &RawSheet, row_idx: usize, plan: &ExtractionPlan) -> bool {
    let Some(row) = sheet.rows.get(row_idx) else { return true };
    row.iter().any(|cell| {
        let lower = cell.as_text().trim().to_ascii_lowercase();
        let compact = lower.replace(['-', '_'], "");
        plan.skip_keywords.iter().any(|kw| {
            let kc = kw.replace(['-', '_'], "");
            lower == *kw
                || lower.starts_with(&format!("{kw} "))
                || lower.starts_with(&format!("{kw}:"))
                || compact == kc
                || compact.starts_with(&format!("{kc} "))
                || compact.starts_with(&format!("{kc}:"))
        })
    })
}

fn should_skip_row(sheet: &RawSheet, row_idx: usize, plan: &ExtractionPlan) -> bool {
    let table_cols: Vec<usize> = plan
        .columns
        .iter()
        .filter_map(|c| match c.source {
            ColumnSource::TableCol(col) => Some(col),
            ColumnSource::Metadata { .. } => None,
        })
        .collect();

    if !table_cols.is_empty() && table_cols.iter().all(|&col| sheet.cell(row_idx, col).is_empty()) {
        return true;
    }

    row_matches_skip_keywords(sheet, row_idx, plan)
}

fn parse_row(
    sheet: &RawSheet,
    row_idx: usize,
    columns: &[ColumnMap],
    mode: ExecutionMode,
    warnings: &mut Vec<String>,
) -> Result<Vec<Value>> {
    let mut out = Vec::with_capacity(columns.len());
    for col in columns {
        let (cell_r, cell_c, raw) = match &col.source {
            ColumnSource::TableCol(c) => (row_idx, *c, sheet.cell(row_idx, *c).as_text()),
            ColumnSource::Metadata { row, col: c, strip_prefix, range_part } => {
                let text = sheet.cell(*row, *c).as_text();
                let mut cleaned = strip_prefix
                    .as_deref()
                    .and_then(|p| text.trim().strip_prefix(p))
                    .map_or_else(|| text.clone(), |v| v.trim().to_string());
                if let Some(part) = range_part
                    && let Some((a, b)) = split_range_pair(&cleaned)
                {
                    cleaned = if *part == 0 { a.to_string() } else { b.to_string() };
                }
                (*row, *c, cleaned)
            }
        };

        match parse_value(&raw, col.dtype) {
            Some(Value::Null) if !col.nullable => {
                if mode != ExecutionMode::Semantic {
                    return Err(ShaleError::StrictType {
                        file: sheet.source_uri.clone(),
                        sheet: sheet.sheet_name.clone(),
                        row: cell_r + 1,
                        col: cell_c + 1,
                        raw,
                        expected: format!("non-null {:?}", col.dtype),
                    });
                }
                warnings.push(format!("R{}C{}: missing required '{}'", cell_r + 1, cell_c + 1, col.target_name));
                out.push(Value::Null);
            }
            Some(val) => out.push(val),
            None => {
                if mode != ExecutionMode::Semantic {
                    return Err(ShaleError::StrictType {
                        file: sheet.source_uri.clone(),
                        sheet: sheet.sheet_name.clone(),
                        row: cell_r + 1,
                        col: cell_c + 1,
                        raw,
                        expected: format!("{:?}", col.dtype),
                    });
                }
                warnings.push(format!("R{}C{}: coerced invalid '{raw}' to null", cell_r + 1, cell_c + 1));
                out.push(Value::Null);
            }
        }
    }
    Ok(out)
}

fn verify_totals(
    sheet: &RawSheet,
    rows: &[Vec<Value>],
    plan: &ExtractionPlan,
    total_row: Option<usize>,
) -> Result<usize> {
    if plan.total_checks.is_empty() {
        return Ok(0);
    }
    let Some(t_row) = total_row else {
        return Err(ShaleError::Verification(format!(
            "{} [{}]: expected total row not found",
            sheet.source_uri, sheet.sheet_name
        )));
    };

    let mut passed = 0usize;
    for check in &plan.total_checks {
        let col_idx = plan
            .columns
            .iter()
            .position(|c| c.target_name == check.target_col)
            .ok_or_else(|| ShaleError::Verification(format!("missing total col '{}'", check.target_col)))?;

        let expected = parse_numeric_cell(sheet.cell(t_row, check.cell_col)).ok_or_else(|| {
            ShaleError::Verification(format!(
                "{} [{} R{}C{}]: unreadable total cell",
                sheet.source_uri,
                sheet.sheet_name,
                t_row + 1,
                check.cell_col + 1
            ))
        })?;

        let computed: f64 = rows
            .iter()
            .filter_map(|r| r.get(col_idx).and_then(Value::as_f64))
            .sum();

        let delta = (computed - expected).abs();
        if delta > 0.01 {
            return Err(ShaleError::Verification(format!(
                "{} [{} R{}C{}]: column '{}' sums to {:.2}, expected {:.2} (delta {:.2})",
                sheet.source_uri,
                sheet.sheet_name,
                t_row + 1,
                check.cell_col + 1,
                check.target_col,
                computed,
                expected,
                delta
            )));
        }
        passed += 1;
    }
    Ok(passed)
}

fn split_range_pair(val: &str) -> Option<(&str, &str)> {
    for sep in [" - ", " – ", " — ", " to ", " .. "] {
        if let Some((a, b)) = val.split_once(sep) {
            return Some((a.trim(), b.trim()));
        }
    }
    None
}

fn parse_numeric_cell(cell: &RawCell) -> Option<f64> {
    match cell {
        RawCell::Int(i) => Some(*i as f64),
        RawCell::Float(f) => Some(*f),
        RawCell::Str(s) => parse_currency(s),
        _ => None,
    }
}
