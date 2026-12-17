use datafusion::arrow::datatypes::SchemaRef;
use datafusion::arrow::ipc::reader::FileReader as IpcReader;
use datafusion::arrow::ipc::writer::FileWriter as IpcWriter;
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::parquet::arrow::ArrowWriter;
use datafusion::parquet::basic::Compression;
use datafusion::parquet::file::properties::WriterProperties;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use shale_synthesizer::ExtractionPlan;
use shale_types::{Result, ShaleError};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const FILE_INDEX: TableDefinition<&str, &[u8]> = TableDefinition::new("file_index_bin");
const PLANS: TableDefinition<&str, &str> = TableDefinition::new("plans");
const SINKS: TableDefinition<&str, &str> = TableDefinition::new("sinks");
const ENGINE_CACHE_VERSION: &str = "v0.5.0";

fn unique_tmp(dest: &Path) -> PathBuf {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    PathBuf::from(format!("{}.{}.{}.tmp", dest.display(), std::process::id(), seq))
}

#[derive(Debug, Clone)]
pub struct CachedFileMeta {
    pub size_bytes: u64,
    pub mtime_nanos: u128,
    pub ctime_nanos: i64,
    pub content_hash: String,
}

impl CachedFileMeta {
    fn encode(&self) -> Option<[u8; 64]> {
        let hash_bytes = hex_to_32(&self.content_hash)?;
        let mut buf = [0u8; 64];
        buf[..8].copy_from_slice(&self.size_bytes.to_le_bytes());
        buf[8..24].copy_from_slice(&self.mtime_nanos.to_le_bytes());
        buf[24..32].copy_from_slice(&self.ctime_nanos.to_le_bytes());
        buf[32..64].copy_from_slice(&hash_bytes);
        Some(buf)
    }

    fn decode(buf: &[u8]) -> Option<Self> {
        if buf.len() != 64 {
            return None;
        }
        let size_bytes = u64::from_le_bytes(buf[..8].try_into().ok()?);
        let mtime_nanos = u128::from_le_bytes(buf[8..24].try_into().ok()?);
        let ctime_nanos = i64::from_le_bytes(buf[24..32].try_into().ok()?);
        let content_hash = bytes_to_hex(&buf[32..64]);
        Some(Self { size_bytes, mtime_nanos, ctime_nanos, content_hash })
    }
}

pub struct StreamingParquetWriter {
    writer: ArrowWriter<File>,
    tmp: PathBuf,
    dest: PathBuf,
    rows_written: usize,
}

impl StreamingParquetWriter {
    pub fn write_batch(&mut self, batch: &RecordBatch) -> Result<()> {
        if batch.num_rows() > 0 {
            self.rows_written += batch.num_rows();
            self.writer.write(batch).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        Ok(())
    }

    pub fn finish(self) -> Result<PathBuf> {
        self.writer.close().map_err(|e| ShaleError::Cache(e.to_string()))?;
        if self.rows_written == 0 {
            let _ = fs::remove_file(&self.tmp);
            return Err(ShaleError::Cache("no rows written to parquet stream".into()));
        }
        fs::rename(&self.tmp, &self.dest)?;
        Ok(self.dest)
    }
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
        fs::create_dir_all(root.join("shards"))?;
        let db = Database::create(root.join("catalog.redb"))
            .map_err(|e| ShaleError::Cache(format!("open catalog: {e}")))?;
        let write_txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
        {
            let _ = write_txn.open_table(FILE_INDEX).map_err(|e| ShaleError::Cache(e.to_string()))?;
            let _ = write_txn.open_table(PLANS).map_err(|e| ShaleError::Cache(e.to_string()))?;
            let _ = write_txn.open_table(SINKS).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        write_txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(Self { root, db: Some(db) })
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
                && let Some(meta) = CachedFileMeta::decode(guard.value())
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
                if let Some(bytes) = meta.encode() {
                    table.insert(path.as_str(), bytes.as_slice()).map_err(|e| ShaleError::Cache(e.to_string()))?;
                }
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

    pub fn get_sink_state(&self, sink_key: &str) -> Result<Option<String>> {
        let Some(db) = &self.db else { return Ok(None) };
        let read_txn = db.begin_read().map_err(|e| ShaleError::Cache(e.to_string()))?;
        let table = read_txn.open_table(SINKS).map_err(|e| ShaleError::Cache(e.to_string()))?;
        let Some(guard) = table.get(sink_key).map_err(|e| ShaleError::Cache(e.to_string()))? else {
            return Ok(None);
        };
        Ok(Some(guard.value().to_string()))
    }

    pub fn put_sink_state(&self, sink_key: &str, sig: &str) -> Result<()> {
        let Some(db) = &self.db else { return Ok(()) };
        let write_txn = db.begin_write().map_err(|e| ShaleError::Cache(e.to_string()))?;
        {
            let mut table = write_txn.open_table(SINKS).map_err(|e| ShaleError::Cache(e.to_string()))?;
            table.insert(sink_key, sig).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        write_txn.commit().map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(())
    }

    pub fn get_shard_batches(&self, file_key: &str) -> Option<Vec<RecordBatch>> {
        let path = self.shard_path(file_key);
        let file = File::open(path).ok()?;
        let reader = IpcReader::try_new(file, None).ok()?;
        reader.collect::<std::result::Result<Vec<_>, _>>().ok()
    }

    pub fn put_shard_batches(&self, file_key: &str, batches: &[RecordBatch]) -> Result<()> {
        let Some(first) = batches.first() else { return Ok(()) };
        let path = self.shard_path(file_key);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = unique_tmp(&path);
        let file = File::create(&tmp)?;
        let mut writer = IpcWriter::try_new(file, &first.schema())
            .map_err(|e| ShaleError::Cache(e.to_string()))?;
        for b in batches {
            writer.write(b).map_err(|e| ShaleError::Cache(e.to_string()))?;
        }
        writer.finish().map_err(|e| ShaleError::Cache(e.to_string()))?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    fn shard_path(&self, file_key: &str) -> PathBuf {
        let bucket = &file_key[..file_key.len().min(2)];
        self.root.join("shards").join(bucket).join(format!("{file_key}.arrow"))
    }

    pub fn get_parquet(&self, key: &str) -> Option<PathBuf> {
        let path = self.root.join("parquet").join(format!("{key}.parquet"));
        path.exists().then_some(path)
    }

    pub fn put_parquet(&self, key: &str, batch: &RecordBatch) -> Result<PathBuf> {
        let mut stream = self.begin_parquet_stream(key, batch.schema())?;
        stream.write_batch(batch)?;
        stream.finish()
    }

    pub fn begin_parquet_stream(&self, key: &str, schema: SchemaRef) -> Result<StreamingParquetWriter> {
        let dest = self.root.join("parquet").join(format!("{key}.parquet"));
        let tmp = unique_tmp(&dest);
        let file = File::create(&tmp)?;
        let props = WriterProperties::builder()
            .set_compression(Compression::ZSTD(Default::default()))
            .build();
        let writer = ArrowWriter::try_new(file, schema, Some(props))
            .map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(StreamingParquetWriter { writer, tmp, dest, rows_written: 0 })
    }
}

fn hex_to_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let hi = (chunk[0] as char).to_digit(16)? as u8;
        let lo = (chunk[1] as char).to_digit(16)? as u8;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xf) as usize] as char);
    }
    out
}
