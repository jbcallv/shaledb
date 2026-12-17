use shale_types::{parse_money_scaled, parse_value, ColumnSpec, DataType, Schema, Value, MONEY_SCALE};

#[test]
fn parses_standard_parenthesized_and_locale_currencies_exact() {
    assert_eq!(parse_value("$1,250.75", DataType::Currency), Some(Value::Money(12_507_500)));
    assert_eq!(parse_value("($420.50)", DataType::Currency), Some(Value::Money(-4_205_000)));
    assert_eq!(parse_value("€99.00", DataType::Currency), Some(Value::Money(990_000)));
    assert_eq!(parse_value("€2,50", DataType::Currency), Some(Value::Money(25_000)));
    assert_eq!(parse_value("€1.250,50", DataType::Currency), Some(Value::Money(12_505_000)));
    assert_eq!(parse_value("invalid", DataType::Currency), None);

    // 1,000 * $0.01 must equal $10.00 exact without IEEE-754 drift.
    let penny = parse_money_scaled("$0.01").unwrap();
    assert_eq!(penny * 1000, 10 * MONEY_SCALE);
}

#[test]
fn parses_multiple_date_formats_to_iso() {
    assert_eq!(parse_value("03/15/2026", DataType::Date), Some(Value::Str("2026-03-15".into())));
    assert_eq!(parse_value("25/03/2026", DataType::Date), Some(Value::Str("2026-03-25".into())));
    assert_eq!(parse_value("05.03.2026", DataType::Date), Some(Value::Str("2026-03-05".into())));
    assert_eq!(parse_value("2026-03-15", DataType::Date), Some(Value::Str("2026-03-15".into())));
    assert_eq!(parse_value("Mar 15, 2026", DataType::Date), Some(Value::Str("2026-03-15".into())));
    assert_eq!(parse_value("not-a-date", DataType::Date), None);
}

#[test]
fn parses_percentages_and_booleans() {
    assert_eq!(parse_value("12.5%", DataType::Float), Some(Value::Float(0.125)));
    assert_eq!(parse_value("yes", DataType::Bool), Some(Value::Bool(true)));
    assert_eq!(parse_value("NO", DataType::Bool), Some(Value::Bool(false)));
    assert_eq!(parse_value("", DataType::Int), Some(Value::Null));
}

#[test]
fn schema_signature_is_deterministic() {
    let s1 = Schema::new(vec![
        ColumnSpec::required("vendor", DataType::String),
        ColumnSpec::nullable("amount", DataType::Currency),
    ]);
    let s2 = s1.clone();
    assert_eq!(s1.signature(), s2.signature());
}
