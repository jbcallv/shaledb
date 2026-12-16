use crate::value::DataType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExecutionMode {
    #[default]
    Strict,
    Semantic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnSpec {
    pub name: String,
    pub dtype: DataType,
    pub nullable: bool,
}

impl ColumnSpec {
    pub fn required(name: impl Into<String>, dtype: DataType) -> Self {
        Self { name: name.into(), dtype, nullable: false }
    }

    pub fn nullable(name: impl Into<String>, dtype: DataType) -> Self {
        Self { name: name.into(), dtype, nullable: true }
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
            .map(|c| format!("{}:{:?}:{}", c.name, c.dtype, c.nullable))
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
