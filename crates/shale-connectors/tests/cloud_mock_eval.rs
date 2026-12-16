use rust_xlsxwriter::Workbook;
use serde_json::json;
use shale_connectors::{
    browse_s3, discover_dir_entries, list_s3_objects, read_sheets, sync_gdrive_at, S3Auth,
    SourceFile, SourceFormat,
};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use tempfile::TempDir;

fn build_xlsx_bytes() -> Vec<u8> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "Vendor").unwrap();
    ws.write_number(0, 1, 0.0).ok();
    ws.write_string(0, 1, "Amount").unwrap();
    ws.write_string(1, 0, "Acme Corp").unwrap();
    ws.write_number(1, 1, 420.5).unwrap();
    wb.save_to_buffer().unwrap()
}

fn spawn_mock_gdrive(xlsx_bytes: Vec<u8>, hide_csv: Arc<AtomicBool>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_bg = Arc::clone(&seen);

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut req_line = String::new();
            if reader.read_line(&mut req_line).is_err() {
                continue;
            }
            let path = req_line.split_whitespace().nth(1).unwrap_or("").to_string();
            let mut auth_ok = false;
            loop {
                let mut hdr = String::new();
                if reader.read_line(&mut hdr).is_err() || hdr.trim().is_empty() {
                    break;
                }
                if hdr.to_ascii_lowercase().starts_with("authorization:")
                    && hdr.contains("Bearer test-token")
                {
                    auth_ok = true;
                }
            }

            seen_bg.lock().unwrap().push(path.clone());
            let (status, ctype, body): (&str, &str, Vec<u8>) = if !auth_ok {
                ("401 Unauthorized", "application/json", br#"{"error":{"message":"bad token"}}"#.to_vec())
            } else {
                route_gdrive(&path, &xlsx_bytes, hide_csv.load(Ordering::Relaxed))
            };

            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let mut sock = reader.into_inner();
            let _ = sock.write_all(head.as_bytes());
            let _ = sock.write_all(&body);
        }
    });

    (format!("http://{addr}"), seen)
}

