use crate::format::render_batches;
use crate::OutputFormat;
use serde::Deserialize;
use serde_json::json;
use shale_engine::ShaleEngine;
use shale_types::Result;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Deserialize)]
struct QueryPayload {
    query: String,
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
    let mut buf = vec![0u8; 65536];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Ok(());
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = req.split_once("\r\n\r\n").unwrap_or((&req, ""));

    if head.starts_with("GET /health") {
        return write_json(&mut stream, 200, &json!({"status": "ok"}).to_string()).await;
    }

    if head.starts_with("POST /query") {
        let Ok(payload) = serde_json::from_str::<QueryPayload>(body.trim_matches('\0').trim()) else {
            return write_json(&mut stream, 400, &json!({"error": "invalid JSON body, expected {query}"}).to_string()).await;
        };
        return match engine.execute(&payload.query).await {
            Ok(res) => {
                let rows = render_batches(&res.batches, OutputFormat::Json)?;
                let resp = format!(
                    "{{\"rows\":{rows},\"stats\":{{\"files_scanned\":{},\"cache_hits\":{},\"elapsed_ms\":{}}}}}",
                    res.stats.files_scanned, res.stats.cache_hits, res.stats.elapsed_ms
                );
                write_json(&mut stream, 200, &resp).await
            }
            Err(e) => write_json(&mut stream, 400, &json!({"error": e.to_string()}).to_string()).await,
        };
    }

    write_json(&mut stream, 404, &json!({"error": "use GET /health or POST /query"}).to_string()).await
}

async fn write_json(stream: &mut TcpStream, status: u16, body: &str) -> Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    Ok(())
}
