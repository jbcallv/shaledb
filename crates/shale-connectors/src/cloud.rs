use crate::discover::{discover_dir_entries, FileEntry};
use crate::s3::{download_s3_object, list_s3_objects, pct_encode, S3Auth};
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

fn cloud_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .into()
    })
}

#[derive(Debug, Clone, Default)]
pub struct CloudAuth {
    pub gdrive_token: Option<String>,
    pub dropbox_token: Option<String>,
    pub gcs_token: Option<String>,
    pub onedrive_token: Option<String>,
    pub s3_auth: Option<S3Auth>,
}

impl CloudAuth {
    pub fn from_env() -> Self {
        let gdrive_token = env_non_empty("SHALE_GDRIVE_TOKEN");
        let dropbox_token = env_non_empty("SHALE_DROPBOX_TOKEN");
        let gcs_token = env_non_empty("SHALE_GCS_TOKEN");
        let onedrive_token = env_non_empty("SHALE_ONEDRIVE_TOKEN")
            .or_else(|| env_non_empty("SHALE_SHAREPOINT_TOKEN"));
        let s3_auth = match (env_non_empty("AWS_ACCESS_KEY_ID"), env_non_empty("AWS_SECRET_ACCESS_KEY")) {
            (Some(access_key), Some(secret_key)) => Some(S3Auth {
                access_key,
                secret_key,
                session_token: env_non_empty("AWS_SESSION_TOKEN"),
                region: env_non_empty("AWS_REGION").unwrap_or_else(|| "us-east-1".into()),
            }),
            _ => None,
        };
        Self { gdrive_token, dropbox_token, gcs_token, onedrive_token, s3_auth }
    }
}

fn env_non_empty(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|s| !s.is_empty())
}

pub fn is_remote_uri(uri: &str) -> bool {
    uri.starts_with("gdrive://")
        || uri.starts_with("dropbox://")
        || uri.starts_with("s3://")
        || uri.starts_with("gs://")
        || uri.starts_with("onedrive://")
        || uri.starts_with("sharepoint://")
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
    } else if let Some(rest) = uri.strip_prefix("gs://") {
        let token = auth
            .gcs_token
            .as_deref()
            .ok_or_else(|| ShaleError::Connector("set SHALE_GCS_TOKEN (or pass gcs_token) to query gs://".into()))?;
        sync_gcs(rest, &dir, token)?;
    } else if let Some(rest) = uri.strip_prefix("onedrive://") {
        let token = auth
            .onedrive_token
            .as_deref()
            .ok_or_else(|| ShaleError::Connector("set SHALE_ONEDRIVE_TOKEN (or pass onedrive_token) to query onedrive://".into()))?;
        sync_onedrive_at("onedrive", rest, &dir, token, "https://graph.microsoft.com/v1.0")?;
    } else if let Some(rest) = uri.strip_prefix("sharepoint://") {
        let token = auth
            .onedrive_token
            .as_deref()
            .ok_or_else(|| ShaleError::Connector("set SHALE_SHAREPOINT_TOKEN (or pass onedrive_token) to query sharepoint://".into()))?;
        sync_onedrive_at("sharepoint", rest, &dir, token, "https://graph.microsoft.com/v1.0")?;
    } else if let Some(rest) = uri.strip_prefix("s3://") {
        let s3 = auth
            .s3_auth
            .as_ref()
            .ok_or_else(|| ShaleError::Connector("set AWS credentials (or pass s3_auth) to query s3://".into()))?;
        sync_s3(rest, &dir, s3)?;
    } else if uri.starts_with("http://") || uri.starts_with("https://") {
        sync_http(uri, &dir)?;
    } else {
        return Err(ShaleError::Connector(format!("unsupported remote scheme in '{uri}'")));
    }

    discover_dir_entries(&dir)
}

fn gdrive_get_json(url: &str, token: &str, ctx: &str) -> Result<JsonVal> {
    let mut resp = cloud_agent()
        .get(url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| ShaleError::Connector(format!("{ctx}: {e}")))?;
    let status = resp.status().as_u16();
    let txt = resp.body_mut().read_to_string().unwrap_or_default();
    if status >= 400 {
        return Err(ShaleError::Connector(format!("{ctx}: http {status}: {}", gdrive_err_msg(&txt))));
    }
    serde_json::from_str(&txt).map_err(|e| ShaleError::Connector(format!("{ctx}: {e}")))
}

