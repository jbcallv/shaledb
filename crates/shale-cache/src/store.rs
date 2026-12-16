use datafusion::arrow::record_batch::RecordBatch;
use datafusion::parquet::arrow::ArrowWriter;
use datafusion::parquet::file::properties::WriterProperties;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use shale_synthesizer::ExtractionPlan;
use shale_types::{Result, ShaleError};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const FILE_INDEX: TableDefinition<&str, &[u8]> = TableDefinition::new("file_index");
const PLANS: TableDefinition<&str, &str> = TableDefinition::new("plans");
const ENGINE_CACHE_VERSION: &str = "v0.3.3";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedFileMeta {
    pub size_bytes: u64,
    pub mtime_nanos: u128,
    pub content_hash: String,
}

pub struct ShaleCache {
    root: PathBuf,
    db: Option<Database>,
}

impl ShaleCache {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(root.join("parquet"))?;
        let db = match Database::create(root.join("catalog.redb")) {
            Ok(db) => {
                let write_txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
                {
                    let _ = write_txn.open_table(FILE_INDEX).map_err(|e| ShaleError::Cache(e.to_string()))?;
                    let _ = write_txn.open_table(PLANS).map_err(|e| ShaleError::Cache(e.to_string()))?;
                }
                write_txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
                Some(db)
            }
            Err(_) => None,
        };
        Ok(Self { root, db })
    }

    pub fn plan_key(template_id: &str, schema_sig: &str) -> String {
        let mut h = blake3::Hasher::new();
        h.update(ENGINE_CACHE_VERSION.as_bytes());
        h.update(template_id.as_bytes());
        h.update(schema_sig.as_bytes());
        h.finalize().to_hex()[..24].to_string()
    }

    pub fn data_key(content_hash: &str, sheet_name: &str, schema_sig: &str) -> String {
        let mut h = blake3::Hasher::new();
        h.update(ENGINE_CACHE_VERSION.as_bytes());
        h.update(content_hash.as_bytes());
        h.update(sheet_name.as_bytes());
        h.update(schema_sig.as_bytes());
        h.finalize().to_hex()[..24].to_string()
    }

    pub fn dataset_key(items: &[(String, String)], schema_sig: &str) -> String {
        let mut h = blake3::Hasher::new();
        h.update(ENGINE_CACHE_VERSION.as_bytes());
        h.update(schema_sig.as_bytes());
        for (path, hash) in items {
            h.update(path.as_bytes());
            h.update(hash.as_bytes());
        }
        h.finalize().to_hex()[..24].to_string()
    }

    pub fn lookup_file_metas(&self, paths: &[String]) -> Result<HashMap<String, CachedFileMeta>> {
        let Some(db) = &self.db else { return Ok(HashMap::new()) };
        let read_txn = db.begin_read().map_err(|e| ShaleError::Cache(e.to_string()))?;
        let table = read_txn.open_table(FILE_INDEX).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let mut out = HashMap::with_capacity(paths.len());
        for p in paths {
            if let Some(guard) = table.get(p.as_str()).map_err(|e| ShaleError::Cache(e.to_string()))?
                && let Ok(meta) = serde_json::from_slice::<CachedFileMeta>(guard.value())
            {
                out.insert(p.clone(), meta);
            }
        }
        Ok(out)
    }

    pub fn upsert_file_metas(&self, entries: &[(String, CachedFileMeta)]) -> Result<()> {
        let Some(db) = &self.db else { return Ok(()) };
        if entries.is_empty() {
            return Ok(());
        }
        let write_txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
        {
            let mut table = write_txn.open_table(FILE_INDEX).map_err(|e| ShaleError::Cache(e.to_string()))?;
            for (path, meta) in entries {
                let bytes = serde_json::to_vec(meta).map_err(|e| ShaleError::Cache(e.to_string()))?;
                table.insert(path.as_str(), bytes.as_slice()).map_err(|e| ShaleError::Cache(e.to_string()))?;
            }
        }
        write_txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(())
    }

    pub fn get_plan(&self, key: &str) -> Result<Option<ExtractionPlan>> {
        let Some(db) = &self.db else { return Ok(None) };
        let read_txn = db.begin_read().map_err(|e| ShaleError::Cache(e.to_string()))?;
        let table = read_txn.open_table(PLANS).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let Some(guard) = table.get(key).map_err(|e| ShaleError::Cache(e.to_string()))? else {
            return Ok(None);
        };
        let plan = serde_json::from_str(guard.value()).map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(Some(plan))
    }

    pub fn put_plan(&self, key: &str, plan: &ExtractionPlan) -> Result<()> {
        let Some(db) = &self.db else { return Ok(()) };
        let json = serde_json::to_string(plan).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let write_txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
        {
            let mut table = write_txn.open_table(PLANS).map_err(|e| ShaleError::Cache(e.to_string()))?;
            table.insert(key, json.as_str()).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        write_txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(())
    }

    pub fn get_parquet(&self, key: &str) -> Option<PathBuf> {
        let path = self.root.join("parquet").join(format!("{key}.parquet"));
        path.exists().then_some(path)
    }

    pub fn put_parquet(&self, key: &str, batch: &RecordBatch) -> Result<PathBuf> {
        self.put_parquet_batches(key, std::slice::from_ref(batch))
    }

    pub fn put_parquet_batches(&self, key: &str, batches: &[RecordBatch]) -> Result<PathBuf> {
        let first = batches
            .first()
            .ok_or_else(|| ShaleError::Cache("cannot write empty parquet batch list".into()))?;
        let path = self.root.join("parquet").join(format!("{key}.parquet"));
        let tmp = self.root.join("parquet").join(format!("{key}.parquet.tmp"));
        let file = File::create(&tmp)?;
        let props = WriterProperties::builder().build();
        let mut writer = ArrowWriter::try_new(file, first.schema(), Some(props))
            .map_err(|e| ShaleError::Cache(e.to_string()))?;
        for batch in batches {
            if batch.num_rows() > 0 {
                writer.write(batch).map_err(|e| ShaleError::Cache(e.to_string()))?;
            }
        }
        writer.close().map_err(|e| ShaleError::Cache(e.to_string()))?;
        fs::rename(&tmp, &path)?;
        Ok(path)
    }
}
