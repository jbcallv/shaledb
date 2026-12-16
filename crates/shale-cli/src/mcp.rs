use crate::format::render_batches;
use crate::OutputFormat;
use serde_json::{json, Value};
use shale_engine::ShaleEngine;
use shale_types::Result;
use std::io::{self, BufRead, Write};
use std::path::Path;

pub async fn serve(cache_dir: &Path) -> Result<()> {
    let engine = ShaleEngine::new(cache_dir)?;
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "protocolVersion": "2024-11-05", "capabilities": { "tools": {} }, "serverInfo": { "name": "shale", "version": "0.1.0" } }
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [{
                        "name": "shale_query",
                        "description": "Execute a ShaleQL query directly against raw Excel, CSV, or JSON files.",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "query": { "type": "string" } },
                            "required": ["query"]
                        }
                    }]
                }
            }),
            "tools/call" => handle_tool_call(&engine, id, &req).await,
            _ => continue,
        };
        writeln!(stdout, "{resp}")?;
        stdout.flush()?;
    }
    Ok(())
}

async fn handle_tool_call(engine: &ShaleEngine, id: Value, req: &Value) -> Value {
    let query = req
        .pointer("/params/arguments/query")
        .and_then(Value::as_str)
        .unwrap_or("");

    match engine.execute(query).await {
        Ok(res) => match render_batches(&res.batches, OutputFormat::Json) {
            Ok(text) => json!({ "jsonrpc": "2.0", "id": id, "result": { "content": [{ "type": "text", "text": text }] } }),
            Err(e) => json!({ "jsonrpc": "2.0", "id": id, "result": { "isError": true, "content": [{ "type": "text", "text": e.to_string() }] } }),
        },
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "result": { "isError": true, "content": [{ "type": "text", "text": e.to_string() }] } }),
    }
}
