use crate::discover::{discover_entries, FileEntry};
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct CloudAuth {
    pub gdrive_token: Option<String>,
    pub dropbox_token: Option<String>,
}

impl CloudAuth {
    pub fn from_env() -> Self {
        Self {
            gdrive_token: std::env::var("SHALE_GDRIVE_TOKEN").ok().filter(|s| !s.is_empty()),
            dropbox_token: std::env::var("SHALE_DROPBOX_TOKEN").ok().filter(|s| !s.is_empty()),
        }
    }
}

pub fn is_remote_uri(uri: &str) -> bool {
    uri.starts_with("gdrive://")
        || uri.starts_with("dropbox://")
        || uri.starts_with("http://")
        || uri.starts_with("https://")
}

pub fn resolve_remote_entries(uri: &str, staging_root: &Path, auth: &CloudAuth) -> Result<Vec<FileEntry>> {
    let dir = staging_root.join("remote").join(short_hash(uri));
    fs::create_dir_all(&dir)?;

    if let Some(target) = uri.strip_prefix("gdrive://") {
        let token = auth
            .gdrive_token
            .as_deref()
            .ok_or_else(|| ShaleError::Connector("set SHALE_GDRIVE_TOKEN (or pass gdrive_token) to query gdrive://".into()))?;
        sync_gdrive(target, &dir, token)?;
    } else if let Some(path) = uri.strip_prefix("dropbox://") {
        let token = auth
            .dropbox_token
            .as_deref()
            .ok_or_else(|| ShaleError::Connector("set SHALE_DROPBOX_TOKEN (or pass dropbox_token) to query dropbox://".into()))?;
        sync_dropbox(path, &dir, token)?;
    } else if uri.starts_with("http://") || uri.starts_with("https://") {
        sync_http(uri, &dir)?;
    } else {
        return Err(ShaleError::Connector(format!("unsupported remote scheme in '{uri}'")));
    }

    let glob_pat = format!("{}/*", dir.display());
    discover_entries(&glob_pat)
}

fn sync_gdrive(target: &str, out_dir: &Path, token: &str) -> Result<()> {
    let id = target.trim_start_matches("folder/").trim_matches('/');
    let meta_url = format!("https://www.googleapis.com/drive/v3/files/{id}?fields=id,name,mimeType,md5Checksum");
    let meta: JsonVal = ureq::get(&meta_url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| ShaleError::Connector(format!("gdrive metadata: {e}")))?
        .body_mut()
        .read_json()
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    let mime = meta.get("mimeType").and_then(JsonVal::as_str).unwrap_or("");
    if mime == "application/vnd.google-apps.folder" {
        let list_url = format!(
            "https://www.googleapis.com/drive/v3/files?q='{}'+in+parents+and+trashed=false&fields=files(id,name,mimeType,md5Checksum)",
            id
        );
        let list: JsonVal = ureq::get(&list_url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| ShaleError::Connector(format!("gdrive list: {e}")))?
            .body_mut()
            .read_json()
            .map_err(|e| ShaleError::Connector(e.to_string()))?;

        let files = list.get("files").and_then(JsonVal::as_array).cloned().unwrap_or_default();
        for f in files {
            download_gdrive_file(&f, out_dir, token)?;
        }
    } else {
        download_gdrive_file(&meta, out_dir, token)?;
    }
    Ok(())
}

