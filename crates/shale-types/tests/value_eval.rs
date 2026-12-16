use shale_types::{parse_value, ColumnSpec, DataType, Schema, Value};

#[test]
fn parses_standard_and_parenthesized_currencies() {
    assert_eq!(parse_value("$1,250.75", DataType::Currency), Some(Value::Float(1250.75)));
    assert_eq!(parse_value("($420.50)", DataType::Currency), Some(Value::Float(-420.50)));
    assert_eq!(parse_value("€99.00", DataType::Currency), Some(Value::Float(99.0)));
    assert_eq!(parse_value("invalid", DataType::Currency), None);
}

#[test]
fn parses_multiple_date_formats_to_iso() {
    assert_eq!(parse_value("03/15/2026", DataType::Date), Some(Value::Str("2026-03-15".into())));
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
