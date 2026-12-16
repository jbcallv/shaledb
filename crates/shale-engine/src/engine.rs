use crate::schema_ops::{cluster_templates, write_aligned_auto_parquet, QuarantinedFile, TemplateCluster};
use crate::semantic::filter_batches_semantically;
use crate::sink::{execute_sink, project_batches};
use crate::udf::build_udfs;
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::datasource::MemTable;
use datafusion::logical_expr::ScalarUDF;
use datafusion::prelude::{ParquetReadOptions, SessionConfig, SessionContext};
use rayon::prelude::*;
use shale_cache::{empty_record_batch, to_record_batch, CachedFileMeta, ShaleCache, StreamingParquetWriter};
use shale_connectors::{
    discover_dir_entries, discover_entries, hash_file, is_remote_uri, read_sheets,
    resolve_remote_entries, template_signature, CloudAuth, FileEntry, RawCell, RawSheet, SourceFile,
    SourceFormat,
};
use shale_lang::{parse_query, plan_query, QueryPlan, SourceTarget};
use shale_synthesizer::{infer_sheet_schema, ExtractionPlan, StructuralSynthesizer, Synthesizer};
use shale_types::{parse_value, ColumnSpec, DataType, ExecutionMode, Result, Schema, ShaleError};
use shale_verifier::{verify_and_extract, VerificationReport};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct ExecutionStats {
    pub files_scanned: usize,
    pub sheets_processed: usize,
    pub cache_hits: usize,
    pub template_hits: usize,
    pub plans_synthesized: usize,
    pub rows_written: usize,
    pub sink_skipped: bool,
    pub quarantined_count: usize,
    pub elapsed_ms: u128,
}

pub struct QueryResult {
    pub batches: Vec<RecordBatch>,
    pub verifications: Vec<VerificationReport>,
    pub quarantined: Vec<QuarantinedFile>,
    pub stats: ExecutionStats,
}

pub struct ShaleEngine {
    cache: ShaleCache,
    synthesizer: Box<dyn Synthesizer>,
    synthesis_lock: Mutex<()>,
    udfs: Vec<ScalarUDF>,
    cloud_only: bool,
}

