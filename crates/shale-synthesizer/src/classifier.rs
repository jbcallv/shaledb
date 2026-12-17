use shale_connectors::RawCell;
use shale_connectors::RawSheet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Blank,
    Subtotal,
    TaxOrAdjustment,
    Total,
    GrandTotal,
    Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterBlock {
    pub data_end_row: usize,
    pub subtotal_row: Option<usize>,
    pub adjustment_rows: Vec<usize>,
    pub total_row: Option<usize>,
}

const GRAND_TOTAL_KEYWORDS: &[&str] = &[
    "grand total",
    "net total",
    "total general",
    "gesamtsumme",
    "totale generale",
];

const SUBTOTAL_KEYWORDS: &[&str] = &[
    "subtotal",
    "sub-total",
    "sub total",
    "zwischensumme",
    "sous-total",
    "sous total",
    "subtotaal",
    "imponibile",
];

const TOTAL_KEYWORDS: &[&str] = &[
    "total",
    "summe",
    "gesamt",
    "totale",
    "totaal",
    "suma",
    "total savings",
    "summary",
    "billable hours",
    "total hours",
    "amount due",
    "balance due",
];

const TAX_ADJ_KEYWORDS: &[&str] = &[
    "tax",
    "sales tax",
    "vat",
    "gst",
    "hst",
    "mwst",
    "tva",
    "iva",
    "shipping",
    "freight",
    "handling",
    "discount",
    "surcharge",
    "adjustment",
    "tip",
];

pub fn classify_row(row: &[RawCell]) -> RowKind {
    let non_empty: Vec<&RawCell> = row.iter().filter(|c| !c.is_empty()).collect();
    if non_empty.is_empty() {
        return RowKind::Blank;
    }

    for cell in &non_empty {
        let lower = cell.as_text().trim().to_ascii_lowercase();
        let compact = lower.replace(['-', '_'], " ");
        if matches_any(&lower, &compact, GRAND_TOTAL_KEYWORDS) {
            return RowKind::GrandTotal;
        }
        if matches_any(&lower, &compact, SUBTOTAL_KEYWORDS) {
            return RowKind::Subtotal;
        }
        if matches_any(&lower, &compact, TOTAL_KEYWORDS) {
            return RowKind::Total;
        }
    }

    // Adjustment/tax labels only apply to summary lines (1 label cell + at most 1 numeric cell).
    let numeric_count = non_empty
        .iter()
        .filter(|c| matches!(c, RawCell::Int(_) | RawCell::Float(_)) || shale_types::parse_money_scaled(&c.as_text()).is_some())
        .count();
    let label_cells: Vec<String> = non_empty
        .iter()
        .filter_map(|c| match c {
            RawCell::Str(s) if !s.trim().is_empty() && shale_types::parse_money_scaled(s).is_none() => {
                Some(s.trim().to_ascii_lowercase())
            }
            _ => None,
        })
        .collect();
    if non_empty.len() <= 2 && numeric_count <= 1 && label_cells.len() == 1 {
        let lower = &label_cells[0];
        let compact = lower.replace(['-', '_'], " ");
        if matches_any(lower, &compact, TAX_ADJ_KEYWORDS) {
            return RowKind::TaxOrAdjustment;
        }
    }

    RowKind::Data
}

fn matches_any(lower: &str, compact: &str, keywords: &[&str]) -> bool {
    keywords.iter().any(|kw| {
        lower == *kw
            || lower.starts_with(&format!("{kw} "))
            || lower.starts_with(&format!("{kw}:"))
            || compact == *kw
            || compact.starts_with(&format!("{kw} "))
            || compact.starts_with(&format!("{kw}:"))
    })
}

pub fn locate_footer_block(sheet: &RawSheet, data_start_row: usize, table_cols: &[usize]) -> FooterBlock {
    let total_len = sheet.rows.len();
    let mut kinds = Vec::with_capacity(total_len.saturating_sub(data_start_row));
    for (r, row) in sheet.rows.iter().enumerate().skip(data_start_row) {
        kinds.push((r, classify_row(row)));
    }

    // Determine trailing boundary: after any Total/GrandTotal/Subtotal marker, skip 1-cell text notes.
    let mut last_data: Option<usize> = None;
    let mut seen_summary: Option<usize> = None;
    for &(r, kind) in &kinds {
        if matches!(kind, RowKind::GrandTotal | RowKind::Total | RowKind::Subtotal) {
            seen_summary = Some(r);
        } else if kind == RowKind::Data {
            if seen_summary.is_some() {
                let row = &sheet.rows[r];
                let has_table_num = table_cols.iter().any(|&c| {
                    matches!(sheet.cell(r, c), RawCell::Int(_) | RawCell::Float(_))
                        || shale_types::parse_money_scaled(&sheet.cell(r, c).as_text()).is_some()
                });
                let looks_like_note = row.iter().filter(|c| !c.is_empty()).count() <= 1 && !has_table_num;
                if looks_like_note {
                    continue;
                }
                seen_summary = None;
            }
            last_data = Some(r);
        }
    }

    // Start scanning summary rows strictly after the last real Data row.
    // A TaxOrAdjustment row only starts the footer if a Subtotal preceded it or a Total/GrandTotal follows it.
    let scan_from = last_data.map_or(data_start_row, |r| r + 1);
    let has_trailing_total = kinds
        .iter()
        .any(|&(r, k)| r >= scan_from && matches!(k, RowKind::Subtotal | RowKind::Total | RowKind::GrandTotal));
    let mut subtotal_row = None;
    let mut adjustment_rows = Vec::new();
    let mut total_row = None;
    let mut first_footer_row = None;

    if has_trailing_total {
        for &(r, kind) in &kinds {
            if r < scan_from {
                continue;
            }
            match kind {
                RowKind::Subtotal => {
                    first_footer_row.get_or_insert(r);
                    if subtotal_row.is_none() {
                        subtotal_row = Some(r);
                    }
                }
                RowKind::TaxOrAdjustment => {
                    first_footer_row.get_or_insert(r);
                    adjustment_rows.push(r);
                }
                RowKind::Total | RowKind::GrandTotal => {
                    first_footer_row.get_or_insert(r);
                    total_row = Some(r);
                }
                RowKind::Blank | RowKind::Data => {}
            }
        }
    }

    // Interleaved section totals without a trailing summary row leave no FooterBlock.
    let data_end_row = first_footer_row.unwrap_or(total_len);
    FooterBlock {
        data_end_row,
        subtotal_row,
        adjustment_rows,
        total_row,
    }
}
