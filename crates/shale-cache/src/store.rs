use datafusion::arrow::record_batch::RecordBatch;
use datafusion::parquet::arrow::ArrowWriter;
use datafusion::parquet::file::properties::WriterProperties;
use shale_synthesizer::ExtractionPlan;
use shale_types::{Result, ShaleError};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub struct ShaleCache {
    root: PathBuf,
}

impl ShaleCache {
    pub fn new(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(root.join("plans"))?;
        fs::create_dir_all(root.join("parquet"))?;
        Ok(Self { root })
    }

    pub fn plan_key(template_id: &str, schema_sig: &str) -> String {
        let mut h = blake3::Hasher::new();
        h.update(template_id.as_bytes());
        h.update(schema_sig.as_bytes());
        h.finalize().to_hex()[..24].to_string()
    }

    pub fn data_key(content_hash: &str, sheet_name: &str, schema_sig: &str) -> String {
        let mut h = blake3::Hasher::new();
        h.update(content_hash.as_bytes());
        h.update(sheet_name.as_bytes());
        h.update(schema_sig.as_bytes());
        h.finalize().to_hex()[..24].to_string()
    }

    pub fn get_plan(&self, key: &str) -> Result<Option<ExtractionPlan>> {
        let path = self.root.join("plans").join(format!("{key}.json"));
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path)?;
        let plan = serde_json::from_str(&raw).map_err(|e| ShaleError::Cache(e.to_string()))?;
        Ok(Some(plan))
    }

    pub fn put_plan(&self, key: &str, plan: &ExtractionPlan) -> Result<()> {
        let path = self.root.join("plans").join(format!("{key}.json"));
        let tmp = self.root.join("plans").join(format!("{key}.json.tmp"));
        let json = serde_json::to_string_pretty(plan).map_err(|e| ShaleError::Cache(e.to_string()))?;
        fs::write(&tmp, json)?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn get_parquet(&self, key: &str) -> Option<PathBuf> {
        let path = self.root.join("parquet").join(format!("{key}.parquet"));
        path.exists().then_some(path)
    }

    pub fn put_parquet(&self, key: &str, batch: &RecordBatch) -> Result<PathBuf> {
        let path = self.root.join("parquet").join(format!("{key}.parquet"));
        let tmp = self.root.join("parquet").join(format!("{key}.parquet.tmp"));
        let file = File::create(&tmp)?;
        let props = WriterProperties::builder().build();
        let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(props))
            .map_err(|e| ShaleError::Cache(e.to_string()))?;
        writer.write(batch).map_err(|e| ShaleError::Cache(e.to_string()))?;
        writer.close().map_err(|e| ShaleError::Cache(e.to_string()))?;
        fs::rename(&tmp, &path)?;
        Ok(path)
    }
}
