use rust_xlsxwriter::Workbook;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn make_sample(path: &Path) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "HEADER BANNER").unwrap();
    ws.write_string(2, 0, "Vendor").unwrap();
    ws.write_string(2, 1, "Amount").unwrap();
    ws.write_string(3, 0, "Acme").unwrap();
    ws.write_number(3, 1, 420.5).unwrap();
    ws.write_string(4, 0, "Grand Total").unwrap();
    ws.write_number(4, 1, 420.5).unwrap();
    wb.save(path).unwrap();
}

#[test]
fn cli_verify_inspect_and_query_json() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("sample.xlsx");
    let cache = dir.path().join("cache");
    make_sample(&xlsx);

    let bin = env!("CARGO_BIN_EXE_shale");

    let verify_out = Command::new(bin)
        .args(["verify", xlsx.to_str().unwrap(), "--schema", "vendor:STRING,amount:CURRENCY"])
        .output()
        .unwrap();
    assert!(verify_out.status.success(), "{}", String::from_utf8_lossy(&verify_out.stderr));
    assert!(String::from_utf8_lossy(&verify_out.stdout).contains("PASS"));

    let query = format!(
        "FROM source(\"{}\") AS s EXTRACT {{ vendor: STRING, amount: CURRENCY }}",
        xlsx.display()
    );
    let q_out = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "query", &query, "--format", "json"])
        .output()
        .unwrap();
    assert!(q_out.status.success(), "{}", String::from_utf8_lossy(&q_out.stderr));
    let stdout = String::from_utf8_lossy(&q_out.stdout);
    assert!(stdout.contains("Acme"));
    assert!(stdout.contains("420.5"));

    let out_csv = dir.path().join("export.csv");
    let sink_q = format!(
        "FROM source(\"{}\") EXTRACT {{ vendor: STRING, amount: CURRENCY }} INTO csv(\"{}\", mode = \"sync\") VALUES (vendor, amount)",
        xlsx.display(),
        out_csv.display()
    );
    let sink_out = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "query", &sink_q, "--format", "json"])
        .output()
        .unwrap();
    assert!(sink_out.status.success(), "{}", String::from_utf8_lossy(&sink_out.stderr));
    let stderr = String::from_utf8_lossy(&sink_out.stderr);
    assert!(stderr.contains("written=1 skipped=false"));
    assert!(std::fs::read_to_string(&out_csv).unwrap().contains("Acme,420.5"));

    let schemas_out = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "schemas", dir.path().to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    assert!(schemas_out.status.success(), "{}", String::from_utf8_lossy(&schemas_out.stderr));
    let schemas_json = String::from_utf8_lossy(&schemas_out.stdout);
    assert!(schemas_json.contains("clusters"));
    assert!(schemas_json.contains("vendor"));

    let shql_path = dir.path().join("export.shql");
    std::fs::write(
        &shql_path,
        format!(
            "-- Export invoices\nFROM source(\"{}\")\nMODE STRICT\nEXTRACT {{ vendor: STRING, amount: CURRENCY }}\n",
            xlsx.display()
        ),
    )
    .unwrap();
    let run_out = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "run", shql_path.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    assert!(run_out.status.success(), "{}", String::from_utf8_lossy(&run_out.stderr));
    assert!(String::from_utf8_lossy(&run_out.stdout).contains("Acme"));
}

