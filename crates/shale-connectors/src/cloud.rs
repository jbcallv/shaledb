use crate::discover::{discover_dir_entries, FileEntry};
use crate::s3::{download_s3_object, list_s3_objects, pct_encode, S3Auth};
use serde_json::{json, Value as JsonVal};
use shale_types::{Result, ShaleError};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct CloudAuth {
    pub gdrive_token: Option<String>,
    pub dropbox_token: Option<String>,
    pub gcs_token: Option<String>,
    pub s3_auth: Option<S3Auth>,
}

impl CloudAuth {
    pub fn from_env() -> Self {
        let gdrive_token = env_non_empty("SHALE_GDRIVE_TOKEN");
        let dropbox_token = env_non_empty("SHALE_DROPBOX_TOKEN");
        let gcs_token = env_non_empty("SHALE_GCS_TOKEN");
        let s3_auth = match (env_non_empty("AWS_ACCESS_KEY_ID"), env_non_empty("AWS_SECRET_ACCESS_KEY")) {
            (Some(access_key), Some(secret_key)) => Some(S3Auth {
                access_key,
                secret_key,
                session_token: env_non_empty("AWS_SESSION_TOKEN"),
                region: env_non_empty("AWS_REGION").unwrap_or_else(|| "us-east-1".into()),
            }),
            _ => None,
        };
        Self { gdrive_token, dropbox_token, gcs_token, s3_auth }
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
    let mut resp = ureq::get(url)
        .config()
        .http_status_as_error(false)
        .build()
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
        return download_gdrive_file(&meta, out_dir, token, base, true);
    }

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
                } else {
                    download_gdrive_file(&f, &dir, token, base, false)?;
                }
            }
            page_token = list.get("nextPageToken").and_then(JsonVal::as_str).map(str::to_string);
            if page_token.is_none() {
                break;
            }
        }
    }
    Ok(())
}

fn download_gdrive_file(meta: &JsonVal, out_dir: &Path, token: &str, api_base: &str, strict: bool) -> Result<()> {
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
        return Ok(());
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
        m if m.starts_with("application/vnd.google-apps.") => return Ok(()),
        _ => (
            format!("{api_base}/drive/v3/files/{id}?alt=media&supportsAllDrives=true"),
            ensure_ext_for_mime(name, mime),
        ),
    };

    let dest = out_dir.join(format!("{id}_{local_name}"));
    let md5 = meta.get("md5Checksum").and_then(JsonVal::as_str);
    if dest.exists() && is_etag_fresh(&dest, md5) {
        return Ok(());
    }

    let mut resp = ureq::get(&url)
        .config()
        .http_status_as_error(false)
        .build()
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| ShaleError::Connector(format!("gdrive download '{name}': {e}")))?;
    let status = resp.status().as_u16();
    if status >= 400 {
        let msg = gdrive_err_msg(&resp.body_mut().read_to_string().unwrap_or_default());
        if !strict && status == 403 {
            eprintln!("[gdrive] skipping '{name}' (http 403): {msg}");
            return Ok(());
        }
        return Err(ShaleError::Connector(format!("gdrive download '{name}': http {status}: {msg}")));
    }
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, md5)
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
    if tag == "file" {
        return download_dropbox_file(&meta, out_dir, token);
    }
    if tag != "folder" {
        return Ok(());
    }

    let mut page: JsonVal = ureq::post("https://api.dropboxapi.com/2/files/list_folder")
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(json!({ "path": dbx_path, "recursive": true }))
        .map_err(|e| ShaleError::Connector(format!("dropbox list: {e}")))?
        .body_mut()
        .read_json()
        .map_err(|e| ShaleError::Connector(e.to_string()))?;

    loop {
        for entry in page.get("entries").and_then(JsonVal::as_array).cloned().unwrap_or_default() {
            if entry.get(".tag").and_then(JsonVal::as_str) == Some("file") {
                download_dropbox_file(&entry, out_dir, token)?;
            }
        }
        let has_more = page.get("has_more").and_then(JsonVal::as_bool).unwrap_or(false);
        let Some(cursor) = page.get("cursor").and_then(JsonVal::as_str) else { break };
        if !has_more {
            break;
        }
        page = ureq::post("https://api.dropboxapi.com/2/files/list_folder/continue")
            .header("Authorization", &format!("Bearer {token}"))
            .send_json(json!({ "cursor": cursor }))
            .map_err(|e| ShaleError::Connector(format!("dropbox continue: {e}")))?
            .body_mut()
            .read_json()
            .map_err(|e| ShaleError::Connector(e.to_string()))?;
    }
    Ok(())
}

