use crate::commands::parse_cli_schema;
use crate::format::render_batches;
use crate::OutputFormat;
use serde::Deserialize;
use serde_json::{json, Value};
use shale_connectors::{
    discover_dir_entries, discover_entries, hash_file, is_remote_uri, read_sheets,
    resolve_remote_entries, template_signature, CloudAuth, S3Auth, SourceFile, SourceFormat,
};
use shale_engine::ShaleEngine;
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ExecutionMode, Result, ShaleError};
use shale_verifier::verify_and_extract;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration as StdDuration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const MAX_ENGINE_HEADER_BYTES: usize = 32 * 1024;
const MAX_ENGINE_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct QueryPayload {
    query: String,
    workspace: Option<String>,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
    gcs_token: Option<String>,
    onedrive_token: Option<String>,
    s3_auth: Option<S3Auth>,
}

#[derive(Deserialize)]
struct InspectPayload {
    pattern: String,
    workspace: Option<String>,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
    gcs_token: Option<String>,
    onedrive_token: Option<String>,
    s3_auth: Option<S3Auth>,
}

#[derive(Deserialize)]
struct VerifyPayload {
    pattern: String,
    schema: String,
    workspace: Option<String>,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
    gcs_token: Option<String>,
    onedrive_token: Option<String>,
    s3_auth: Option<S3Auth>,
}

struct EnginePool {
    base_cache_dir: PathBuf,
    cloud_only: bool,
    local_only: bool,
    engine_token: Option<String>,
    engines: RwLock<HashMap<String, Arc<ShaleEngine>>>,
}

impl EnginePool {
    fn new(base_cache_dir: &Path, cloud_only: bool, local_only: bool) -> Self {
        let engine_token = std::env::var("SHALE_ENGINE_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Self {
            base_cache_dir: base_cache_dir.to_path_buf(),
            cloud_only,
            local_only,
            engine_token,
            engines: RwLock::new(HashMap::new()),
        }
    }

    fn get(&self, workspace: Option<&str>) -> Result<Arc<ShaleEngine>> {
        let key = match workspace.map(str::trim).filter(|s| !s.is_empty()) {
            Some(ws) => {
                if ws.len() > 64 || !ws.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
                    return Err(ShaleError::Engine("invalid workspace id".into()));
                }
                ws.to_string()
            }
            None => "_default".into(),
        };

        if let Some(eng) = self.engines.read().unwrap().get(&key) {
            return Ok(Arc::clone(eng));
        }

        let mut map = self.engines.write().unwrap();
        if let Some(eng) = map.get(&key) {
            return Ok(Arc::clone(eng));
        }
        let dir = if key == "_default" {
            self.base_cache_dir.clone()
        } else {
            self.base_cache_dir.join("workspaces").join(&key)
        };
        let eng = Arc::new(ShaleEngine::new(dir)?.with_cloud_only(self.cloud_only));
        map.insert(key, Arc::clone(&eng));
        Ok(eng)
    }
}

pub async fn serve_http(cache_dir: &Path, addr: &str, cloud_only: bool) -> Result<()> {
    let listener = TcpListener::bind(addr).await?;
    eprintln!("[shale] HTTP engine listening on http://{addr} (cloud_only={cloud_only})");
    serve_listener(cache_dir, listener, cloud_only).await
}

pub async fn serve_listener(cache_dir: &Path, listener: TcpListener, cloud_only: bool) -> Result<()> {
    let local_only = listener.local_addr().is_ok_and(|a| a.ip().is_loopback());
    let pool = Arc::new(EnginePool::new(cache_dir, cloud_only, local_only));
    let _ = pool.get(None)?;

    let sem = Arc::new(tokio::sync::Semaphore::new(256));
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let Ok(permit) = sem.clone().try_acquire_owned() else {
                    drop(stream);
                    continue;
                };
                let p = Arc::clone(&pool);
                tokio::spawn(async move {
                    let _permit = permit;
                    let _ = handle_conn(stream, p).await;
                });
            }
            Err(e) => {
                eprintln!("[shale] accept error: {e}");
                tokio::time::sleep(StdDuration::from_millis(50)).await;
            }
        }
    }
}

