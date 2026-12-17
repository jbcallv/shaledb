use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Fixed decimal scale for exact money verification ($1.00 = 10_000, $0.01 = 100).
pub const MONEY_SCALE: i128 = 10_000;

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
    Money(i128),
    Bool(bool),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Float(v) => Some(*v),
            Value::Int(v) => Some(*v as f64),
            Value::Money(m) => Some(*m as f64 / MONEY_SCALE as f64),
            _ => None,
        }
    }

    pub fn as_money_scaled(&self) -> Option<i128> {
        match self {
            Value::Money(m) => Some(*m),
            Value::Int(v) => i128::from(*v).checked_mul(MONEY_SCALE),
            Value::Float(v) => f64_to_money_scaled(*v),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

pub fn f64_to_money_scaled(v: f64) -> Option<i128> {
    if !v.is_finite() {
        return None;
    }
    let scaled = (v * MONEY_SCALE as f64).round();
    if scaled >= i128::MIN as f64 && scaled <= i128::MAX as f64 {
        Some(scaled as i128)
    } else {
        None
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
        DataType::Currency => parse_money_scaled(trimmed).map(Value::Money),
        DataType::Date => parse_date(trimmed).map(Value::Str),
        DataType::Bool => parse_bool(trimmed).map(Value::Bool),
    }
}

fn parse_int(s: &str) -> Option<i64> {
    s.replace(',', "").parse::<i64>().ok()
}

fn parse_float(s: &str) -> Option<f64> {
    let (pct, core) = match s.trim().strip_suffix('%') {
        Some(n) => (true, n.trim()),
        None => (false, s.trim()),
    };
    let clean = normalize_decimal(core)?;
    let v = clean.parse::<f64>().ok()?;
    let out = if pct { v / 100.0 } else { v };
    out.is_finite().then_some(out)
}

pub fn parse_currency(s: &str) -> Option<f64> {
    parse_money_scaled(s).map(|m| m as f64 / MONEY_SCALE as f64)
}

pub fn parse_money_scaled(s: &str) -> Option<i128> {
    let trimmed = s.trim();
    let (paren_neg, inner) = match trimmed.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        Some(wrapped) => (true, wrapped.trim()),
        None => (false, trimmed),
    };
    let (sign1_neg, after_sign1) = strip_sign(inner);
    let after_sym = after_sign1.trim_start_matches(['$', '€', '£', '¥']).trim();
    let (sign2_neg, body) = strip_sign(after_sym);
    let neg = paren_neg ^ sign1_neg ^ sign2_neg;

    let norm = normalize_decimal(body)?;
    let digits_only = norm.trim_start_matches(['+', '-']);
    let (int_part, frac_part) = match digits_only.split_once('.') {
        Some((i, f)) => (i, f),
        None => (digits_only, ""),
    };
    if (int_part.is_empty() && frac_part.is_empty())
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let whole: i128 = if int_part.is_empty() { 0 } else { int_part.parse().ok()? };
    let mut frac_scaled = 0i128;
    let mut mult = MONEY_SCALE / 10;
    for b in frac_part.bytes().take(4) {
        frac_scaled += i128::from(b - b'0') * mult;
        mult /= 10;
    }
    if let Some(&fifth) = frac_part.as_bytes().get(4)
        && fifth >= b'5'
    {
        frac_scaled += 1;
    }
    let abs_val = whole.checked_mul(MONEY_SCALE)?.checked_add(frac_scaled)?;
    Some(if neg { -abs_val } else { abs_val })
}

pub fn cell_money_scaled(raw_text: &str) -> Option<i128> {
    parse_money_scaled(raw_text)
}

fn strip_sign(s: &str) -> (bool, &str) {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix('-') {
        (true, rest.trim())
    } else if let Some(rest) = t.strip_prefix('+') {
        (false, rest.trim())
    } else {
        (false, t)
    }
}

fn normalize_decimal(raw: &str) -> Option<String> {
    let s = raw.trim().replace(' ', "");
    if s.is_empty() {
        return None;
    }
    let has_dot = s.contains('.');
    let has_comma = s.contains(',');

    let out = match (has_dot, has_comma) {
        (false, false) => s,
        (true, false) => {
            if s.matches('.').count() > 1 {
                s.replace('.', "")
            } else {
                s
            }
        }
        (false, true) => {
            let commas = s.matches(',').count();
            if commas == 1 {
                let (_, after) = s.split_once(',').unwrap_or(("", ""));
                if after.len() == 3 {
                    s.replace(',', "")
                } else {
                    s.replace(',', ".")
                }
            } else {
                s.replace(',', "")
            }
        }
        (true, true) => {
            let last_dot = s.rfind('.').unwrap_or(0);
            let last_comma = s.rfind(',').unwrap_or(0);
            if last_comma > last_dot {
                s.replace('.', "").replace(',', ".")
            } else {
                s.replace(',', "")
            }
        }
    };
    Some(out)
}

fn parse_date(s: &str) -> Option<String> {
    let dmy_env = std::env::var("SHALE_DATE_ORDER").is_ok_and(|v| v.eq_ignore_ascii_case("dmy"));
    if dmy_env {
        for fmt in ["%d/%m/%Y", "%d/%m/%y", "%d.%m.%Y", "%Y-%m-%d", "%Y/%m/%d"] {
            if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
                return Some(d.format("%Y-%m-%d").to_string());
            }
        }
    }
    const FORMATS: [&str; 8] = [
        "%Y-%m-%d",
        "%m/%d/%Y",
        "%m/%d/%y",
        "%Y/%m/%d",
        "%b %d, %Y",
        "%d-%b-%Y",
        "%d.%m.%Y",
        "%d/%m/%Y",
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