fn download_dropbox_file(meta: &JsonVal, out_dir: &Path, token: &str) -> Result<()> {
    let path_display = meta.get("path_lower").and_then(JsonVal::as_str).unwrap_or("");
    let name = meta.get("name").and_then(JsonVal::as_str).unwrap_or("file");
    let chash = meta.get("content_hash").and_then(JsonVal::as_str);
    let rel = path_display.trim_start_matches('/').rsplit_once('/').map_or_else(
        || PathBuf::from(sanitize_filename(name)),
        |(dir, _)| sanitize_rel_subpath(dir).join(sanitize_filename(name)),
    );
    let dest = out_dir.join(rel);
    if dest.exists() && is_etag_fresh(&dest, chash) {
        return Ok(());
    }

    let api_arg = json!({ "path": path_display }).to_string();
    let mut resp = ureq::post("https://content.dropboxapi.com/2/files/download")
        .header("Authorization", &format!("Bearer {token}"))
        .header("Dropbox-API-Arg", &api_arg)
        .send_empty()
        .map_err(|e| ShaleError::Connector(format!("dropbox download '{name}': {e}")))?;
    stream_to_file(&mut resp.body_mut().as_reader(), &dest, chash)
}

fn sync_gcs(rest: &str, out_dir: &Path, token: &str) -> Result<()> {
    let (bucket, prefix) = split_bucket_prefix(rest)?;
    let mut page_token: Option<String> = None;

    loop {
        let mut url = format!(
            "https://storage.googleapis.com/storage/v1/b/{}/o?prefix={}&maxResults=1000",
            pct_encode(bucket),
            pct_encode(prefix)
        );
        if let Some(pt) = &page_token {
            url.push_str(&format!("&pageToken={}", pct_encode(pt)));
        }
        let list: JsonVal = ureq::get(&url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| ShaleError::Connector(format!("gcs list '{bucket}': {e}")))?
            .body_mut()
            .read_json()
            .map_err(|e| ShaleError::Connector(e.to_string()))?;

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
            if dest.exists() && is_etag_fresh(&dest, tag) {
                continue;
            }
            let dl_url = format!(
                "https://storage.googleapis.com/storage/v1/b/{}/o/{}?alt=media",
                pct_encode(bucket),
                pct_encode(obj_name)
            );
            let mut resp = ureq::get(&dl_url)
                .header("Authorization", &format!("Bearer {token}"))
                .call()
                .map_err(|e| ShaleError::Connector(format!("gcs download '{obj_name}': {e}")))?;
            stream_to_file(&mut resp.body_mut().as_reader(), &dest, tag)?;
        }

        page_token = list.get("nextPageToken").and_then(JsonVal::as_str).map(str::to_string);
        if page_token.is_none() {
            break;
        }
    }
    Ok(())
}

fn sync_s3(rest: &str, out_dir: &Path, s3: &S3Auth) -> Result<()> {
    let (bucket, prefix) = split_bucket_prefix(rest)?;
    let objects = list_s3_objects(s3, bucket, prefix)?;
    for obj in objects {
        download_s3_object(s3, bucket, &obj.key, &obj.etag, out_dir)?;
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
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect()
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

fn short_hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex()[..16].to_string()
}
