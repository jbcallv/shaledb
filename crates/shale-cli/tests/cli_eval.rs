use rust_xlsxwriter::Workbook;
use std::path::Path;
use std::process::Command;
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