async fn handle_conn(mut stream: TcpStream, pool: Arc<EnginePool>) -> Result<()> {
    let Ok(res) = tokio::time::timeout(StdDuration::from_secs(15), read_http_request(&mut stream)).await else {
        return Ok(());
    };
    let (head, body) = res?;
    if head.is_empty() {
        return Ok(());
    }
    if pool.local_only && !engine_host_is_local(&head) {
        return write_json(&mut stream, 403, &json!({"error": "Invalid Host header"}).to_string()).await;
    }
    if head.starts_with("GET /health") {
        return write_json(
            &mut stream,
            200,
            &json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")}).to_string(),
        )
        .await;
    }
    if let Some(expected) = pool.engine_token.as_deref()
        && !engine_bearer_matches(&head, expected)
    {
        return write_json(&mut stream, 401, &json!({"error": "Unauthorized"}).to_string()).await;
    }
    if head.starts_with("GET /connectors") {
        let env_auth = CloudAuth::from_env();
        let ocr = std::env::var("SHALE_OCR").unwrap_or_else(|_| "auto".into());
        let resp = json!({
            "local": !pool.cloud_only,
            "postgres": true,
            "http": true,
            "gdrive": env_auth.gdrive_token.is_some(),
            "dropbox": env_auth.dropbox_token.is_some(),
            "gcs": env_auth.gcs_token.is_some(),
            "onedrive": env_auth.onedrive_token.is_some(),
            "sharepoint": env_auth.onedrive_token.is_some(),
            "s3": env_auth.s3_auth.is_some(),
            "ocr": ocr
        });
        return write_json(&mut stream, 200, &resp.to_string()).await;
    }
    if head.starts_with("POST /inspect") {
        let Ok(p) = serde_json::from_str::<InspectPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern}"}).to_string()).await;
        };
        let engine = match pool.get(p.workspace.as_deref()) {
            Ok(e) => e,
            Err(e) => return write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token, p.gcs_token, p.onedrive_token, p.s3_auth);
        let pat = p.pattern;
        let res = tokio::task::spawn_blocking(move || inspect_json(&engine, &pat, &auth, pool.cloud_only))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        return match res {
            Ok(v) => write_json(&mut stream, 200, &v.to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /schemas") {
        let Ok(p) = serde_json::from_str::<InspectPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern}"}).to_string()).await;
        };
        let engine = match pool.get(p.workspace.as_deref()) {
            Ok(e) => e,
            Err(e) => return write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
        if pool.cloud_only && !is_remote_uri(&p.pattern) {
            return write_json(&mut stream, 400, &json!({"error": "local paths disabled in hosted mode"}).to_string()).await;
        }
        let auth = merge_auth(p.gdrive_token, p.dropbox_token, p.gcs_token, p.onedrive_token, p.s3_auth);
        let pat = p.pattern;
        let res = tokio::task::spawn_blocking(move || -> Result<Vec<_>> {
            let mut clusters = engine.discover_schemas(&pat, &auth)?;
            for c in &mut clusters {
                c.sample_file = display_inspect_path(&pat, engine.cache_root(), Path::new(&c.sample_file));
            }
            Ok(clusters)
        })
        .await
        .map_err(|e| ShaleError::Engine(e.to_string()))?;
        return match res {
            Ok(clusters) => write_json(&mut stream, 200, &json!({"clusters": clusters}).to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /verify") {
        let Ok(p) = serde_json::from_str::<VerifyPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern, schema}"}).to_string()).await;
        };
        let engine = match pool.get(p.workspace.as_deref()) {
            Ok(e) => e,
            Err(e) => return write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token, p.gcs_token, p.onedrive_token, p.s3_auth);
        let (pat, sch) = (p.pattern, p.schema);
        let res = tokio::task::spawn_blocking(move || verify_json(&engine, &pat, &sch, &auth, pool.cloud_only))
            .await
            .map_err(|e| ShaleError::Engine(e.to_string()))?;
        return match res {
            Ok(v) => write_json(&mut stream, 200, &v.to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /query") {
        let Ok(p) = serde_json::from_str::<QueryPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {query}"}).to_string()).await;
        };
        let engine = match pool.get(p.workspace.as_deref()) {
            Ok(e) => e,
            Err(e) => return write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token, p.gcs_token, p.onedrive_token, p.s3_auth);
        return match engine.execute_with_auth(&p.query, &auth).await {
            Ok(res) => {
                let cols: Vec<Value> = res
                    .batches
                    .first()
                    .map(|b| {
                        b.schema()
                            .fields()
                            .iter()
                            .map(|f| json!({"name": f.name(), "type": format!("{:?}", f.data_type())}))
                            .collect()
                    })
                    .unwrap_or_default();
                let rows_json = render_batches(&res.batches, OutputFormat::Json)?;
                let rows_val: Value = serde_json::from_str(&rows_json).unwrap_or_else(|_| json!([]));
                let sets_val: Vec<Value> = if res.result_sets.len() > 1 {
                    res.result_sets
                        .iter()
                        .map(|rs| {
                            let s_cols: Vec<Value> = rs
                                .batches
                                .first()
                                .map(|b| {
                                    b.schema()
                                        .fields()
                                        .iter()
                                        .map(|f| json!({"name": f.name(), "type": format!("{:?}", f.data_type())}))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let s_rows_raw = render_batches(&rs.batches, OutputFormat::Json).unwrap_or_else(|_| "[]".into());
                            let s_rows: Value = serde_json::from_str(&s_rows_raw).unwrap_or_else(|_| json!([]));
                            json!({ "name": rs.name, "columns": s_cols, "rows": s_rows })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let resp = json!({
                    "columns": cols,
                    "rows": rows_val,
                    "result_sets": sets_val,
                    "verifications": res.verifications,
                    "quarantined": res.quarantined,
                    "stats": {
                        "files_scanned": res.stats.files_scanned,
                        "sheets_processed": res.stats.sheets_processed,
                        "cache_hits": res.stats.cache_hits,
                        "template_hits": res.stats.template_hits,
                        "plans_synthesized": res.stats.plans_synthesized,
                        "rows_written": res.stats.rows_written,
                        "sink_skipped": res.stats.sink_skipped,
                        "quarantined_count": res.stats.quarantined_count,
                        "elapsed_ms": res.stats.elapsed_ms
                    }
                });
                write_json(&mut stream, 200, &resp.to_string()).await
            }
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }

    write_json(&mut stream, 404, &json!({"error": "unknown route"}).to_string()).await
}

fn discover_local_or_remote(pattern: &str, cache_root: &Path, auth: &CloudAuth) -> Result<Vec<shale_connectors::FileEntry>> {
    if is_remote_uri(pattern) {
        resolve_remote_entries(pattern, cache_root, auth)
    } else if Path::new(pattern).is_dir() {
        discover_dir_entries(Path::new(pattern))
    } else {
        discover_entries(pattern)
    }
}

pub(crate) fn inspect_json(engine: &ShaleEngine, pattern: &str, auth: &CloudAuth, cloud_only: bool) -> Result<Value> {
    if cloud_only && !is_remote_uri(pattern) {
        return Err(ShaleError::Engine("local paths disabled in hosted mode".into()));
    }
    let entries = discover_local_or_remote(pattern, engine.cache_root(), auth)?;
    let mut files = Vec::new();
    for entry in entries {
        let hash = if entry.format == SourceFormat::Postgres {
            blake3::hash(entry.path.to_string_lossy().as_bytes()).to_hex().to_string()
        } else {
            hash_file(&entry.path)?
        };
        let src = SourceFile { path: entry.path.clone(), format: entry.format, content_hash: hash };
        let sheets = read_sheets(&src)?;
        let sheet_vals: Vec<Value> = sheets
            .iter()
            .map(|s| {
                let preview: Vec<Vec<String>> = s
                    .rows
                    .iter()
                    .take(15)
                    .map(|r| r.iter().map(|c| c.as_text()).collect())
                    .collect();
                json!({
                    "name": s.sheet_name,
                    "rows": s.rows.len(),
                    "cols": s.col_count(),
                    "template_id": template_signature(s),
                    "preview": preview
                })
            })
            .collect();
        files.push(json!({
            "path": display_inspect_path(pattern, engine.cache_root(), &entry.path),
            "format": format!("{:?}", entry.format),
            "size_bytes": entry.size_bytes,
            "sheets": sheet_vals
        }));
    }
    Ok(json!({ "files": files }))
}

fn display_inspect_path(pattern: &str, cache_root: &Path, entry_path: &Path) -> String {
    if is_remote_uri(pattern) {
        let remote_root = cache_root.join("remote");
        if let Ok(rel) = entry_path.strip_prefix(&remote_root) {
            let mut comps = rel.components();
            let _hash_dir = comps.next();
            let clean: PathBuf = comps.collect();
            if !clean.as_os_str().is_empty() {
                return clean.display().to_string();
            }
        }
        return entry_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("remote_file")
            .to_string();
    }
    entry_path.display().to_string()
}

pub(crate) fn verify_json(engine: &ShaleEngine, pattern: &str, schema_str: &str, auth: &CloudAuth, cloud_only: bool) -> Result<Value> {
    if cloud_only && !is_remote_uri(pattern) {
        return Err(ShaleError::Engine("local paths disabled in hosted mode".into()));
    }
    let schema = parse_cli_schema(schema_str)?;
    let entries = discover_local_or_remote(pattern, engine.cache_root(), auth)?;
    let mut reports = Vec::new();
    for entry in entries {
        let hash = if entry.format == SourceFormat::Postgres {
            blake3::hash(entry.path.to_string_lossy().as_bytes()).to_hex().to_string()
        } else {
            hash_file(&entry.path)?
        };
        let src = SourceFile { path: entry.path, format: entry.format, content_hash: hash };
        for sheet in read_sheets(&src)? {
            if sheet.rows.is_empty() {
                continue;
            }
            let plan = StructuralSynthesizer.synthesize(&sheet, &schema)?;
            let mut verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict)?;
            verified.report.source_uri =
                display_inspect_path(pattern, engine.cache_root(), Path::new(&verified.report.source_uri));
            reports.push(verified.report);
        }
    }
    Ok(json!({ "reports": reports }))
}

fn merge_auth(
    gdrive: Option<String>,
    dropbox: Option<String>,
    gcs: Option<String>,
    onedrive: Option<String>,
    s3_auth: Option<S3Auth>,
) -> CloudAuth {
    let env = CloudAuth::from_env();
    CloudAuth {
        gdrive_token: gdrive.filter(|s| !s.is_empty()).or(env.gdrive_token),
        dropbox_token: dropbox.filter(|s| !s.is_empty()).or(env.dropbox_token),
        gcs_token: gcs.filter(|s| !s.is_empty()).or(env.gcs_token),
        onedrive_token: onedrive.filter(|s| !s.is_empty()).or(env.onedrive_token),
        s3_auth: s3_auth.or(env.s3_auth),
    }
}

async fn read_http_request(stream: &mut TcpStream) -> Result<(String, String)> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let mut header_end = None;
    while header_end.is_none() {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > MAX_ENGINE_HEADER_BYTES {
            return Err(ShaleError::Engine("request headers too large".into()));
        }
        header_end = buf.windows(4).position(|w| w == b"\r\n\r\n");
    }
    let Some(hend) = header_end else { return Ok((String::new(), String::new())) };
    let head = String::from_utf8_lossy(&buf[..hend]).to_string();
    let content_len = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok()).flatten()
        })
        .unwrap_or(0)
        .min(MAX_ENGINE_BODY_BYTES);

    let body_start = hend + 4;
    while buf.len() < body_start + content_len {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body_end = (body_start + content_len).min(buf.len());
    let body = String::from_utf8_lossy(&buf[body_start..body_end]).to_string();
    Ok((head, body))
}

fn header_val<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

fn engine_host_is_local(head: &str) -> bool {
    let Some(raw) = header_val(head, "host").filter(|s| !s.is_empty()) else {
        return false;
    };
    let host = if raw.starts_with('[') {
        raw.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        raw.split(':').next().unwrap_or("")
    };
    matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1")
}

fn engine_bearer_matches(head: &str, expected: &str) -> bool {
    let Some(auth) = header_val(head, "authorization") else {
        return false;
    };
    let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) else {
        return false;
    };
    let a = tok.as_bytes();
    let b = expected.as_bytes();
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

async fn write_json(stream: &mut TcpStream, status: u16, body: &str) -> Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        _ => "Not Found",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nCache-Control: no-store\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{engine_bearer_matches, engine_host_is_local};

    #[test]
    fn engine_security_guards_check_host_and_bearer() {
        assert!(engine_host_is_local("POST /query HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n"));
        assert!(engine_host_is_local("POST /query HTTP/1.1\r\nHost: localhost:8080\r\n\r\n"));
        assert!(!engine_host_is_local("POST /query HTTP/1.1\r\nHost: evil.com:8080\r\n\r\n"));
        assert!(!engine_host_is_local("POST /query HTTP/1.1\r\n\r\n"));

        assert!(engine_bearer_matches("POST /query HTTP/1.1\r\nAuthorization: Bearer sec123\r\n\r\n", "sec123"));
        assert!(!engine_bearer_matches("POST /query HTTP/1.1\r\nAuthorization: Bearer wrong\r\n\r\n", "sec123"));
        assert!(!engine_bearer_matches("POST /query HTTP/1.1\r\n\r\n", "sec123"));
    }
}
