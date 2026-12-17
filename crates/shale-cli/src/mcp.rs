use crate::format::render_result_sets;
use crate::server::{inspect_json, verify_json};
use crate::OutputFormat;
use serde_json::{json, Value};
use shale_connectors::CloudAuth;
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
        if let Some(resp) = handle_jsonrpc_line(&engine, &line).await {
            writeln!(stdout, "{resp}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

async fn handle_jsonrpc_line(engine: &ShaleEngine, line: &str) -> Option<Value> {
    let Ok(req) = serde_json::from_str::<Value>(line) else {
        return Some(rpc_err(Value::Null, -32700, "Parse error: invalid JSON"));
    };
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let req_id = req.get("id").cloned()?;

    let resp = match method {
        "initialize" => rpc_ok(
            req_id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "shale", "version": env!("CARGO_PKG_VERSION") }
            }),
        ),
        "ping" => rpc_ok(req_id, json!({})),
        "tools/list" => rpc_ok(req_id, json!({ "tools": tool_definitions() })),
        "tools/call" => handle_tool_call(engine, req_id, &req).await,
        _ => rpc_err(req_id, -32601, &format!("Method not found: {method}")),
    };
    Some(resp)
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "shale_query",
            "description": "Execute a ShaleQL query directly against spreadsheets, CSV, JSON, PDF, DOCX, PPTX, images, Postgres, or env-configured cloud URIs (gdrive://, dropbox://, gs://, s3://). Syntax: [WITH cte AS (...)] FROM source(\"<path_or_uri>\") [AS alias] [MODE STRICT|SEMANTIC|EXPLORE|QUARANTINE] [WHERE ...] EXTRACT * | { col: STRING|INT|FLOAT|CURRENCY|DATE|BOOL[?] [FROM \"Raw Header\"], ... } [AGGREGATE ...] [ORDER BY ...] [LIMIT n] [WITH PROVENANCE] [INTO postgres|parquet|csv(...)].",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string", "description": "ShaleQL query string" } },
                "required": ["query"]
            }
        },
        {
            "name": "shale_schemas",
            "description": "Discover template clusters and inferred column schemas (name, dtype, nullable) across a file, directory, glob, or cloud URI before writing EXTRACT.",
            "inputSchema": {
                "type": "object",
                "properties": { "pattern": { "type": "string", "description": "Local path/glob or cloud URI" } },
                "required": ["pattern"]
            }
        },
        {
            "name": "shale_inspect",
            "description": "Inspect raw parsed sheets, row/column dimensions, and the first 15 rows of raw cell text so you can see exact header names.",
            "inputSchema": {
                "type": "object",
                "properties": { "pattern": { "type": "string", "description": "Local path/glob or cloud URI" } },
                "required": ["pattern"]
            }
        },
        {
            "name": "shale_verify",
            "description": "Strictly verify matching files against a comma-separated col:TYPE? schema (e.g. 'vendor:STRING,amount:CURRENCY') and return per-sheet verification reports.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Local path/glob or cloud URI" },
                    "schema": { "type": "string", "description": "Comma-separated col:TYPE? fields" }
                },
                "required": ["pattern", "schema"]
            }
        },
        {
            "name": "shale_connectors",
            "description": "List which local and cloud connectors (postgres, gdrive, dropbox, gcs, s3, ocr) are configured in this MCP process environment.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

async fn handle_tool_call(engine: &ShaleEngine, id: Value, req: &Value) -> Value {
    let tool = req.pointer("/params/name").and_then(Value::as_str).unwrap_or("");
    let args = req.pointer("/params/arguments");

    match tool {
        "shale_query" => {
            let Some(query) = args.and_then(|a| a.get("query")).and_then(Value::as_str) else {
                return rpc_err(id, -32602, "Missing required string argument: query");
            };
            if let Err(msg) = check_mcp_query_policy(query) {
                return tool_err(id, &msg);
            }
            match engine.execute(query).await {
                Ok(res) => match render_result_sets(&res.result_sets, &res.batches, OutputFormat::Json) {
                    Ok(text) => {
                        let mut content = vec![json!({ "type": "text", "text": text })];
                        if !res.quarantined.is_empty() {
                            let notes = res
                                .quarantined
                                .iter()
                                .map(|q| format!("{} -> {}", q.source_uri, q.reason))
                                .collect::<Vec<_>>()
                                .join("\n");
                            content.push(json!({ "type": "text", "text": format!("[quarantined]\n{notes}") }));
                        }
                        let warns: Vec<String> = res
                            .verifications
                            .iter()
                            .flat_map(|v| v.warnings.iter().map(move |w| format!("{} [{}]: {w}", v.source_uri, v.sheet_name)))
                            .collect();
                        if !warns.is_empty() {
                            content.push(json!({ "type": "text", "text": format!("[warnings]\n{}", warns.join("\n")) }));
                        }
                        rpc_ok(id, json!({ "content": content }))
                    }
                    Err(e) => tool_err(id, &e.to_string()),
                },
                Err(e) => tool_err(id, &e.to_string()),
            }
        }
        "shale_schemas" => {
            let Some(pattern) = args.and_then(|a| a.get("pattern")).and_then(Value::as_str) else {
                return rpc_err(id, -32602, "Missing required string argument: pattern");
            };
            if let Err(msg) = check_mcp_source_policy(pattern) {
                return tool_err(id, &msg);
            }
            match engine.discover_schemas(pattern, &CloudAuth::from_env()) {
                Ok(clusters) => tool_json(id, &json!({ "clusters": clusters })),
                Err(e) => tool_err(id, &e.to_string()),
            }
        }
        "shale_inspect" => {
            let Some(pattern) = args.and_then(|a| a.get("pattern")).and_then(Value::as_str) else {
                return rpc_err(id, -32602, "Missing required string argument: pattern");
            };
            if let Err(msg) = check_mcp_source_policy(pattern) {
                return tool_err(id, &msg);
            }
            match inspect_json(engine, pattern, &CloudAuth::from_env(), false) {
                Ok(val) => tool_json(id, &val),
                Err(e) => tool_err(id, &e.to_string()),
            }
        }
        "shale_verify" => {
            let Some(pattern) = args.and_then(|a| a.get("pattern")).and_then(Value::as_str) else {
                return rpc_err(id, -32602, "Missing required string argument: pattern");
            };
            let Some(schema) = args.and_then(|a| a.get("schema")).and_then(Value::as_str) else {
                return rpc_err(id, -32602, "Missing required string argument: schema");
            };
            if let Err(msg) = check_mcp_source_policy(pattern) {
                return tool_err(id, &msg);
            }
            match verify_json(engine, pattern, schema, &CloudAuth::from_env(), false) {
                Ok(val) => tool_json(id, &val),
                Err(e) => tool_err(id, &e.to_string()),
            }
        }
        "shale_connectors" => {
            let auth = CloudAuth::from_env();
            let ocr = std::env::var("SHALE_OCR").unwrap_or_else(|_| "auto".into());
            let allow_net = std::env::var("SHALE_MCP_ALLOW_NETWORK").as_deref() == Ok("1");
            let allow_write = std::env::var("SHALE_MCP_ALLOW_WRITE").as_deref() == Ok("1");
            tool_json(
                id,
                &json!({
                    "local": true,
                    "postgres": allow_write,
                    "http": allow_net,
                    "read_only": !allow_write,
                    "gdrive": auth.gdrive_token.is_some(),
                    "dropbox": auth.dropbox_token.is_some(),
                    "gcs": auth.gcs_token.is_some(),
                    "s3": auth.s3_auth.is_some(),
                    "ocr": ocr
                }),
            )
        }
        _ => tool_err(id, &format!("Unknown tool '{tool}'")),
    }
}

fn check_mcp_query_policy(query: &str) -> std::result::Result<(), String> {
    let ast = shale_lang::parse_query(query).map_err(|e| e.to_string())?;
    let allow_write = std::env::var("SHALE_MCP_ALLOW_WRITE").as_deref() == Ok("1");
    if ast.into_sink.is_some() && !allow_write {
        return Err("INTO sinks are disabled in MCP read-only mode (set SHALE_MCP_ALLOW_WRITE=1 to enable)".into());
    }
    let mut uris = Vec::new();
    collect_ast_uris(&ast, &mut uris);
    for u in uris {
        check_mcp_source_policy(&u)?;
    }
    Ok(())
}

fn collect_ast_uris(ast: &shale_lang::QueryAst, out: &mut Vec<String>) {
    for cte in &ast.ctes {
        collect_ast_uris(&cte.query, out);
    }
    if let shale_lang::SourceTarget::Uri(u) = &ast.source.target {
        out.push(u.clone());
    }
    for j in &ast.joins {
        if let shale_lang::SourceTarget::Uri(u) = &j.source.target {
            out.push(u.clone());
        }
    }
}

fn check_mcp_source_policy(uri: &str) -> std::result::Result<(), String> {
    let lower = uri.trim().to_ascii_lowercase();
    let allow_net = std::env::var("SHALE_MCP_ALLOW_NETWORK").as_deref() == Ok("1");
    if (lower.starts_with("http://") || lower.starts_with("https://")) && !allow_net {
        return Err("HTTP/HTTPS source URIs are disabled in MCP mode (set SHALE_MCP_ALLOW_NETWORK=1 to enable)".into());
    }
    if (lower.starts_with("postgres://") || lower.starts_with("postgresql://")) && !allow_net {
        return Err("postgres:// sources are disabled in MCP mode (set SHALE_MCP_ALLOW_NETWORK=1 to enable)".into());
    }
    if let Ok(root) = std::env::var("SHALE_MCP_ROOT")
        && !root.trim().is_empty()
        && !lower.contains("://")
    {
        if std::path::Path::new(uri).components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Err("Path traversal '..' is not allowed when SHALE_MCP_ROOT is set".into());
        }
        let root_can = std::fs::canonicalize(root.trim()).map_err(|e| format!("Invalid SHALE_MCP_ROOT: {e}"))?;
        let candidate = std::path::Path::new(uri);
        let probe = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            root_can.join(candidate)
        };
        let mut check = probe.clone();
        while !check.exists() {
            let Some(p) = check.parent() else { break };
            check = p.to_path_buf();
        }
        let can = std::fs::canonicalize(&check).map_err(|e| format!("Invalid path '{uri}': {e}"))?;
        if !can.starts_with(&root_can) {
            return Err(format!("Path '{uri}' escapes SHALE_MCP_ROOT"));
        }
    }
    Ok(())
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_err(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_json(id: Value, val: &Value) -> Value {
    let text = serde_json::to_string_pretty(val).unwrap_or_else(|_| val.to_string());
    rpc_ok(id, json!({ "content": [{ "type": "text", "text": text }] }))
}

fn tool_err(id: Value, msg: &str) -> Value {
    rpc_ok(id, json!({ "isError": true, "content": [{ "type": "text", "text": msg }] }))
}
