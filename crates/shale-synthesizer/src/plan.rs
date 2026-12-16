use serde::{Deserialize, Serialize};
use shale_types::DataType;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnSource {
    TableCol(usize),
    Metadata {
        row: usize,
        col: usize,
        strip_prefix: Option<String>,
        range_part: Option<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMap {
    pub source: ColumnSource,
    pub source_header: String,
    pub target_name: String,
    pub dtype: DataType,
    pub nullable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotalCheck {
    pub target_col: String,
    pub cell_col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractionPlan {
    pub template_id: String,
    pub header_row: usize,
    pub data_start_row: usize,
    pub columns: Vec<ColumnMap>,
    pub skip_keywords: Vec<String>,
    pub end_markers: Vec<String>,
    pub total_checks: Vec<TotalCheck>,
}
