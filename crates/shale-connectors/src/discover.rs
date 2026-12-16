use serde::{Deserialize, Serialize};
use shale_types::{Result, ShaleError};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceFormat {
    Xlsx,
    Csv,
    Json,
    Pdf,
    Docx,
    Text,
    Image,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: PathBuf,
    pub format: SourceFormat,
    pub content_hash: String,
}

pub fn discover_sources(pattern: &str) -> Result<Vec<SourceFile>> {
    let entries = glob::glob(pattern).map_err(|e| ShaleError::Connector(e.to_string()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| ShaleError::Connector(e.to_string()))?;
        if !path.is_file() {
            continue;
        }
        if let Some(format) = detect_format(&path) {
            let bytes = fs::read(&path)?;
            let content_hash = blake3::hash(&bytes).to_hex().to_string();
            files.push(SourceFile { path, format, content_hash });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if files.is_empty() {
        return Err(ShaleError::Connector(format!("no supported sources matched '{pattern}'")));
    }
    Ok(files)
}

fn detect_format(path: &Path) -> Option<SourceFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "xlsx" | "xls" | "ods" => Some(SourceFormat::Xlsx),
        "csv" | "tsv" => Some(SourceFormat::Csv),
        "json" | "jsonl" => Some(SourceFormat::Json),
        "pdf" => Some(SourceFormat::Pdf),
        "docx" => Some(SourceFormat::Docx),
        "txt" | "md" | "log" => Some(SourceFormat::Text),
        "png" | "jpg" | "jpeg" | "webp" | "tiff" => Some(SourceFormat::Image),
        _ => None,
    }
}
