use crate::commands::parse_cli_schema;
use crate::format::render_batches;
use crate::OutputFormat;
use serde::Deserialize;
use serde_json::{json, Value};
use shale_connectors::{
    discover_entries, hash_file, is_remote_uri, read_sheets, resolve_remote_entries, template_signature,
    CloudAuth, SourceFile, SourceFormat,
};
use shale_engine::ShaleEngine;
use shale_synthesizer::{StructuralSynthesizer, Synthesizer};
use shale_types::{ExecutionMode, Result};
use shale_verifier::verify_and_extract;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Deserialize)]
struct QueryPayload {
    query: String,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
}

#[derive(Deserialize)]
struct InspectPayload {
    pattern: String,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
}

#[derive(Deserialize)]
struct VerifyPayload {
    pattern: String,
    schema: String,
    gdrive_token: Option<String>,
    dropbox_token: Option<String>,
}

pub async fn serve_http(cache_dir: &Path, addr: &str) -> Result<()> {
    let engine = Arc::new(ShaleEngine::new(cache_dir)?);
    let listener = TcpListener::bind(addr).await?;
    eprintln!("[shale] HTTP server listening on http://{addr}");

    loop {
        let (stream, _) = listener.accept().await?;
        let eng = Arc::clone(&engine);
        tokio::spawn(async move {
            let _ = handle_conn(stream, eng).await;
        });
    }
}

async fn handle_conn(mut stream: TcpStream, engine: Arc<ShaleEngine>) -> Result<()> {
    let (head, body) = read_http_request(&mut stream).await?;
    if head.is_empty() {
        return Ok(());
    }
    if head.starts_with("OPTIONS ") {
        return write_json(&mut stream, 204, "").await;
    }
    if head.starts_with("GET /health") {
        return write_json(&mut stream, 200, &json!({"status": "ok", "version": "0.3.0"}).to_string()).await;
    }
    if head.starts_with("GET /connectors") {
        let env_auth = CloudAuth::from_env();
        let ocr = std::env::var("SHALE_OCR").unwrap_or_else(|_| "auto".into());
        let resp = json!({
            "local": true,
            "postgres": true,
            "http": true,
            "gdrive": env_auth.gdrive_token.is_some(),
            "dropbox": env_auth.dropbox_token.is_some(),
            "ocr": ocr
        });
        return write_json(&mut stream, 200, &resp.to_string()).await;
    }
    if head.starts_with("POST /inspect") {
        let Ok(p) = serde_json::from_str::<InspectPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern}"}).to_string()).await;
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token);
        return match inspect_json(&engine, &p.pattern, &auth) {
            Ok(v) => write_json(&mut stream, 200, &v.to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /schemas") {
        let Ok(p) = serde_json::from_str::<InspectPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern}"}).to_string()).await;
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token);
        return match engine.discover_schemas(&p.pattern, &auth) {
            Ok(clusters) => write_json(&mut stream, 200, &json!({"clusters": clusters}).to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /verify") {
        let Ok(p) = serde_json::from_str::<VerifyPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {pattern, schema}"}).to_string()).await;
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token);
        return match verify_json(&engine, &p.pattern, &p.schema, &auth) {
            Ok(v) => write_json(&mut stream, 200, &v.to_string()).await,
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }
    if head.starts_with("POST /query") {
        let Ok(p) = serde_json::from_str::<QueryPayload>(&body) else {
            return write_json(&mut stream, 400, &json!({"error": "expected {query}"}).to_string()).await;
        };
        let auth = merge_auth(p.gdrive_token, p.dropbox_token);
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
                let resp = json!({
                    "columns": cols,
                    "rows": rows_val,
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

fn inspect_json(engine: &ShaleEngine, pattern: &str, auth: &CloudAuth) -> Result<Value> {
    let entries = if is_remote_uri(pattern) {
        resolve_remote_entries(pattern, engine.cache_root(), auth)?
    } else {
        discover_entries(pattern)?
    };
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
            "path": entry.path.display().to_string(),
            "format": format!("{:?}", entry.format),
            "size_bytes": entry.size_bytes,
            "sheets": sheet_vals
        }));
    }
    Ok(json!({ "files": files }))
}

fn verify_json(engine: &ShaleEngine, pattern: &str, schema_str: &str, auth: &CloudAuth) -> Result<Value> {
    let schema = parse_cli_schema(schema_str)?;
    let entries = if is_remote_uri(pattern) {
        resolve_remote_entries(pattern, engine.cache_root(), auth)?
    } else {
        discover_entries(pattern)?
    };
    let mut reports = Vec::new();
    for entry in entries {
        let hash = hash_file(&entry.path)?;
        let src = SourceFile { path: entry.path, format: entry.format, content_hash: hash };
        for sheet in read_sheets(&src)? {
            if sheet.rows.is_empty() {
                continue;
            }
            let plan = StructuralSynthesizer.synthesize(&sheet, &schema)?;
            let verified = verify_and_extract(&sheet, &plan, ExecutionMode::Strict)?;
            reports.push(verified.report);
        }
    }
    Ok(json!({ "reports": reports }))
}

fn merge_auth(gdrive: Option<String>, dropbox: Option<String>) -> CloudAuth {
    let env = CloudAuth::from_env();
    CloudAuth {
        gdrive_token: gdrive.filter(|s| !s.is_empty()).or(env.gdrive_token),
        dropbox_token: dropbox.filter(|s| !s.is_empty()).or(env.dropbox_token),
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
        .unwrap_or(0);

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

async fn write_json(stream: &mut TcpStream, status: u16, body: &str) -> Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    Ok(())
}
