use serde::{Deserialize, Serialize};
use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{
    classify_row, locate_footer_block, ColumnMap, ColumnSource, ExtractionPlan, FooterBlock,
    RowKind,
};
use shale_types::value::f64_to_money_scaled;
use shale_types::{
    parse_currency, parse_money_scaled, parse_value, ColumnSpec, DataType, ExecutionMode,
    Provenance, Result, Schema, ShaleError, Value, MONEY_SCALE,
};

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
    let table_cols: Vec<usize> = plan
        .columns
        .iter()
        .filter_map(|c| match c.source {
            ColumnSource::TableCol(col) => Some(col),
            ColumnSource::Metadata { .. } => None,
        })
        .collect();
    let footer = locate_footer_block(sheet, plan.data_start_row, &table_cols);
    let end = footer.data_end_row.min(sheet.rows.len());
    let mut rows = Vec::new();
    let mut provenance = Vec::new();
    let mut rows_skipped = 0usize;
    let mut warnings = Vec::new();

    for r in plan.data_start_row..end {
        if should_skip_row(sheet, r, &table_cols) {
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

    let checks_passed = verify_totals(sheet, &rows, plan, &footer)?;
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

fn should_skip_row(sheet: &RawSheet, row_idx: usize, table_cols: &[usize]) -> bool {
    let Some(row) = sheet.rows.get(row_idx) else {
        return true;
    };
    if !table_cols.is_empty() && table_cols.iter().all(|&col| sheet.cell(row_idx, col).is_empty()) {
        return true;
    }
    !matches!(classify_row(row), RowKind::Data | RowKind::TaxOrAdjustment)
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
    footer: &FooterBlock,
) -> Result<usize> {
    if plan.total_checks.is_empty() {
        return Ok(0);
    }
    let primary_row = footer.subtotal_row.or(footer.total_row);
    let Some(p_row) = primary_row else {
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

        if plan.columns[col_idx].dtype == DataType::Currency {
            let mut item_sum = 0i128;
            for r in rows {
                if let Some(v) = r.get(col_idx).and_then(Value::as_money_scaled) {
                    item_sum = item_sum
                        .checked_add(v)
                        .ok_or_else(|| ShaleError::Verification("currency sum overflow".into()))?;
                }
            }
            let mut adj_sum = 0i128;
            for &ar in &footer.adjustment_rows {
                if let Some(v) = parse_scaled_cell(sheet.cell(ar, check.cell_col)) {
                    adj_sum = adj_sum
                        .checked_add(v)
                        .ok_or_else(|| ShaleError::Verification("adjustment sum overflow".into()))?;
                }
            }

            if let (Some(sub_r), Some(tot_r)) = (footer.subtotal_row, footer.total_row) {
                let sub_exp = read_expected_scaled(sheet, sub_r, check.cell_col)?;
                check_scaled_delta(sheet, sub_r, check.cell_col, &check.target_col, item_sum, sub_exp)?;
                let tot_exp = read_expected_scaled(sheet, tot_r, check.cell_col)?;
                let grand_comp = sub_exp.checked_add(adj_sum).ok_or_else(|| ShaleError::Verification("grand total overflow".into()))?;
                check_scaled_delta(sheet, tot_r, check.cell_col, &check.target_col, grand_comp, tot_exp)?;
            } else {
                let expected = read_expected_scaled(sheet, p_row, check.cell_col)?;
                let computed = if footer.subtotal_row.is_none() {
                    item_sum.checked_add(adj_sum).ok_or_else(|| ShaleError::Verification("total overflow".into()))?
                } else {
                    item_sum
                };
                check_scaled_delta(sheet, p_row, check.cell_col, &check.target_col, computed, expected)?;
            }
        } else {
            let expected = parse_numeric_cell(sheet.cell(p_row, check.cell_col)).ok_or_else(|| {
                ShaleError::Verification(format!(
                    "{} [{} R{}C{}]: unreadable total cell",
                    sheet.source_uri,
                    sheet.sheet_name,
                    p_row + 1,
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
                    p_row + 1,
                    check.cell_col + 1,
                    check.target_col,
                    computed,
                    expected,
                    delta
                )));
            }
        }
        passed += 1;
    }
    Ok(passed)
}

fn read_expected_scaled(sheet: &RawSheet, row: usize, col: usize) -> Result<i128> {
    parse_scaled_cell(sheet.cell(row, col)).ok_or_else(|| {
        ShaleError::Verification(format!(
            "{} [{} R{}C{}]: unreadable total cell",
            sheet.source_uri,
            sheet.sheet_name,
            row + 1,
            col + 1
        ))
    })
}

fn check_scaled_delta(
    sheet: &RawSheet,
    row: usize,
    col: usize,
    target_col: &str,
    computed: i128,
    expected: i128,
) -> Result<()> {
    let delta = (computed - expected).abs();
    // Reject any mismatch >= 0.5 cent (50 units at 1e-4 scale) so every 1-cent error fails reliably.
    if delta >= 50 {
        return Err(ShaleError::Verification(format!(
            "{} [{} R{}C{}]: column '{}' sums to {:.2}, expected {:.2} (delta {:.2})",
            sheet.source_uri,
            sheet.sheet_name,
            row + 1,
            col + 1,
            target_col,
            computed as f64 / MONEY_SCALE as f64,
            expected as f64 / MONEY_SCALE as f64,
            delta as f64 / MONEY_SCALE as f64
        )));
    }
    Ok(())
}

fn split_range_pair(val: &str) -> Option<(&str, &str)> {
    for sep in [" - ", " – ", " — ", " to ", " .. "] {
        if let Some((a, b)) = val.split_once(sep) {
            return Some((a.trim(), b.trim()));
        }
    }
    None
}

fn parse_scaled_cell(cell: &RawCell) -> Option<i128> {
    match cell {
        RawCell::Int(i) => i128::from(*i).checked_mul(MONEY_SCALE),
        RawCell::Float(f) => f64_to_money_scaled(*f),
        RawCell::Str(s) => parse_money_scaled(s),
        _ => None,
    }
}

fn parse_numeric_cell(cell: &RawCell) -> Option<f64> {
    match cell {
        RawCell::Int(i) => Some(*i as f64),
        RawCell::Float(f) => Some(*f),
        RawCell::Str(s) => parse_currency(s),
        _ => None,
    }
}