#[test]
fn mcp_stdio_handles_errors_ping_unknown_methods_and_all_tools() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("inv.xlsx");
    let cache = dir.path().join("cache");
    make_sample(&xlsx);

    let bin = env!("CARGO_BIN_EXE_shale");
    let mut child = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let stdin = child.stdin.as_mut().unwrap();
        let lines = [
            "{bad json".to_string(),
            json!({"jsonrpc":"2.0","id":1,"method":"initialize"}).to_string(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
            json!({"jsonrpc":"2.0","id":2,"method":"ping"}).to_string(),
            json!({"jsonrpc":"2.0","id":3,"method":"resources/list"}).to_string(),
            json!({"jsonrpc":"2.0","id":4,"method":"prompts/list"}).to_string(),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/list"}).to_string(),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"shale_connectors","arguments":{}}}).to_string(),
            json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"shale_schemas","arguments":{"pattern":xlsx.to_str().unwrap()}}}).to_string(),
            json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"shale_inspect","arguments":{"pattern":xlsx.to_str().unwrap()}}}).to_string(),
            json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"shale_verify","arguments":{"pattern":xlsx.to_str().unwrap(),"schema":"vendor:STRING,amount:CURRENCY"}}}).to_string(),
            json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"shale_query","arguments":{"query":format!("FROM source(\"{}\") MODE EXPLORE EXTRACT {{ vendor: STRING, amount: CURRENCY }}", xlsx.display())}}}).to_string(),
            json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"missing_tool","arguments":{}}}).to_string(),
        ];
        for l in lines {
            writeln!(stdin, "{l}").unwrap();
        }
    }

    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let replies: Vec<Value> = stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    // Notification (no id) must produce no reply -> 12 replies for 12 requests + bad json.
    assert_eq!(replies.len(), 12, "replies: {stdout}");
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["id"], 1);
    assert_eq!(replies[1]["result"]["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(replies[2]["id"], 2);
    assert_eq!(replies[2]["result"], json!({}));
    assert_eq!(replies[3]["id"], 3);
    assert_eq!(replies[3]["error"]["code"], -32601);
    assert_eq!(replies[4]["id"], 4);
    assert_eq!(replies[4]["error"]["code"], -32601);

    let tools = replies[5]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(names, ["shale_query", "shale_schemas", "shale_inspect", "shale_verify", "shale_connectors"]);

    assert!(replies[6]["result"]["content"][0]["text"].as_str().unwrap().contains("\"local\": true"));
    assert!(replies[7]["result"]["content"][0]["text"].as_str().unwrap().contains("clusters"));
    assert!(replies[8]["result"]["content"][0]["text"].as_str().unwrap().contains("sheets"));
    assert!(replies[9]["result"]["content"][0]["text"].as_str().unwrap().contains("checks_passed"));
    assert!(replies[10]["result"]["content"][0]["text"].as_str().unwrap().contains("Acme"));
    assert_eq!(replies[11]["result"]["isError"], true);
}

#[test]
fn mcp_enforces_read_only_and_root_sandbox_and_csv_escapes_formulas() {
    let dir = tempdir().unwrap();
    let csv_in = dir.path().join("formulas.csv");
    let csv_out = dir.path().join("safe.csv");
    let cache = dir.path().join("cache");
    std::fs::write(&csv_in, "Vendor,Amount\n=CMD('calc'),-42.5\n+SUM(A1:A2),10.0\n").unwrap();

    let bin = env!("CARGO_BIN_EXE_shale");

    // INTO csv escapes formula strings without corrupting negative numbers
    let q = format!(
        "FROM source(\"{}\") EXTRACT {{ vendor: STRING, amount: FLOAT }} INTO csv(\"{}\", mode = \"replace\")",
        csv_in.display(),
        csv_out.display()
    );
    let out = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "query", &q])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let rendered = std::fs::read_to_string(&csv_out).unwrap();
    assert!(rendered.contains("'=CMD('calc')"), "missing quote escape: {rendered}");
    assert!(rendered.contains("'+SUM(A1:A2)"), "missing + escape: {rendered}");
    assert!(rendered.contains("-42.5"), "negative number corrupted: {rendered}");
    assert!(!rendered.contains("'-42.5"), "negative number must not be escaped: {rendered}");

    // MCP default policy blocks INTO, http://, and SHALE_MCP_ROOT escapes
    let mut child = Command::new(bin)
        .args(["--cache-dir", cache.to_str().unwrap(), "mcp"])
        .env("SHALE_MCP_ROOT", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let reqs = [
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"shale_query","arguments":{"query":q}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"shale_query","arguments":{"query":"FROM source(\"http://127.0.0.1:8080/a.csv\") EXTRACT *"}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"shale_query","arguments":{"query":"FROM source(\"../escape.xlsx\") EXTRACT *"}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"shale_inspect","arguments":{"pattern":"/etc/passwd"}}}),
        ];
        for r in reqs {
            writeln!(stdin, "{r}").unwrap();
        }
    }
    let mcp_out = child.wait_with_output().unwrap();
    assert!(mcp_out.status.success());
    let lines: Vec<Value> = String::from_utf8_lossy(&mcp_out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 4);
    for (i, rep) in lines.iter().enumerate() {
        assert_eq!(rep["result"]["isError"], true, "expected error for req {}: {rep}", i + 1);
    }
    assert!(lines[0]["result"]["content"][0]["text"].as_str().unwrap().contains("INTO"));
    assert!(lines[1]["result"]["content"][0]["text"].as_str().unwrap().contains("HTTP"));
    assert!(lines[2]["result"]["content"][0]["text"].as_str().unwrap().contains("traversal"));
    assert!(lines[3]["result"]["content"][0]["text"].as_str().unwrap().contains("SHALE_MCP_ROOT"));
}