fn post_json_bearer(url: &str, token: &str, body: &JsonVal, ctx: &str) -> Result<JsonVal> {
    let mut resp = cloud_agent()
        .post(url)
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(body)
        .map_err(|e| ShaleError::Connector(format!("{ctx}: {e}")))?;
    let status = resp.status().as_u16();
    let txt = resp.body_mut().read_to_string().unwrap_or_default();
    if status >= 400 {
        return Err(ShaleError::Connector(format!("{ctx}: http {status}: {}", gdrive_err_msg(&txt))));
    }
    serde_json::from_str(&txt).map_err(|e| ShaleError::Connector(format!("{ctx}: {e}")))
}

fn gdrive_err_msg(body: &str) -> String {
    serde_json::from_str::<JsonVal>(body)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_else(|| body.chars().take(200).collect())
}

fn sync_gdrive(target: &str, out_dir: &Path, token: &str) -> Result<()> {
    sync_gdrive_at(target, out_dir, token, "https://www.googleapis.com")
}

pub fn sync_gdrive_at(target: &str, out_dir: &Path, token: &str, api_base: &str) -> Result<()> {
    let base = api_base.trim_end_matches('/');
    let root_id = target.trim_start_matches("folder/").trim_matches('/');
    let meta_url = format!(
        "{base}/drive/v3/files/{root_id}?fields=id,name,mimeType,md5Checksum,capabilities(canDownload)&supportsAllDrives=true"
    );
    let meta = gdrive_get_json(&meta_url, token, "gdrive metadata")?;

    let mime = meta.get("mimeType").and_then(JsonVal::as_str).unwrap_or("");
    if mime != "application/vnd.google-apps.folder" {
        let _ = download_gdrive_file(&meta, out_dir, token, base, true)?;
        return Ok(());
    }

    let mut seen = HashSet::new();
    let mut stack = vec![(root_id.to_string(), out_dir.to_path_buf(), 0usize)];
    while let Some((folder_id, dir, depth)) = stack.pop() {
        if depth > 8 {
            continue;
        }
        fs::create_dir_all(&dir)?;
        let mut page_token: Option<String> = None;
        loop {
            let mut list_url = format!(
                "{base}/drive/v3/files?q='{}'+in+parents+and+trashed=false&pageSize=200&supportsAllDrives=true&includeItemsFromAllDrives=true&fields=nextPageToken,files(id,name,mimeType,md5Checksum,capabilities(canDownload))",
                pct_encode(&folder_id)
            );
            if let Some(pt) = &page_token {
                list_url.push_str(&format!("&pageToken={}", pct_encode(pt)));
            }
            let list = gdrive_get_json(&list_url, token, "gdrive list")?;

            for f in list.get("files").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
                let fmime = f.get("mimeType").and_then(JsonVal::as_str).unwrap_or("");
                if fmime == "application/vnd.google-apps.folder" {
                    let sub_id = f.get("id").and_then(JsonVal::as_str).unwrap_or("");
                    let sub_name = sanitize_filename(f.get("name").and_then(JsonVal::as_str).unwrap_or("sub"));
                    if !sub_id.is_empty() {
                        stack.push((sub_id.to_string(), dir.join(sub_name), depth + 1));
                    }
                } else if let Some(dest) = download_gdrive_file(&f, &dir, token, base, false)? {
                    record_seen(&mut seen, &dest);
                }
            }
            page_token = list.get("nextPageToken").and_then(JsonVal::as_str).map(str::to_string);
            if page_token.is_none() {
                break;
            }
        }
    }
    prune_stale_files(out_dir, &seen);
    Ok(())
}

