use crate::semantic::filter_batches_semantically;
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::datasource::MemTable;
use datafusion::prelude::{ParquetReadOptions, SessionConfig, SessionContext};
use shale_cache::{to_record_batch, ShaleCache};
use shale_connectors::{discover_sources, read_sheets, template_signature, RawCell, RawSheet};
use shale_lang::{parse_query, plan_query, QueryPlan};
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{parse_value, ColumnSpec, DataType, ExecutionMode, Result, Schema, ShaleError};
use shale_verifier::{verify_and_extract, VerificationReport};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct ExecutionStats {
    pub files_scanned: usize,
    pub sheets_processed: usize,
    pub cache_hits: usize,
    pub template_hits: usize,
    pub plans_synthesized: usize,
    pub elapsed_ms: u128,
}

pub struct QueryResult {
    pub batches: Vec<RecordBatch>,
    pub verifications: Vec<VerificationReport>,
    pub stats: ExecutionStats,
}

pub struct ShaleEngine {
    cache: ShaleCache,
    synthesizer: Box<dyn Synthesizer>,
}

impl ShaleEngine {
    pub fn new(cache_dir: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            cache: ShaleCache::new(cache_dir)?,
            synthesizer: Box::new(StructuralSynthesizer),
        })
    }

    pub fn with_synthesizer(mut self, synthesizer: Box<dyn Synthesizer>) -> Self {
        self.synthesizer = synthesizer;
        self
    }

    pub async fn execute(&self, query: &str) -> Result<QueryResult> {
        let start = Instant::now();
        let ast = parse_query(query)?;
        let plan = plan_query(&ast);
        let mut stats = ExecutionStats::default();
        let mut verifications = Vec::new();

        let config = SessionConfig::new()
            .set_bool("datafusion.execution.parquet.schema_force_view_types", false);
        let ctx = SessionContext::new_with_config(config);
        let primary_files = self.materialize_source(&plan.primary_uri, &plan.extract, plan.mode, &mut stats, &mut verifications)?;
        self.register_alias(&ctx, &plan.primary_alias, &primary_files, &plan.semantic_predicates)
            .await?;

        for (uri, alias, _) in &plan.joins {
            let join_schema = self.infer_source_schema(uri, &plan)?;
            let join_files = self.materialize_source(uri, &join_schema, plan.mode, &mut stats, &mut verifications)?;
            self.register_alias(&ctx, alias, &join_files, &[]).await?;
        }

        let df = ctx
            .sql(&plan.sql_query)
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        let batches = df.collect().await.map_err(|e| ShaleError::Engine(e.to_string()))?;
        stats.elapsed_ms = start.elapsed().as_millis();

        Ok(QueryResult { batches, verifications, stats })
    }

    fn materialize_source(
        &self,
        uri: &str,
        schema: &Schema,
        mode: ExecutionMode,
        stats: &mut ExecutionStats,
        verifications: &mut Vec<VerificationReport>,
    ) -> Result<Vec<PathBuf>> {
        let sources = discover_sources(uri)?;
        let schema_sig = schema.signature();
        let mut parquet_paths = Vec::new();

        for src in sources {
            stats.files_scanned += 1;
            let sheets = read_sheets(&src)?;
            let mut file_paths = Vec::new();
            let mut last_synth_err = None;

            for sheet in sheets {
                if sheet.rows.is_empty() {
                    continue;
                }
                stats.sheets_processed += 1;
                let dkey = ShaleCache::data_key(&sheet.content_hash, &sheet.sheet_name, &schema_sig);
                if let Some(cached) = self.cache.get_parquet(&dkey) {
                    stats.cache_hits += 1;
                    file_paths.push(cached);
                    continue;
                }

                let plan = match self.resolve_plan(&sheet, schema, &schema_sig, stats) {
                    Ok(p) => p,
                    Err(e @ ShaleError::Synthesis(_)) => {
                        last_synth_err = Some(e);
                        continue;
                    }
                    Err(e) => return Err(e),
                };

                let verified = verify_and_extract(&sheet, &plan, mode)?;
                verifications.push(verified.report.clone());
                let batch = to_record_batch(&verified)?;
                let pq = self.cache.put_parquet(&dkey, &batch)?;
                file_paths.push(pq);
            }

            if file_paths.is_empty()
                && let Some(err) = last_synth_err
            {
                return Err(err);
            }
            parquet_paths.extend(file_paths);
        }

        if parquet_paths.is_empty() {
            return Err(ShaleError::Engine(format!("no rows materialized for '{uri}'")));
        }
        Ok(parquet_paths)
    }

    fn resolve_plan(
        &self,
        sheet: &RawSheet,
        schema: &Schema,
        schema_sig: &str,
        stats: &mut ExecutionStats,
    ) -> Result<shale_synthesizer::ExtractionPlan> {
        let sig = template_signature(sheet);
        let pkey = ShaleCache::plan_key(&sig, schema_sig);
        if let Some(plan) = self.cache.get_plan(&pkey)? {
            stats.template_hits += 1;
            return Ok(plan);
        }
        let plan = self.synthesizer.synthesize(sheet, schema)?;
        stats.plans_synthesized += 1;
        self.cache.put_plan(&pkey, &plan)?;
        Ok(plan)
    }

    async fn register_alias(
        &self,
        ctx: &SessionContext,
        alias: &str,
        paths: &[PathBuf],
        semantic_predicates: &[String],
    ) -> Result<()> {
        let str_paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        let df = ctx
            .read_parquet(str_paths, ParquetReadOptions::default())
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?;

        if semantic_predicates.is_empty() {
            ctx.register_table(alias, df.into_view())
                .map_err(|e| ShaleError::Engine(e.to_string()))?;
            return Ok(());
        }

        let schema = Arc::new(df.schema().as_arrow().clone());
        let batches = df.collect().await.map_err(|e| ShaleError::Engine(e.to_string()))?;
        let filtered = filter_batches_semantically(batches, semantic_predicates)?;
        let table = MemTable::try_new(schema, vec![filtered])
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        ctx.register_table(alias, Arc::new(table))
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        Ok(())
    }

    fn infer_source_schema(&self, uri: &str, _plan: &QueryPlan) -> Result<Schema> {
        let sources = discover_sources(uri)?;
        let sheets = read_sheets(&sources[0])?;
        let sheet = sheets
            .into_iter()
            .find(|s| !s.rows.is_empty())
            .ok_or_else(|| ShaleError::Connector(format!("empty join source '{uri}'")))?;

        let header_idx = sheet
            .rows
            .iter()
            .position(|r| r.iter().filter(|c| !c.is_empty()).count() >= 1)
            .unwrap_or(0);
        let headers = &sheet.rows[header_idx];
        let sample_row = sheet.rows.get(header_idx + 1);

        let cols = headers
            .iter()
            .enumerate()
            .filter(|(_, h)| !h.is_empty())
            .map(|(idx, h)| {
                let name = h.as_text().trim().to_ascii_lowercase().replace(' ', "_");
                let dtype = sample_row
                    .and_then(|r| r.get(idx))
                    .map_or(DataType::String, infer_cell_type);
                ColumnSpec::nullable(name, dtype)
            })
            .collect();

        Ok(Schema::new(cols))
    }
}

fn infer_cell_type(cell: &RawCell) -> DataType {
    match cell {
        RawCell::Int(_) => DataType::Int,
        RawCell::Float(_) => DataType::Float,
        RawCell::Bool(_) => DataType::Bool,
        RawCell::Str(s) => {
            if parse_value(s, DataType::Int).is_some_and(|v| !v.is_null()) {
                DataType::Int
            } else if parse_value(s, DataType::Currency).is_some_and(|v| !v.is_null()) {
                DataType::Currency
            } else {
                DataType::String
            }
        }
        RawCell::Empty => DataType::String,
    }
}
