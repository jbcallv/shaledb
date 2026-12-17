use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{infer_sheet_schema, ColumnSource, StructuralSynthesizer, Synthesizer};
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

#[test]
fn concept_vectors_algebraic_proof_and_auto_infer() {
    let sheet = RawSheet {
        source_uri: "cryptic.xlsx".into(),
        content_hash: "xyz".into(),
        sheet_name: "Inv".into(),
        rows: vec![
            vec![RawCell::Str("BILL TO".into()), RawCell::Empty, RawCell::Str("Consultant: Jane Doe".into())],
            vec![RawCell::Str("Northwind Logistics".into())],
            vec![RawCell::Str("Memo".into()), RawCell::Str("Qty".into()), RawCell::Str("F4".into())],
            vec![RawCell::Str("Advisory".into()), RawCell::Int(10), RawCell::Str("$1,250.00".into())],
            vec![RawCell::Str("Audit".into()), RawCell::Int(5), RawCell::Str("$750.00".into())],
            vec![RawCell::Str("TOTAL".into()), RawCell::Empty, RawCell::Str("$2,000.00".into())],
        ],
    };

    // Concept vectors map customer -> BILL TO, worker -> Consultant, details -> Memo;
    // Column choice stays independent of TotalCheck (F4 uses explicit hint).
    let schema = Schema::new(vec![
        ColumnSpec::required("customer", DataType::String),
        ColumnSpec::required("worker", DataType::String),
        ColumnSpec::required("details", DataType::String),
        ColumnSpec::required("revenue", DataType::Currency).with_hint("F4"),
        ColumnSpec::required("units", DataType::Int).with_hint("Qty"),
    ]);

    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    assert_eq!(plan.header_row, 2);
    assert!(matches!(plan.columns[0].source, ColumnSource::Metadata { row: 1, col: 0, .. }));
    assert!(matches!(plan.columns[1].source, ColumnSource::Metadata { row: 0, col: 2, .. }));
    assert_eq!(plan.columns[2].source, ColumnSource::TableCol(0));
    assert_eq!(plan.columns[3].source, ColumnSource::TableCol(2));
    assert_eq!(plan.columns[4].source, ColumnSource::TableCol(1));

    // infer_sheet_schema powers EXTRACT * without knowing headers up front.
    let inferred = infer_sheet_schema(&sheet);
    assert_eq!(inferred.columns.len(), 3);
    assert_eq!(inferred.columns[0].name, "memo");
    assert_eq!(inferred.columns[0].dtype, DataType::String);
    assert_eq!(inferred.columns[1].name, "qty");
    assert_eq!(inferred.columns[1].dtype, DataType::Int);
    assert_eq!(inferred.columns[2].name, "f4");
    assert_eq!(inferred.columns[2].dtype, DataType::Currency);
}

#[test]
fn pins_exact_hint_skips_interleaved_totals_and_infers_wide_rows() {
    let mut rows = vec![
        vec![RawCell::Str("Payee: Ignore Metadata".into())],
        vec![
            RawCell::Str("#".into()),
            RawCell::Str("Payee".into()),
            RawCell::Str("Flag".into()),
            RawCell::Str("Amount".into()),
        ],
    ];
    for i in 1..=35i64 {
        let amt = if i == 35 { RawCell::Float(1250.75) } else { RawCell::Int(i * 10) };
        rows.push(vec![RawCell::Int(i), RawCell::Str(format!("Vendor {i}")), RawCell::Int(i % 2), amt]);
        if i == 10 {
            rows.push(vec![RawCell::Str("Total".into()), RawCell::Empty, RawCell::Empty, RawCell::Int(550)]);
        } else if i == 20 {
            rows.push(vec![RawCell::Str("Total Savings".into()), RawCell::Empty, RawCell::Empty, RawCell::Int(1100)]);
        }
    }
    let sheet = RawSheet {
        source_uri: "interleaved.xlsx".into(),
        content_hash: "int1".into(),
        sheet_name: "Ledg".into(),
        rows,
    };

    let schema = Schema::new(vec![
        ColumnSpec::required("row_num", DataType::Int).with_hint("#"),
        ColumnSpec::required("payee", DataType::String).with_hint("Payee"),
        ColumnSpec::required("amount", DataType::Float),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    assert_eq!(plan.columns[0].source, ColumnSource::TableCol(0));
    assert_eq!(plan.columns[1].source, ColumnSource::TableCol(1));
    assert!(plan.total_checks.is_empty(), "interleaved totals must not create false footer check");

    let inferred = infer_sheet_schema(&sheet);
    let flag = inferred.columns.iter().find(|c| c.name == "flag").unwrap();
    let amount = inferred.columns.iter().find(|c| c.name == "amount").unwrap();
    assert_eq!(flag.dtype, DataType::Int);
    assert_eq!(amount.dtype, DataType::Float);
}

#[test]
fn maps_one_to_one_bounded_scores_and_no_invented_vendor_from_period() {
    let sheet = RawSheet {
        source_uri: "trap.xlsx".into(),
        content_hash: "tr1".into(),
        sheet_name: "Inv".into(),
        rows: vec![
            vec![RawCell::Str("Period: Jan - Mar".into())],
            vec![
                RawCell::Str("Net Amount Due Prior Period".into()),
                RawCell::Str("Net Amount Due This Period".into()),
                RawCell::Str("Subtotal".into()),
            ],
            vec![RawCell::Str("$100.00".into()), RawCell::Str("$250.00".into()), RawCell::Str("$250.00".into())],
        ],
    };

    // Exact match must beat partial-overlap header with more tokens.
    let schema = Schema::new(vec![
        ColumnSpec::required("net_amount_due_this_period", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    assert_eq!(plan.columns[0].source, ColumnSource::TableCol(1));

    // Must not invent "Mar" for missing vendor column from "Period: Jan - Mar".
    let missing_vendor = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("net_amount_due_this_period", DataType::Currency),
    ]);
    assert!(StructuralSynthesizer.synthesize(&sheet, &missing_vendor).is_err());

    // Two fields cannot map to the same single column.
    let dup = Schema::new(vec![
        ColumnSpec::required("amount", DataType::Currency),
        ColumnSpec::required("net_amount_due_this_period", DataType::Currency),
    ]);
    let dup_plan = StructuralSynthesizer.synthesize(&sheet, &dup).unwrap();
    assert_ne!(dup_plan.columns[0].source, dup_plan.columns[1].source);
}
