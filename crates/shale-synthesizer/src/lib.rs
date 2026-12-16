pub mod llm;
pub mod plan;
pub mod structural;

pub use llm::LlmSynthesizer;
pub use plan::{ColumnMap, ColumnSource, ExtractionPlan, TotalCheck};
pub use structural::StructuralSynthesizer;

use shale_connectors::RawSheet;
use shale_types::{Result, Schema};

pub trait Synthesizer: Send + Sync {
    fn synthesize(&self, sheet: &RawSheet, schema: &Schema) -> Result<ExtractionPlan>;
}