fn download_gdrive_file(
    meta: &JsonVal,
    out_dir: &Path,
    token: &str,
    api_base: &str,
    strict: bool,
) -> Result<Option<PathBuf>> {
    let id = meta.get("id").and_then(JsonVal::as_str).unwrap_or("");
    let name = meta.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let mime = meta.get("mimeType").and_then(JsonVal::as_str).unwrap_or("");
    let can_download = meta
        .get("capabilities")
        .and_then(|c| c.get("canDownload"))
        .and_then(JsonVal::as_bool)
        .unwrap_or(true);

    if !can_download {
        if strict {
            return Err(ShaleError::Connector(format!(
                "gdrive download '{name}': download disabled by file owner"
            )));
        }
        eprintln!("[gdrive] skipping '{name}': download disabled by owner");
        return Ok(None);
    }

    let (url, local_name) = match mime {
        "application/vnd.google-apps.spreadsheet" => (
            format!("{api_base}/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.spreadsheetml.sheet&supportsAllDrives=true"),
            ensure_ext(name, "xlsx"),
        ),
        "application/vnd.google-apps.document" => (
            format!("{api_base}/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.wordprocessingml.document&supportsAllDrives=true"),
            ensure_ext(name, "docx"),
        ),
        "application/vnd.google-apps.presentation" => (
            format!("{api_base}/drive/v3/files/{id}/export?mimeType=application/vnd.openxmlformats-officedocument.presentationml.presentation&supportsAllDrives=true"),
            ensure_ext(name, "pptx"),
        ),
        "application/vnd.google-apps.drawing" => (
            format!("{api_base}/drive/v3/files/{id}/export?mimeType=image/png&supportsAllDrives=true"),
            ensure_ext(name, "png"),
        ),
        m if m.starts_with("application/vnd.google-apps.") => return Ok(None),
        _ => (
            format!("{api_base}/drive/v3/files/{id}?alt=media&supportsAllDrives=true"),
            ensure_ext_for_mime(name, mime),
        ),
    };

    let dest = out_dir.join(format!("{id}_{local_name}"));
    let md5 = meta.get("md5Checksum").and_then(JsonVal::as_str);
    if dest.exists() && is_etag_fresh(&dest, md5) {
        return Ok(Some(dest));
    }

    let mut resp = cloud_agent()
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| ShaleError::Connector(format!("gdrive download '{name}': {e}")))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        let msg = gdrive_err_msg(&resp.body_mut().read_to_string().unwrap_or_default());
        if !strict && status == 403 {
            eprintln!("[gdrive] skipping '{name}' (http 403): {msg}");
            return Ok(None);
        }
        return Err(ShaleError::Connector(format!("gdrive download '{name}': http {status}: {msg}")));
    }
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, md5)?;
    Ok(Some(dest))
}

fn sync_dropbox(raw_path: &str, out_dir: &Path, token: &str) -> Result<()> {
    let dbx_path = if raw_path.starts_with('/') { raw_path.to_string() } else { format!("/{raw_path}") };
    let meta = post_json_bearer(
        "https://api.dropboxapi.com/2/files/get_metadata",
        token,
        &json!({ "path": dbx_path }),
        "dropbox metadata",
    )?;

    let tag = meta.get(".tag").and_then(JsonVal::as_str).unwrap_or("");
    if tag == "file" {
        let _ = download_dropbox_file(&meta, out_dir, token)?;
        return Ok(());
    }
    if tag != "folder" {
        return Ok(());
    }

    let mut page = post_json_bearer(
        "https://api.dropboxapi.com/2/files/list_folder",
        token,
        &json!({ "path": dbx_path, "recursive": true }),
        "dropbox list",
    )?;

    let mut seen = HashSet::new();
    loop {
        for entry in page.get("entries").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
            if entry.get(".tag").and_then(JsonVal::as_str) == Some("file") {
                let dest = download_dropbox_file(&entry, out_dir, token)?;
                record_seen(&mut seen, &dest);
            }
        }
        let has_more = page.get("has_more").and_then(JsonVal::as_bool).unwrap_or(false);
        let Some(cursor) = page.get("cursor").and_then(JsonVal::as_str) else { break };
        if !has_more {
            break;
        }
        page = post_json_bearer(
            "https://api.dropboxapi.com/2/files/list_folder/continue",
            token,
            &json!({ "cursor": cursor }),
            "dropbox continue",
        )?;
    }
    prune_stale_files(out_dir, &seen);
    Ok(())
}