fn download_gdrive_file(meta: &JsonVal, out_dir: &Path, token: &str) -> Result<()> {
    let id = meta.get("id").and_then(JsonVal::as_str).unwrap_or("");
    let name = meta.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let mime = meta.get("mimeType").and_then(JsonVal::as_str).unwrap_or("");

    let (url, local_name) = match mime {
        "application/vnd.google-apps.spreadsheet" => (
            format!("https://www.googleapis.com/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
            ensure_ext(name, "xlsx"),
        ),
        "application/vnd.google-apps.document" => (
            format!("https://www.googleapis.com/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
            ensure_ext(name, "docx"),
        ),
        "application/vnd.google-apps.presentation" => (
            format!("https://www.googleapis.com/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.presentationml.presentation"),
            ensure_ext(name, "pptx"),
        ),
        "application/vnd.google-apps.folder" => return Ok(()),
        _ => (
            format!("https://www.googleapis.com/drive/v3/files/{id}?alt=media"),
            sanitize_filename(name),
        ),
    };

    let dest = out_dir.join(format!("{id}_{local_name}"));
    let md5 = meta.get("md5Checksum").and_then(JsonVal::as_str);
    if dest.exists() && is_etag_fresh(&dest, md5) {
        return Ok(());
    }

    let mut resp = ureq::get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| ShaleError::Connector(format!("gdrive download '{name}': {e}")))?;
    let mut bytes = Vec::new();
    resp.body_mut().as_reader().read_to_end(&mut bytes)?;
    fs::write(&dest, bytes)?;
    if let Some(tag) = md5 {
        let _ = fs::write(etag_path(&dest), tag);
    }
    Ok(())
}

fn sync_dropbox(raw_path: &str, out_dir: &Path, token: &str) -> Result<()> {
    let dbx_path = if raw_path.starts_with('/') { raw_path.to_string() } else { format!("/{raw_path}") };
    let meta: JsonVal = ureq::post("https://api.dropboxapi.com/2/files/get_metadata")
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(json!({ "path": dbx_path }))
        .map_err(|e| ShaleError::Connector(format!("dropbox metadata: {e}")))?
        .body_mut()
        .read_json()
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    let tag = meta.get(".tag").and_then(JsonVal::as_str).unwrap_or("");
    if tag == "folder" {
        let list: JsonVal = ureq::post("https://api.dropboxapi.com/2/files/list_folder")
            .header("Authorization", &format!("Bearer {token}"))
            .send_json(json!({ "path": dbx_path }))
            .map_err(|e| ShaleError::Connector(format!("dropbox list: {e}")))?
            .body_mut()
            .read_json()
            .map_err(|e| ShaleError::Connector(e.to_string()))?;
        for entry in list.get("entries").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
            if entry.get(".tag").and_then(JsonVal::as_str) == Some("file") {
                download_dropbox_file(&entry, out_dir, token)?;
            }
        }
    } else if tag == "file" {
        download_dropbox_file(&meta, out_dir, token)?;
    }
    Ok(())
}

fn download_dropbox_file(meta: &JsonVal, out_dir: &Path, token: &str) -> Result<()> {
    let path_display = meta.get("path_lower").and_then(JsonVal::as_str).unwrap_or("");
    let name = meta.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let chash = meta.get("content_hash").and_then(JsonVal::as_str);
    let dest = out_dir.join(sanitize_filename(name));
    if dest.exists() && is_etag_fresh(&dest, chash) {
        return Ok(());
    }

    let api_arg = json!({ "path": path_display }).to_string();
    let mut resp = ureq::post("https://content.dropboxapi.com/2/files/download")
        .header("Authorization", &format!("Bearer {token}"))
        .header("Dropbox-API-Arg", &api_arg)
        .send_empty()
        .map_err(|e| ShaleError::Connector(format!("dropbox download '{name}': {e}")))?;
    let mut bytes = Vec::new();
    resp.body_mut().as_reader().read_to_end(&mut bytes)?;
    fs::write(&dest, bytes)?;
    if let Some(h) = chash {
        let _ = fs::write(etag_path(&dest), h);
    }
    Ok(())
}

fn sync_http(url: &str, out_dir: &Path) -> Result<()> {
    let mut resp = ureq::get(url)
        .call()
        .map_err(|e| ShaleError::Connector(format!("http fetch '{url}': {e}")))?;
    let ctype = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let file_name = url_filename(url, &ctype);
    let dest = out_dir.join(file_name);
    if dest.exists() && is_etag_fresh(&dest, etag.as_deref()) {
        return Ok(());
    }

    let mut bytes = Vec::new();
    resp.body_mut().as_reader().read_to_end(&mut bytes)?;
    fs::write(&dest, bytes)?;
    if let Some(tag) = etag {
        let _ = fs::write(etag_path(&dest), tag);
    }
    Ok(())
}

fn url_filename(url: &str, content_type: &str) -> String {
    let base = url.split('?').next().unwrap_or(url).rsplit('/').next().unwrap_or("remote");
    if base.contains('.') {
        return sanitize_filename(base);
    }
    let ext = if content_type.contains("spreadsheetml") {
        "xlsx"
    } else if content_type.contains("pdf") {
        "pdf"
    } else if content_type.contains("csv") {
        "csv"
    } else if content_type.contains("json") {
        "json"
    } else if content_type.contains("png") {
        "png"
    } else {
        "txt"
    };
    format!("{}.{ext}", sanitize_filename(base))
}

fn ensure_ext(name: &str, ext: &str) -> String {
    let clean = sanitize_filename(name);
    if clean.to_ascii_lowercase().ends_with(&format!(".{ext}")) {
        clean
    } else {
        format!("{clean}.{ext}")
    }
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect()
}

fn etag_path(dest: &Path) -> PathBuf {
    PathBuf::from(format!("{}.etag", dest.display()))
}

fn is_etag_fresh(dest: &Path, tag: Option<&str>) -> bool {
    let Some(expected) = tag else { return false };
    fs::read_to_string(etag_path(dest)).is_ok_and(|saved| saved.trim() == expected)
}

fn short_hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex()[..16].to_string()
}