fn route_gdrive(path: &str, xlsx_bytes: &[u8], hide_csv: bool) -> (&'static str, &'static str, Vec<u8>) {
    if path.starts_with("/drive/v3/files/folder_mix?") {
        let b = json!({"id": "folder_mix", "name": "Finance", "mimeType": "application/vnd.google-apps.folder"});
        ("200 OK", "application/json", b.to_string().into_bytes())
    } else if path.starts_with("/drive/v3/files?") && path.contains("folder_mix") {
        let mut files = vec![
            json!({"id": "sheet_1", "name": "Q4 Spend", "mimeType": "application/vnd.google-apps.spreadsheet", "md5Checksum": "m1", "capabilities": {"canDownload": true}}),
            json!({"id": "nodl_1", "name": "Locked Report", "mimeType": "application/pdf", "capabilities": {"canDownload": false}}),
            json!({"id": "forb_1", "name": "Restricted", "mimeType": "application/pdf", "capabilities": {"canDownload": true}}),
            json!({"id": "short_1", "name": "Alias", "mimeType": "application/vnd.google-apps.shortcut", "capabilities": {"canDownload": true}}),
        ];
        if !hide_csv {
            files.insert(
                1,
                json!({"id": "csv_1", "name": "Invoices", "mimeType": "text/csv", "md5Checksum": "m2", "capabilities": {"canDownload": true}}),
            );
        }
        let b = json!({ "files": files });
        ("200 OK", "application/json", b.to_string().into_bytes())
    } else if path.starts_with("/drive/v3/files/sheet_1/export?") {
        (
            "200 OK",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            xlsx_bytes.to_vec(),
        )
    } else if path.starts_with("/drive/v3/files/csv_1?") {
        ("200 OK", "text/csv", b"vendor,amount\nGlobex,199.00\n".to_vec())
    } else if path.starts_with("/drive/v3/files/forb_1?") && !path.contains("alt=media") {
        let b = json!({"id": "forb_1", "name": "Restricted", "mimeType": "application/pdf", "capabilities": {"canDownload": true}});
        ("200 OK", "application/json", b.to_string().into_bytes())
    } else if path.starts_with("/drive/v3/files/forb_1?") {
        let b = json!({"error": {"message": "This file cannot be exported by policy"}});
        ("403 Forbidden", "application/json", b.to_string().into_bytes())
    } else if path.starts_with("/drive/v3/files/folder_empty?") {
        let b = json!({"id": "folder_empty", "name": "Empty", "mimeType": "application/vnd.google-apps.folder"});
        ("200 OK", "application/json", b.to_string().into_bytes())
    } else if path.starts_with("/drive/v3/files?") && path.contains("folder_empty") {
        ("200 OK", "application/json", br#"{"files":[]}"#.to_vec())
    } else {
        ("404 Not Found", "application/json", br#"{"error":{"message":"not found"}}"#.to_vec())
    }
}

#[test]
fn gdrive_sync_handles_exports_extensionless_csv_403_and_empty_folders() {
    let hide_csv = Arc::new(AtomicBool::new(false));
    let (base, seen) = spawn_mock_gdrive(build_xlsx_bytes(), Arc::clone(&hide_csv));
    let tmp = TempDir::new().unwrap();

    // 1. Mixed folder succeeds, preserves extensions, and skips restricted/shortcut items cleanly.
    let mix_dir = tmp.path().join("mix");
    sync_gdrive_at("folder/folder_mix", &mix_dir, "test-token", &base).unwrap();
    let entries = discover_dir_entries(&mix_dir).unwrap();
    assert_eq!(entries.len(), 2);

    let xlsx_entry = entries.iter().find(|e| e.format == SourceFormat::Xlsx).expect("exported xlsx");
    let xlsx_src = SourceFile {
        path: xlsx_entry.path.clone(),
        format: xlsx_entry.format,
        content_hash: "m1".into(),
    };
    let sheets = read_sheets(&xlsx_src).unwrap();
    assert_eq!(sheets[0].rows[1][0].as_text(), "Acme Corp");

    let csv_entry = entries.iter().find(|e| e.format == SourceFormat::Csv).expect("extensionless csv got .csv");
    assert!(csv_entry.path.to_string_lossy().ends_with(".csv"));
    let csv_sheets = read_sheets(&SourceFile {
        path: csv_entry.path.clone(),
        format: csv_entry.format,
        content_hash: "m2".into(),
    })
    .unwrap();
    assert_eq!(csv_sheets[0].rows[1][0].as_text(), "Globex");

    // Deleting a file in Drive must prune its stale local copy on next sync.
    hide_csv.store(true, Ordering::Relaxed);
    sync_gdrive_at("folder/folder_mix", &mix_dir, "test-token", &base).unwrap();
    let after_prune = discover_dir_entries(&mix_dir).unwrap();
    assert_eq!(after_prune.len(), 1);
    assert_eq!(after_prune[0].format, SourceFormat::Xlsx);

    // Every Drive request must include shared-drive support.
    let paths = seen.lock().unwrap().clone();
    assert!(!paths.is_empty());
    assert!(paths.iter().all(|p| p.contains("supportsAllDrives=true")), "missing supportsAllDrives: {paths:?}");

    // 2. Direct single-file 403 surfaces Google's JSON error message.
    let err = sync_gdrive_at("forb_1", &tmp.path().join("direct"), "test-token", &base)
        .expect_err("direct 403 must fail");
    let msg = err.to_string();
    assert!(msg.contains("This file cannot be exported by policy"), "unexpected msg: {msg}");

    // 3. Empty folder produces zero entries without erroring.
    let empty_dir = tmp.path().join("empty");
    sync_gdrive_at("folder/folder_empty", &empty_dir, "test-token", &base).unwrap();
    assert!(discover_dir_entries(&empty_dir).unwrap().is_empty());
}

#[test]
fn s3_rejects_malformed_bucket_and_region_before_network() {
    let auth = S3Auth {
        access_key: "ak".into(),
        secret_key: "sk".into(),
        session_token: None,
        region: "us-east-1".into(),
    };
    assert!(list_s3_objects(&auth, "bad/bucket@evil", "").is_err());
    assert!(browse_s3(&auth, Some("bad..bucket")).is_err());

    let bad_region = S3Auth { region: "us-east-1/evil".into(), ..auth };
    assert!(list_s3_objects(&bad_region, "good-bucket", "").is_err());
}