fn download_dropbox_file(meta: &JsonVal, out_dir: &Path, token: &str) -> Result<PathBuf> {
    let path_display = meta.get("path_lower").and_then(JsonVal::as_str).unwrap_or("");
    let name = meta.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let chash = meta.get("content_hash").and_then(JsonVal::as_str);
    let rel = path_display.trim_start_matches('/').rsplit_once('/').map_or_else(
        || PathBuf::from(sanitize_filename(name)),
        |(dir, _)| sanitize_rel_subpath(dir).join(sanitize_filename(name)),
    );
    let dest = out_dir.join(rel);
    if dest.exists() && is_etag_fresh(&dest, chash) {
        return Ok(dest);
    }

    let api_arg = json!({ "path": path_display }).to_string();
    let mut resp = cloud_agent()
        .post("https://content.dropboxapi.com/2/files/download")
        .header("Authorization", &format!("Bearer {token}"))
        .header("Dropbox-API-Arg", &api_arg)
        .send_empty()
        .map_err(|e| ShaleError::Connector(format!("dropbox download '{name}': {e}")))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        let msg = gdrive_err_msg(&resp.body_mut().read_to_string().unwrap_or_default());
        return Err(ShaleError::Connector(format!("dropbox download '{name}': http {status}: {msg}")));
    }
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, chash)?;
    Ok(dest)
}

fn sync_gcs(rest: &str, out_dir: &Path, token: &str) -> Result<()> {
    let (bucket, prefix) = split_bucket_prefix(rest)?;
    let mut page_token: Option<String> = None;
    let mut seen = HashSet::new();

    loop {
        let mut url = format!(
            "https://storage.googleapis.com/storage/v1/b/{}/o?prefix={}&maxResults=1000",
            pct_encode(bucket),
            pct_encode(prefix)
        );
        if let Some(pt) = &page_token {
            url.push_str(&format!("&pageToken={}", pct_encode(pt)));
        }
        let list = gdrive_get_json(&url, token, &format!("gcs list '{bucket}'"))?;

        for item in list.get("items").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
            let obj_name = item.get("name").and_then(JsonVal::as_str).unwrap_or("");
            if obj_name.is_empty() || obj_name.ends_with('/') {
                continue;
            }
            let tag = item
                .get("md5Hash")
                .or_else(|| item.get("etag"))
                .and_then(JsonVal::as_str);
            let dest = out_dir.join(sanitize_rel_subpath(obj_name));
            record_seen(&mut seen, &dest);
            if dest.exists() && is_etag_fresh(&dest, tag) {
                continue;
            }
            let dl_url = format!(
                "https://storage.googleapis.com/storage/v1/b/{}/o/{}?alt=media",
                pct_encode(bucket),
                pct_encode(obj_name)
            );
            let mut resp = cloud_agent()
                .get(&dl_url)
                .header("Authorization", &format!("Bearer {token}"))
                .call()
                .map_err(|e| ShaleError::Connector(format!("gcs download '{obj_name}': {e}")))?;
            let status = resp.status().as_u16();
            if status >= 400 {
                let msg = gdrive_err_msg(&resp.body_mut().read_to_string().unwrap_or_default());
                return Err(ShaleError::Connector(format!("gcs download '{obj_name}': http {status}: {msg}")));
            }
            stream_to_file(&mut resp.body_mut().as_reader(), &dest, tag)?;
        }

        page_token = list.get("nextPageToken").and_then(JsonVal::as_str).map(str::to_string);
        if page_token.is_none() {
            break;
        }
    }
    prune_stale_files(out_dir, &seen);
    Ok(())
}

fn sync_s3(rest: &str, out_dir: &Path, s3: &S3Auth) -> Result<()> {
    let (bucket, prefix) = split_bucket_prefix(rest)?;
    let objects = list_s3_objects(s3, bucket, prefix)?;
    let mut seen = HashSet::new();
    for obj in objects {
        let dest = download_s3_object(s3, bucket, &obj.key, &obj.etag, out_dir)?;
        record_seen(&mut seen, &dest);
    }
    prune_stale_files(out_dir, &seen);
    Ok(())
}

fn sync_http(url: &str, out_dir: &Path) -> Result<()> {
    let mut resp = cloud_agent()
        .get(url)
        .call()
        .map_err(|e| ShaleError::Connector(format!("http fetch '{url}': {e}")))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        return Err(ShaleError::Connector(format!("http fetch '{url}': http {status}")));
    }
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
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, etag.as_deref())
}

