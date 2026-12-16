use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataType {
    String,
    Int,
    Float,
    Currency,
    Date,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Float(v) => Some(*v),
            Value::Int(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

pub fn parse_value(raw: &str, dtype: DataType) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") || trimmed == "-" {
        return Some(Value::Null);
    }

    match dtype {
        DataType::String => Some(Value::Str(trimmed.to_string())),
        DataType::Int => parse_int(trimmed).map(Value::Int),
        DataType::Float => parse_float(trimmed).map(Value::Float),
        DataType::Currency => parse_currency(trimmed).map(Value::Float),
        DataType::Date => parse_date(trimmed).map(Value::Str),
        DataType::Bool => parse_bool(trimmed).map(Value::Bool),
    }
}

fn parse_int(s: &str) -> Option<i64> {
    s.replace(',', "").parse::<i64>().ok()
}

fn parse_float(s: &str) -> Option<f64> {
    let clean = s.replace(',', "");
    let v = clean.strip_suffix('%').map_or_else(|| clean.parse::<f64>().ok(), |n| n.parse::<f64>().ok().map(|x| x / 100.0))?;
    v.is_finite().then_some(v)
}

pub fn parse_currency(s: &str) -> Option<f64> {
    let (neg, inner) = match s.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        Some(wrapped) => (true, wrapped.trim()),
        None => (false, s),
    };
    let stripped = inner
        .trim_start_matches(['$', '€', '£', '¥'])
        .trim()
        .replace(',', "");
    let val = stripped.parse::<f64>().ok()?;
    val.is_finite().then_some(if neg { -val } else { val })
}

fn parse_date(s: &str) -> Option<String> {
    const FORMATS: [&str; 6] = [
        "%Y-%m-%d",
        "%m/%d/%Y",
        "%m/%d/%y",
        "%Y/%m/%d",
        "%b %d, %Y",
        "%d-%b-%Y",
    ];
    for fmt in FORMATS {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return Some(d.format("%Y-%m-%d").to_string());
        }
    }
    None
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "yes" | "y" | "1" => Some(true),
        "false" | "no" | "n" | "0" => Some(false),
        _ => None,
    }
}
