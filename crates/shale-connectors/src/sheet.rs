use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RawCell {
    Empty,
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl RawCell {
    pub fn is_empty(&self) -> bool {
        matches!(self, RawCell::Empty) || matches!(self, RawCell::Str(s) if s.trim().is_empty())
    }

    pub fn as_text(&self) -> String {
        match self {
            RawCell::Empty => String::new(),
            RawCell::Str(s) => s.clone(),
            RawCell::Int(v) => v.to_string(),
            RawCell::Float(v) => {
                if v.fract() == 0.0 && v.abs() < 1e15 {
                    format!("{:.0}", v)
                } else {
                    v.to_string()
                }
            }
            RawCell::Bool(b) => b.to_string(),
        }
    }

    pub fn kind_code(&self) -> u8 {
        match self {
            RawCell::Empty => b'_',
            RawCell::Str(s) if s.trim().is_empty() => b'_',
            RawCell::Str(_) => b'S',
            RawCell::Int(_) => b'I',
            RawCell::Float(_) => b'F',
            RawCell::Bool(_) => b'B',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawSheet {
    pub source_uri: String,
    pub content_hash: String,
    pub sheet_name: String,
    pub rows: Vec<Vec<RawCell>>,
}

impl RawSheet {
    pub fn col_count(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    pub fn cell(&self, row: usize, col: usize) -> &RawCell {
        self.rows.get(row).and_then(|r| r.get(col)).unwrap_or(&RawCell::Empty)
    }

    pub fn non_empty_count(&self, row: usize) -> usize {
        self.rows.get(row).map_or(0, |r| r.iter().filter(|c| !c.is_empty()).count())
    }
}