fn stream_to_file(reader: &mut impl io::Read, dest: &Path, tag: Option<&str>) -> Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", dest.display()));
    {
        let mut f = File::create(&tmp)?;
        io::copy(reader, &mut f)?;
    }
    fs::rename(tmp, dest)?;
    if let Some(t) = tag {
        let _ = fs::write(etag_path(dest), t);
    }
    Ok(())
}

fn split_bucket_prefix(rest: &str) -> Result<(&str, &str)> {
    let trimmed = rest.trim_start_matches('/');
    let (bucket, prefix) = match trimmed.split_once('/') {
        Some((b, p)) => (b, p),
        None => (trimmed, ""),
    };
    if bucket.is_empty() {
        return Err(ShaleError::Connector("missing bucket name in URI".into()));
    }
    Ok((bucket, prefix))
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

fn ensure_ext_for_mime(name: &str, mime: &str) -> String {
    let clean = sanitize_filename(name);
    let has_known_ext = Path::new(&clean)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "xlsx"
                    | "xls"
                    | "ods"
                    | "csv"
                    | "tsv"
                    | "json"
                    | "jsonl"
                    | "pdf"
                    | "docx"
                    | "pptx"
                    | "txt"
                    | "md"
                    | "log"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
                    | "tiff"
                    | "bmp"
            )
        });
    if has_known_ext {
        return clean;
    }
    let base_mime = mime.split(';').next().unwrap_or(mime).trim().to_ascii_lowercase();
    let ext = match base_mime.as_str() {
        "application/pdf" => Some("pdf"),
        "text/csv" | "application/csv" => Some("csv"),
        "text/tab-separated-values" => Some("tsv"),
        "application/json" => Some("json"),
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Some("xlsx"),
        "application/vnd.ms-excel" => Some("xls"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Some("docx"),
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => Some("pptx"),
        "text/plain" => Some("txt"),
        "text/markdown" => Some("md"),
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        _ => None,
    };
    ext.map_or(clean, |e| ensure_ext(name, e))
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        "_".to_string()
    } else {
        clean
    }
}

fn sanitize_rel_subpath(rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for seg in rel.split('/').filter(|s| !s.is_empty() && *s != "." && *s != "..") {
        out.push(sanitize_filename(seg));
    }
    out
}

fn etag_path(dest: &Path) -> PathBuf {
    PathBuf::from(format!("{}.etag", dest.display()))
}

fn is_etag_fresh(dest: &Path, tag: Option<&str>) -> bool {
    let Some(expected) = tag else { return false };
    fs::read_to_string(etag_path(dest)).is_ok_and(|saved| saved.trim() == expected)
}

fn record_seen(seen: &mut HashSet<PathBuf>, dest: &Path) {
    seen.insert(dest.to_path_buf());
    seen.insert(etag_path(dest));
}

fn prune_stale_files(root: &Path, seen: &HashSet<PathBuf>) {
    let mut dirs = vec![root.to_path_buf()];
    let mut subdirs = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path.clone());
                subdirs.push(path);
            } else if !seen.contains(&path) {
                let _ = fs::remove_file(path);
            }
        }
    }
    for sub in subdirs.into_iter().rev() {
        let _ = fs::remove_dir(sub);
    }
}

fn short_hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex()[..16].to_string()
}

pub fn sync_onedrive_at(scheme: &str, target: &str, out_dir: &Path, token: &str, api_base: &str) -> Result<()> {
    let base = api_base.trim_end_matches('/');
    let (meta_url, items_base) = graph_drive_endpoints(base, scheme, target)?;
    let meta = gdrive_get_json(&meta_url, token, &format!("{scheme} metadata"))?;

    if meta.get("file").is_some() {
        let _ = download_graph_item(&meta, out_dir, token, &items_base)?;
        return Ok(());
    }
    if meta.get("folder").is_none() {
        return Ok(());
    }

    let root_id = meta.get("id").and_then(JsonVal::as_str).unwrap_or("root").to_string();
    let mut seen = HashSet::new();
    let mut stack = vec![(root_id, out_dir.to_path_buf(), 0usize)];
    while let Some((item_id, dir, depth)) = stack.pop() {
        if depth > 8 {
            continue;
        }
        fs::create_dir_all(&dir)?;
        let mut next_url = Some(format!("{items_base}/{}/children?$top=200", pct_encode(&item_id)));
        while let Some(url) = next_url {
            let page = gdrive_get_json(&url, token, &format!("{scheme} list"))?;
            for item in page.get("value").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
                if item.get("folder").is_some() {
                    let sub_id = item.get("id").and_then(JsonVal::as_str).unwrap_or("");
                    let sub_name = sanitize_filename(item.get("name").and_then(JsonVal::as_str).unwrap_or("sub"));
                    if !sub_id.is_empty() {
                        stack.push((sub_id.to_string(), dir.join(sub_name), depth + 1));
                    }
                } else if item.get("file").is_some()
                    && let Some(dest) = download_graph_item(&item, &dir, token, &items_base)?
                {
                    record_seen(&mut seen, &dest);
                }
            }
            next_url = page.get("@odata.nextLink").and_then(JsonVal::as_str).map(str::to_string);
        }
    }
    prune_stale_files(out_dir, &seen);
    Ok(())
}

