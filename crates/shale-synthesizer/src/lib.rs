pub mod classifier;
pub mod concepts;
pub mod llm;
pub mod plan;
pub mod structural;

pub use classifier::{classify_row, locate_footer_block, FooterBlock, RowKind};
pub use llm::LlmSynthesizer;
pub use plan::{ColumnMap, ColumnSource, ExtractionPlan, TotalCheck};
pub use structural::{infer_sheet_schema, sheet_headers_preview, StructuralSynthesizer};

use shale_connectors::RawSheet;
use shale_types::{Result, Schema};

pub trait Synthesizer: Send + Sync {
    fn synthesize(&self, sheet: &RawSheet, schema: &Schema) -> Result<ExtractionPlan>;
}
