use datafusion::arrow::record_batch::RecordBatch;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use shale_cache::{align_batch_to_schema, merge_arrow_schemas, ShaleCache};
use shale_connectors::{read_sheets, template_signature, SourceFile};
use shale_synthesizer::{infer_sheet_schema, sheet_headers_preview};
use shale_types::{ColumnSpec, Result, ShaleError};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantinedFile {
    pub source_uri: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateCluster {
    pub template_id: String,
    pub file_count: usize,
    pub sample_file: String,
    pub sheet_name: String,
    pub columns: Vec<ColumnSpec>,
    pub headers_preview: Vec<String>,
}

pub fn cluster_templates(sources: &[SourceFile]) -> Vec<TemplateCluster> {
    struct SheetMeta {
        template_id: String,
        sheet_name: String,
        sample_file: String,
        columns: Vec<ColumnSpec>,
        headers_preview: Vec<String>,
    }

    let per_file: Vec<Vec<SheetMeta>> = sources
        .par_iter()
        .map(|src| {
            let Ok(sheets) = read_sheets(src) else {
                return Vec::new();
            };
            sheets
                .into_iter()
                .filter(|s| !s.rows.is_empty())
                .map(|sheet| {
                    let template_id = template_signature(&sheet);
                    let schema = infer_sheet_schema(&sheet);
                    let headers_preview = sheet_headers_preview(&sheet);
                    SheetMeta {
                        template_id,
                        sheet_name: sheet.sheet_name,
                        sample_file: src.path.display().to_string(),
                        columns: schema.columns,
                        headers_preview,
                    }
                })
                .collect()
        })
        .collect();

    let mut groups: HashMap<(String, String), TemplateCluster> = HashMap::new();
    for entries in per_file {
        for m in entries {
            let key = (m.template_id.clone(), m.sheet_name.clone());
            groups
                .entry(key)
                .and_modify(|c| c.file_count += 1)
                .or_insert_with(|| TemplateCluster {
                    template_id: m.template_id,
                    file_count: 1,
                    sample_file: m.sample_file,
                    sheet_name: m.sheet_name,
                    columns: m.columns,
                    headers_preview: m.headers_preview,
                });
        }
    }

    let mut out: Vec<TemplateCluster> = groups.into_values().collect();
    out.sort_by(|a, b| b.file_count.cmp(&a.file_count).then_with(|| a.template_id.cmp(&b.template_id)));
    out
}

pub fn write_aligned_auto_parquet(
    cache: &ShaleCache,
    ds_key: &str,
    batches: &[RecordBatch],
    uri: &str,
) -> Result<PathBuf> {
    if batches.is_empty() {
        return Err(ShaleError::Engine(format!("no rows materialized for '{uri}'")));
    }
    let union_schema = merge_arrow_schemas(batches);
    let mut writer = cache.begin_parquet_stream(ds_key, union_schema.clone())?;
    for b in batches {
        let aligned = align_batch_to_schema(b, &union_schema)?;
        writer.write_batch(&aligned)?;
    }
    writer.finish()
}