impl ShaleEngine {
    pub fn new(cache_dir: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            cache: ShaleCache::new(cache_dir)?,
            synthesizer: Box::new(StructuralSynthesizer),
            synthesis_lock: Mutex::new(()),
            udfs: build_udfs(),
            cloud_only: false,
        })
    }

    pub fn with_cloud_only(mut self, enabled: bool) -> Self {
        self.cloud_only = enabled;
        self
    }

    pub fn with_synthesizer(mut self, synthesizer: Box<dyn Synthesizer>) -> Self {
        self.synthesizer = synthesizer;
        self
    }

    pub fn cache_root(&self) -> &Path {
        self.cache.root()
    }

    pub fn discover_schemas(&self, uri: &str, auth: &CloudAuth) -> Result<Vec<TemplateCluster>> {
        let entries = self.discover_uri(uri, auth)?;
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let sources = self.resolve_hashes(&entries)?;
        Ok(cluster_templates(&sources))
    }

    pub async fn execute(&self, query: &str) -> Result<QueryResult> {
        self.execute_with_auth(query, &CloudAuth::from_env()).await
    }

    pub async fn execute_with_auth(&self, query: &str, auth: &CloudAuth) -> Result<QueryResult> {
        let start = Instant::now();
        let ast = parse_query(query)?;
        let plan = plan_query(&ast);
        if self.cloud_only {
            validate_cloud_only_plan(&plan)?;
        }
        let mut stats = ExecutionStats::default();
        let mut verifications = Vec::new();
        let mut quarantined = Vec::new();

        let config = SessionConfig::new()
            .set_bool("datafusion.execution.parquet.schema_force_view_types", false);
        let ctx = SessionContext::new_with_config(config);
        for udf in &self.udfs {
            ctx.register_udf(udf.clone());
        }

        for (cte_name, cte_plan) in &plan.ctes {
            let df = self
                .execute_plan_df(&ctx, cte_plan, auth, &mut stats, &mut verifications, &mut quarantined)
                .await?;
            ctx.register_table(cte_name, df.into_view())
                .map_err(|e| ShaleError::Engine(e.to_string()))?;
        }

        let df = self
            .execute_plan_df(&ctx, &plan, auth, &mut stats, &mut verifications, &mut quarantined)
            .await?;
        let schema = Arc::new(df.schema().as_arrow().clone());
        let mut batches = df.collect().await.map_err(|e| ShaleError::Engine(e.to_string()))?;

        if let Some(sink) = &plan.into_sink {
            let (projected_schema, projected_batches) = project_batches(&schema, &batches, &sink.values)?;
            let (rows_written, skipped) =
                execute_sink(&self.cache, sink, &projected_schema, &projected_batches).await?;
            batches = projected_batches;
            stats.rows_written = rows_written;
            stats.sink_skipped = skipped;
        }

        stats.elapsed_ms = start.elapsed().as_millis();

        Ok(QueryResult { batches, verifications, quarantined, stats })
    }

    async fn execute_plan_df(
        &self,
        ctx: &SessionContext,
        plan: &QueryPlan,
        auth: &CloudAuth,
        stats: &mut ExecutionStats,
        verifications: &mut Vec<VerificationReport>,
        quarantined: &mut Vec<QuarantinedFile>,
    ) -> Result<datafusion::prelude::DataFrame> {
        match &plan.primary_target {
            SourceTarget::Uri(uri) => {
                let pq = self.materialize_source(
                    uri,
                    &plan.extract,
                    plan.auto_extract,
                    plan.mode,
                    auth,
                    stats,
                    verifications,
                    quarantined,
                )?;
                match pq {
                    Some(path) => {
                        self.register_alias(ctx, &plan.primary_alias, &[path], &plan.semantic_predicates)
                            .await?;
                    }
                    None => {
                        self.register_empty_alias(ctx, &plan.primary_alias, &plan.extract)?;
                    }
                }
            }
            SourceTarget::Cte(cte_name) => {
                if cte_name != &plan.primary_alias {
                    let df = ctx.table(cte_name).await.map_err(|e| ShaleError::Engine(e.to_string()))?;
                    ctx.register_table(&plan.primary_alias, df.into_view())
                        .map_err(|e| ShaleError::Engine(e.to_string()))?;
                }
            }
        }

        for (target, alias, _) in &plan.joins {
            match target {
                SourceTarget::Uri(uri) => {
                    let join_schema = self.infer_source_schema(uri, auth)?;
                    let pq = self.materialize_source(
                        uri,
                        &join_schema,
                        false,
                        plan.mode,
                        auth,
                        stats,
                        verifications,
                        quarantined,
                    )?;
                    match pq {
                        Some(path) => self.register_alias(ctx, alias, &[path], &[]).await?,
                        None => self.register_empty_alias(ctx, alias, &join_schema)?,
                    }
                }
                SourceTarget::Cte(cte_name) => {
                    if cte_name != alias {
                        let df = ctx.table(cte_name).await.map_err(|e| ShaleError::Engine(e.to_string()))?;
                        ctx.register_table(alias, df.into_view())
                            .map_err(|e| ShaleError::Engine(e.to_string()))?;
                    }
                }
            }
        }

        ctx.sql(&plan.sql_query)
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))
    }

    fn discover_uri(&self, uri: &str, auth: &CloudAuth) -> Result<Vec<FileEntry>> {
        if is_remote_uri(uri) {
            resolve_remote_entries(uri, self.cache.root(), auth)
        } else if Path::new(uri).is_dir() {
            discover_dir_entries(Path::new(uri))
        } else {
            discover_entries(uri)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn materialize_source(
        &self,
        uri: &str,
        schema: &Schema,
        auto_extract: bool,
        mode: ExecutionMode,
        auth: &CloudAuth,
        stats: &mut ExecutionStats,
        verifications: &mut Vec<VerificationReport>,
        quarantined: &mut Vec<QuarantinedFile>,
    ) -> Result<Option<PathBuf>> {
        let entries = self.discover_uri(uri, auth)?;
        if entries.is_empty() {
            if matches!(mode, ExecutionMode::Quarantine | ExecutionMode::Semantic) {
                return Ok(None);
            }
            return Err(ShaleError::Connector(format!("no supported sources matched '{uri}'")));
        }
        let sources = self.resolve_hashes(&entries)?;
        stats.files_scanned += sources.len();

        let mode_tag = mode_cache_tag(mode);
        let schema_sig = if auto_extract { "auto_v1".into() } else { schema.signature() };
        let hash_pairs: Vec<(String, String)> = sources
            .iter()
            .map(|s| (s.path.display().to_string(), s.content_hash.clone()))
            .collect();
        let ds_key = ShaleCache::dataset_key(&hash_pairs, &format!("{mode_tag}:{schema_sig}"));
        let quar_key = format!("quar:{ds_key}");

        if let Some(compacted) = self.cache.get_parquet(&ds_key) {
            stats.cache_hits += sources.len();
            if mode == ExecutionMode::Quarantine
                && let Some(raw) = self.cache.get_sink_state(&quar_key)?
                && let Ok(cached_q) = serde_json::from_str::<Vec<QuarantinedFile>>(&raw)
            {
                stats.quarantined_count += cached_q.len();
                quarantined.extend(cached_q);
            }
            return Ok(Some(compacted));
        }

        let sheets_count = AtomicUsize::new(0);
        let template_hits = AtomicUsize::new(0);
        let synthesized = AtomicUsize::new(0);
        let shard_hits = AtomicUsize::new(0);
        let mut stream: Option<StreamingParquetWriter> = None;
        let mut auto_batches: Vec<RecordBatch> = Vec::new();
        let mut local_quar: Vec<QuarantinedFile> = Vec::new();

        for chunk in sources.chunks(256) {
            type FileBatchOut = (String, Result<(Vec<RecordBatch>, Vec<VerificationReport>)>);
            let per_file: Vec<FileBatchOut> = chunk
                .par_iter()
                .map(|src| {
                    let uri = src.path.display().to_string();
                    let res = self.process_file_or_shard(
                        src,
                        schema,
                        &schema_sig,
                        auto_extract,
                        mode,
                        &sheets_count,
                        &template_hits,
                        &synthesized,
                        &shard_hits,
                    );
                    (uri, res)
                })
                .collect();

            for (source_uri, res) in per_file {
                match res {
                    Ok((batches, reps)) => {
                        if auto_extract {
                            auto_batches.extend(batches);
                        } else {
                            for b in batches {
                                if stream.is_none() {
                                    stream = Some(self.cache.begin_parquet_stream(&ds_key, b.schema())?);
                                }
                                if let Some(w) = stream.as_mut() {
                                    w.write_batch(&b)?;
                                }
                            }
                        }
                        if verifications.len() < 1000 {
                            verifications.extend(reps);
                        }
                    }
                    Err(e @ (ShaleError::Synthesis(_) | ShaleError::Connector(_) | ShaleError::Verification(_) | ShaleError::StrictType { .. }))
                        if mode == ExecutionMode::Semantic || mode == ExecutionMode::Quarantine =>
                    {
                        if mode == ExecutionMode::Quarantine {
                            local_quar.push(QuarantinedFile { source_uri, reason: e.to_string() });
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        }

        stats.sheets_processed += sheets_count.load(Ordering::Relaxed);
        stats.template_hits += template_hits.load(Ordering::Relaxed);
        stats.plans_synthesized += synthesized.load(Ordering::Relaxed);
        stats.cache_hits += shard_hits.load(Ordering::Relaxed);
        stats.quarantined_count += local_quar.len();
        if mode == ExecutionMode::Quarantine && !local_quar.is_empty() {
            let _ = self.cache.put_sink_state(&quar_key, &serde_json::to_string(&local_quar).unwrap_or_default());
        }
        quarantined.extend(local_quar);

        if auto_extract {
            if auto_batches.is_empty() {
                if matches!(mode, ExecutionMode::Quarantine | ExecutionMode::Semantic) {
                    return Ok(None);
                }
                return Err(ShaleError::Engine(format!("no rows materialized for '{uri}'")));
            }
            return write_aligned_auto_parquet(&self.cache, &ds_key, &auto_batches, uri).map(Some);
        }

        let Some(writer) = stream else {
            if matches!(mode, ExecutionMode::Quarantine | ExecutionMode::Semantic) {
                return Ok(None);
            }
            return Err(ShaleError::Engine(format!("no rows materialized for '{uri}'")));
        };
        writer.finish().map(Some)
    }

    fn resolve_hashes(&self, entries: &[FileEntry]) -> Result<Vec<SourceFile>> {
        let paths: Vec<String> = entries.iter().map(|e| e.path.display().to_string()).collect();
        let cached = self.cache.lookup_file_metas(&paths)?;
        let mut to_upsert = Vec::new();
        let mut out = Vec::with_capacity(entries.len());

        type HashOutcome = Result<(SourceFile, Option<(String, CachedFileMeta)>)>;
        let computed: Vec<HashOutcome> = entries
            .par_iter()
            .map(|e| {
                let p_str = e.path.display().to_string();
                if e.format == SourceFormat::Postgres {
                    let hash = blake3::hash(p_str.as_bytes()).to_hex().to_string();
                    return Ok((SourceFile { path: e.path.clone(), format: e.format, content_hash: hash }, None));
                }
                if let Some(m) = cached.get(&p_str)
                    && m.size_bytes == e.size_bytes
                    && m.mtime_nanos == e.mtime_nanos
                {
                    return Ok((
                        SourceFile {
                            path: e.path.clone(),
                            format: e.format,
                            content_hash: m.content_hash.clone(),
                        },
                        None,
                    ));
                }
                let hash = hash_file(&e.path)?;
                let meta = CachedFileMeta {
                    size_bytes: e.size_bytes,
                    mtime_nanos: e.mtime_nanos,
                    content_hash: hash.clone(),
                };
                Ok((
                    SourceFile { path: e.path.clone(), format: e.format, content_hash: hash },
                    Some((p_str, meta)),
                ))
            })
            .collect();

        for item in computed {
            let (src, new_meta) = item?;
            out.push(src);
            if let Some(kv) = new_meta {
                to_upsert.push(kv);
            }
        }
        self.cache.upsert_file_metas(&to_upsert)?;
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn process_file_or_shard(
        &self,
        src: &SourceFile,
        schema: &Schema,
        schema_sig: &str,
        auto_extract: bool,
        mode: ExecutionMode,
        sheets_count: &AtomicUsize,
        template_hits: &AtomicUsize,
        synthesized: &AtomicUsize,
        shard_hits: &AtomicUsize,
    ) -> Result<(Vec<RecordBatch>, Vec<VerificationReport>)> {
        let mode_tag = if mode == ExecutionMode::Semantic { "sem" } else { "strict" };
        let shard_key = ShaleCache::data_key(&src.content_hash, mode_tag, schema_sig);
        if let Some(batches) = self.cache.get_shard_batches(&shard_key) {
            shard_hits.fetch_add(1, Ordering::Relaxed);
            return Ok((batches, Vec::new()));
        }

        let sheets = read_sheets(src)?;
        let mut batches = Vec::new();
        let mut reports = Vec::new();
        let mut last_synth_err = None;

        for sheet in sheets {
            if sheet.rows.is_empty() {
                continue;
            }
            sheets_count.fetch_add(1, Ordering::Relaxed);
            let sheet_schema = if auto_extract {
                let inferred = infer_sheet_schema(&sheet);
                if inferred.columns.is_empty() {
                    continue;
                }
                inferred
            } else {
                schema.clone()
            };
            let sheet_sig = if auto_extract { sheet_schema.signature() } else { schema_sig.to_string() };
            let plan = match self.resolve_plan(&sheet, &sheet_schema, &sheet_sig, template_hits, synthesized) {
                Ok(p) => p,
                Err(e @ ShaleError::Synthesis(_)) => {
                    last_synth_err = Some(e);
                    continue;
                }
                Err(e) => return Err(e),
            };
            let verified = verify_and_extract(&sheet, &plan, mode)?;
            reports.push(verified.report.clone());
            batches.push(to_record_batch(&verified)?);
        }

        if batches.is_empty()
            && let Some(err) = last_synth_err
        {
            return Err(err);
        }
        if !batches.is_empty() && !auto_extract {
            let _ = self.cache.put_shard_batches(&shard_key, &batches);
        }
        Ok((batches, reports))
    }

    fn resolve_plan(
        &self,
        sheet: &RawSheet,
        schema: &Schema,
        schema_sig: &str,
        template_hits: &AtomicUsize,
        synthesized: &AtomicUsize,
    ) -> Result<ExtractionPlan> {
        let sig = template_signature(sheet);
        let pkey = ShaleCache::plan_key(&sig, schema_sig);
        if let Some(plan) = self.cache.get_plan(&pkey)? {
            template_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(plan);
        }
        let _guard = self.synthesis_lock.lock().map_err(|e| ShaleError::Engine(e.to_string()))?;
        if let Some(plan) = self.cache.get_plan(&pkey)? {
            template_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(plan);
        }
        let plan = self.synthesizer.synthesize(sheet, schema)?;
        synthesized.fetch_add(1, Ordering::Relaxed);
        let _ = self.cache.put_plan(&pkey, &plan);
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

        let _ = ctx.deregister_table(alias);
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

    fn register_empty_alias(&self, ctx: &SessionContext, alias: &str, schema: &Schema) -> Result<()> {
        let _ = ctx.deregister_table(alias);
        let fallback;
        let effective = if schema.columns.is_empty() {
            fallback = Schema::new(vec![ColumnSpec {
                name: "_empty".into(),
                dtype: DataType::String,
                nullable: true,
                source_hint: None,
            }]);
            &fallback
        } else {
            schema
        };
        let empty = empty_record_batch(effective)?;
        let table = MemTable::try_new(empty.schema(), vec![vec![empty]])
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        ctx.register_table(alias, Arc::new(table))
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        Ok(())
    }

    fn infer_source_schema(&self, uri: &str, auth: &CloudAuth) -> Result<Schema> {
        let entries = self.discover_uri(uri, auth)?;
        let sources = self.resolve_hashes(&entries[..1])?;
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
        let mut seen = HashMap::new();

        let cols = headers
            .iter()
            .enumerate()
            .filter(|(_, h)| !h.is_empty())
            .map(|(idx, h)| {
                let base = h.as_text().trim().to_ascii_lowercase().replace(' ', "_");
                let count = seen.entry(base.clone()).and_modify(|c| *c += 1).or_insert(0usize);
                let name = if *count == 0 { base } else { format!("{base}_{count}") };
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

fn mode_cache_tag(mode: ExecutionMode) -> &'static str {
    match mode {
        ExecutionMode::Strict => "strict",
        ExecutionMode::Semantic => "sem",
        ExecutionMode::Quarantine => "quar",
    }
}

fn validate_cloud_only_plan(plan: &QueryPlan) -> Result<()> {
    for (_, cte) in &plan.ctes {
        validate_cloud_only_plan(cte)?;
    }
    if let SourceTarget::Uri(uri) = &plan.primary_target {
        enforce_cloud_source_uri(uri)?;
    }
    for (target, _, _) in &plan.joins {
        if let SourceTarget::Uri(uri) = target {
            enforce_cloud_source_uri(uri)?;
        }
    }
    if let Some(sink) = &plan.into_sink
        && sink.kind != shale_lang::SinkKind::Postgres
    {
        return Err(ShaleError::Engine("hosted mode only allows postgres INTO destinations".into()));
    }
    Ok(())
}

fn enforce_cloud_source_uri(uri: &str) -> Result<()> {
    if uri.starts_with("postgres://") || uri.starts_with("postgresql://") {
        return Err(ShaleError::Engine("postgres:// is only allowed in INTO sinks in hosted mode".into()));
    }
    if !is_remote_uri(uri) {
        return Err(ShaleError::Engine(format!("local paths are disabled in hosted mode: '{uri}'")));
    }
    Ok(())
}
