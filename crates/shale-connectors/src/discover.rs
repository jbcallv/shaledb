use serde::{Deserialize, Serialize};
use shale_types::{Result, ShaleError};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceFormat {
    Xlsx,
    Csv,
    Json,
    Pdf,
    Docx,
    Pptx,
    Text,
    Image,
    Postgres,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub format: SourceFormat,
    pub size_bytes: u64,
    pub mtime_nanos: u128,
    pub ctime_nanos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: PathBuf,
    pub format: SourceFormat,
    pub content_hash: String,
}

pub fn discover_dir_entries(dir: &Path) -> Result<Vec<FileEntry>> {
    let mut files = Vec::new();
    if dir.is_dir() {
        walk_dir_entries(dir, &mut files)?;
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn discover_entries(pattern: &str) -> Result<Vec<FileEntry>> {
    if pattern.starts_with("postgres://") || pattern.starts_with("postgresql://") {
        return Ok(vec![FileEntry {
            path: PathBuf::from(pattern),
            format: SourceFormat::Postgres,
            size_bytes: 0,
            mtime_nanos: 0,
            ctime_nanos: 0,
        }]);
    }

    let mut files = Vec::new();
    let root = Path::new(pattern);
    if root.is_dir() {
        walk_dir_entries(root, &mut files)?;
    } else {
        let entries = glob::glob(pattern).map_err(|e| ShaleError::Connector(e.to_string()))?;
        for entry in entries {
            let path = entry.map_err(|e| ShaleError::Connector(e.to_string()))?;
            if path.is_file() {
                push_if_supported(path, &mut files)?;
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if files.is_empty() {
        return Err(ShaleError::Connector(format!("no supported sources matched '{pattern}'")));
    }
    Ok(files)
}

fn walk_dir_entries(root: &Path, files: &mut Vec<FileEntry>) -> Result<()> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == ".shale_cache" || name == ".git" {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                push_if_supported(path, files)?;
            }
        }
    }
    Ok(())
}

fn push_if_supported(path: PathBuf, files: &mut Vec<FileEntry>) -> Result<()> {
    if let Some(format) = detect_format(&path) {
        let meta = fs::metadata(&path)?;
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let ctime_nanos = file_ctime_nanos(&meta);
        files.push(FileEntry {
            path,
            format,
            size_bytes: meta.len(),
            mtime_nanos,
            ctime_nanos,
        });
    }
    Ok(())
}

#[cfg(unix)]
fn file_ctime_nanos(meta: &fs::Metadata) -> i64 {
    use std::os::unix::fs::MetadataExt;
    meta.ctime()
        .saturating_mul(1_000_000_000)
        .saturating_add(meta.ctime_nsec())
}

#[cfg(not(unix))]
fn file_ctime_nanos(_meta: &fs::Metadata) -> i64 {
    0
}

pub fn discover_sources(pattern: &str) -> Result<Vec<SourceFile>> {
    discover_entries(pattern)?
        .into_iter()
        .map(|e| {
            let content_hash = if e.format == SourceFormat::Postgres {
                blake3::hash(e.path.to_string_lossy().as_bytes()).to_hex().to_string()
            } else {
                hash_file(&e.path)?
            };
            Ok(SourceFile { path: e.path, format: e.format, content_hash })
        })
        .collect()
}

pub fn hash_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(&mut file)?;
    Ok(hasher.finalize().to_hex().to_string())
}

fn detect_format(path: &Path) -> Option<SourceFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "xlsx" | "xls" | "ods" => Some(SourceFormat::Xlsx),
        "csv" | "tsv" => Some(SourceFormat::Csv),
        "json" | "jsonl" => Some(SourceFormat::Json),
        "pdf" => Some(SourceFormat::Pdf),
        "docx" => Some(SourceFormat::Docx),
        "pptx" => Some(SourceFormat::Pptx),
        "txt" | "md" | "log" => Some(SourceFormat::Text),
        "png" | "jpg" | "jpeg" | "webp" | "tiff" | "bmp" => Some(SourceFormat::Image),
        _ => None,
    }
}