fn graph_drive_endpoints(base: &str, scheme: &str, target: &str) -> Result<(String, String)> {
    let clean = target.trim_matches('/');
    if clean.split('/').any(|seg| seg == "..") {
        return Err(ShaleError::Connector(format!("path traversal '..' is not allowed in {scheme}:// URI")));
    }

    let (drive_prefix, subpath) = if let Some(rest) = clean.strip_prefix("drives/") {
        let (drive_id, sub) = rest.split_once('/').unwrap_or((rest, ""));
        if drive_id.is_empty() {
            return Err(ShaleError::Connector(format!("missing drive id in {scheme}://drives/...")));
        }
        (format!("{base}/drives/{}", pct_encode(drive_id)), sub)
    } else if scheme == "sharepoint" {
        if let Some(rest) = clean.strip_prefix("sites/") {
            let (site_id, sub) = rest.split_once('/').unwrap_or((rest, ""));
            if site_id.is_empty() {
                return Err(ShaleError::Connector("missing site id in sharepoint://sites/...".into()));
            }
            (format!("{base}/sites/{}/drive", pct_encode(site_id)), sub)
        } else {
            let (drive_id, sub) = clean.split_once('/').unwrap_or((clean, ""));
            if drive_id.is_empty() {
                return Err(ShaleError::Connector("sharepoint:// requires <drive_id>/<path> or sites/<site_id>/<path>".into()));
            }
            (format!("{base}/drives/{}", pct_encode(drive_id)), sub)
        }
    } else {
        (format!("{base}/me/drive"), clean)
    };

    let meta_url = if subpath.is_empty() {
        format!("{drive_prefix}/root")
    } else {
        let enc_path = subpath.split('/').filter(|s| !s.is_empty()).map(pct_encode).collect::<Vec<_>>().join("/");
        format!("{drive_prefix}/root:/{enc_path}")
    };
    Ok((meta_url, format!("{drive_prefix}/items")))
}

fn download_graph_item(item: &JsonVal, out_dir: &Path, token: &str, items_base: &str) -> Result<Option<PathBuf>> {
    let Some(id) = item.get("id").and_then(JsonVal::as_str).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let raw_name = item.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let mime = item
        .get("file")
        .and_then(|f| f.get("mimeType"))
        .and_then(JsonVal::as_str)
        .unwrap_or("");
    let local_name = ensure_ext_for_mime(raw_name, mime);
    let dest = out_dir.join(format!("{}_{local_name}", sanitize_filename(id)));
    let tag = item
        .get("eTag")
        .or_else(|| item.get("cTag"))
        .and_then(JsonVal::as_str);

    if dest.exists() && is_etag_fresh(&dest, tag) {
        return Ok(Some(dest));
    }

    let pre_auth = item.get("@microsoft.graph.downloadUrl").and_then(JsonVal::as_str);
    let req = if let Some(dl) = pre_auth {
        cloud_agent().get(dl)
    } else {
        cloud_agent()
            .get(&format!("{items_base}/{}/content", pct_encode(id)))
            .header("Authorization", &format!("Bearer {token}"))
    };
    let mut resp = req
        .call()
        .map_err(|e| ShaleError::Connector(format!("graph download '{raw_name}': {e}")))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        let msg = gdrive_err_msg(&resp.body_mut().read_to_string().unwrap_or_default());
        return Err(ShaleError::Connector(format!("graph download '{raw_name}': http {status}: {msg}")));
    }
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, tag)?;
    Ok(Some(dest))
}
