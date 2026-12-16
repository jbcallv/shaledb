use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{ColumnSource, StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, Schema};

#[test]
fn synthesizes_offset_cursed_layout_with_total_check() {
    let sheet = RawSheet {
        source_uri: "cursed.xlsx".into(),
        content_hash: "abc".into(),
        sheet_name: "Ops".into(),
        rows: vec![
            vec![RawCell::Str("COMPANY REPORT".into())],
            vec![RawCell::Empty],
            vec![
                RawCell::Empty,
                RawCell::Str("Vendor Name".into()),
                RawCell::Str("Ignore Col".into()),
                RawCell::Str("Amount Due ($)".into()),
                RawCell::Str("Due Date".into()),
            ],
            vec![
                RawCell::Empty,
                RawCell::Str("Acme".into()),
                RawCell::Str("x".into()),
                RawCell::Str("$1,000.00".into()),
                RawCell::Str("03/01/2026".into()),
            ],
            vec![
                RawCell::Empty,
                RawCell::Str("Subtotal".into()),
                RawCell::Empty,
                RawCell::Str("$1,000.00".into()),
                RawCell::Empty,
            ],
            vec![
                RawCell::Empty,
                RawCell::Str("Beta".into()),
                RawCell::Str("y".into()),
                RawCell::Str("$500.50".into()),
                RawCell::Str("03/05/2026".into()),
            ],
            vec![
                RawCell::Empty,
                RawCell::Str("Grand Total".into()),
                RawCell::Empty,
                RawCell::Str("$1,500.50".into()),
                RawCell::Empty,
            ],
        ],
    };

    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount_due", DataType::Currency),
        ColumnSpec::required("due_date", DataType::Date),
    ]);

    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    assert_eq!(plan.header_row, 2);
    assert_eq!(plan.data_start_row, 3);
    assert_eq!(plan.columns[0].source, ColumnSource::TableCol(1));
    assert_eq!(plan.columns[1].source, ColumnSource::TableCol(3));
    assert_eq!(plan.columns[2].source, ColumnSource::TableCol(4));
    assert_eq!(plan.total_checks.len(), 1);
    assert_eq!(plan.total_checks[0].cell_col, 3);
}
