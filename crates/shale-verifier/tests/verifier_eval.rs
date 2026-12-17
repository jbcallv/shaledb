use shale_connectors::{RawCell, RawSheet};
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ColumnSpec, DataType, ExecutionMode, Schema, ShaleError};
use shale_verifier::verify_and_extract;

fn sample_sheet(total_str: &str, bad_row: Option<&str>) -> RawSheet {
    RawSheet {
        source_uri: "inv.xlsx".into(),
        content_hash: "h1".into(),
        sheet_name: "Sheet1".into(),
        rows: vec![
            vec![RawCell::Str("Vendor".into()), RawCell::Str("Amount".into())],
            vec![RawCell::Str("Acme".into()), RawCell::Str("$100.00".into())],
            vec![RawCell::Str("Subtotal".into()), RawCell::Str("$100.00".into())],
            vec![RawCell::Str("Beta".into()), RawCell::Str(bad_row.unwrap_or("$50.25").into())],
            vec![RawCell::Str("Grand Total".into()), RawCell::Str(total_str.into())],
        ],
    }
}

#[test]
fn verifies_matching_total_and_skips_subtotals() {
    let sheet = sample_sheet("$150.25", None);
    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    let verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict).unwrap();
    assert_eq!(verified.report.rows_extracted, 2);
    assert_eq!(verified.report.rows_skipped, 1);
    assert_eq!(verified.report.checks_passed, 1);
}

#[test]
fn rejects_mismatched_total_invariant() {
    let sheet = sample_sheet("$999.00", None);
    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    let err = verify_and_extract(&sheet, &plan, ExecutionMode::Strict).unwrap_err();
    assert!(matches!(err, ShaleError::Verification(_)));
}

#[test]
fn rejects_corrupted_cell_in_strict_mode() {
    let sheet = sample_sheet("$150.25", Some("NOT_A_NUMBER"));
    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    let err = verify_and_extract(&sheet, &plan, ExecutionMode::Strict).unwrap_err();
    assert!(matches!(err, ShaleError::StrictType { .. }));
}

#[test]
fn skips_hyphenated_subtotal_rows() {
    let sheet = RawSheet {
        source_uri: "sub.xlsx".into(),
        content_hash: "h2".into(),
        sheet_name: "Sheet1".into(),
        rows: vec![
            vec![RawCell::Str("Vendor".into()), RawCell::Str("Amount".into())],
            vec![RawCell::Str("Acme".into()), RawCell::Str("$100.00".into())],
            vec![RawCell::Str("Sub-total".into()), RawCell::Str("$100.00".into())],
            vec![RawCell::Str("Total Savings".into()), RawCell::Str("$12.00".into())],
            vec![RawCell::Str("Beta".into()), RawCell::Str("$50.25".into())],
            vec![RawCell::Str("Grand Total".into()), RawCell::Str("$150.25".into())],
        ],
    };
    let schema = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&sheet, &schema).unwrap();
    let verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict).unwrap();
    assert_eq!(verified.report.rows_extracted, 2);
    assert_eq!(verified.report.rows_skipped, 2);
}

#[test]
fn verifies_subtotal_tax_grand_total_and_german_summe_without_leaking_tax_row() {
    let footer_inv = RawSheet {
        source_uri: "tax_inv.xlsx".into(),
        content_hash: "tx1".into(),
        sheet_name: "Inv".into(),
        rows: vec![
            vec![RawCell::Str("Item".into()), RawCell::Str("Amount".into())],
            vec![RawCell::Str("Widget A".into()), RawCell::Str("$60.00".into())],
            vec![RawCell::Str("Widget B".into()), RawCell::Str("$40.00".into())],
            vec![RawCell::Str("Subtotal".into()), RawCell::Str("$100.00".into())],
            vec![RawCell::Str("Sales Tax".into()), RawCell::Str("$8.00".into())],
            vec![RawCell::Str("Grand Total".into()), RawCell::Str("$108.00".into())],
        ],
    };
    let schema = Schema::new(vec![
        ColumnSpec::required("item", DataType::String),
        ColumnSpec::required("amount", DataType::Currency),
    ]);
    let plan = StructuralSynthesizer.synthesize(&footer_inv, &schema).unwrap();
    let verified = verify_and_extract(&footer_inv, &plan, ExecutionMode::Strict).unwrap();
    assert_eq!(verified.report.rows_extracted, 2);
    assert_eq!(verified.report.checks_passed, 1);

    // Tampered tax / grand total must fail strictly.
    let mut bad_grand = footer_inv.clone();
    bad_grand.rows[5][1] = RawCell::Str("$199.00".into());
    let plan2 = StructuralSynthesizer.synthesize(&bad_grand, &schema).unwrap();
    assert!(verify_and_extract(&bad_grand, &plan2, ExecutionMode::Strict).is_err());

    // German "Summe" + European comma decimals (€2,50 + €3,40 = €5,90).
    let german = RawSheet {
        source_uri: "de.xlsx".into(),
        content_hash: "de1".into(),
        sheet_name: "Rechnung".into(),
        rows: vec![
            vec![RawCell::Str("Item".into()), RawCell::Str("Amount".into())],
            vec![RawCell::Str("Pos 1".into()), RawCell::Str("€2,50".into())],
            vec![RawCell::Str("Pos 2".into()), RawCell::Str("€3,40".into())],
            vec![RawCell::Str("Summe".into()), RawCell::Str("€5,90".into())],
        ],
    };
    let de_plan = StructuralSynthesizer.synthesize(&german, &schema).unwrap();
    let de_ok = verify_and_extract(&german, &de_plan, ExecutionMode::Strict).unwrap();
    assert_eq!(de_ok.report.rows_extracted, 2);
}
