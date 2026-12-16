use crate::value::DataType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExecutionMode {
    #[default]
    Strict,
    Semantic,
    Quarantine,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnSpec {
    pub name: String,
    pub dtype: DataType,
    pub nullable: bool,
    #[serde(default)]
    pub source_hint: Option<String>,
}

impl ColumnSpec {
    pub fn required(name: impl Into<String>, dtype: DataType) -> Self {
        Self { name: name.into(), dtype, nullable: false, source_hint: None }
    }

    pub fn nullable(name: impl Into<String>, dtype: DataType) -> Self {
        Self { name: name.into(), dtype, nullable: true, source_hint: None }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.source_hint = Some(hint.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schema {
    pub columns: Vec<ColumnSpec>,
}

impl Schema {
    pub fn new(columns: Vec<ColumnSpec>) -> Self {
        Self { columns }
    }

    pub fn signature(&self) -> String {
        self.columns
            .iter()
            .map(|c| {
                let hint = c.source_hint.as_deref().unwrap_or("");
                format!("{}:{:?}:{}:{}", c.name, c.dtype, c.nullable, hint)
            })
            .collect::<Vec<_>>()
            .join("|")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub source_uri: String,
    pub sheet: String,
    pub row: usize,
    pub content_hash: String,
}
