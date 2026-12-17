use datafusion::arrow::array::{Array, Float64Array, Int64Array, StringArray};
use rust_xlsxwriter::Workbook;
use shale_engine::ShaleEngine;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn write_cursed_xlsx(path: &Path, rows: &[(&str, f64, &str)]) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Ledger").unwrap();
    ws.write_string(0, 0, "CONFIDENTIAL VENDOR LEDGER").unwrap();
    ws.write_string(2, 1, "Vendor Name").unwrap();
    ws.write_string(2, 2, "Amount Due ($)").unwrap();
    ws.write_string(2, 3, "Notes").unwrap();

    for (i, (v, amt, note)) in rows.iter().enumerate() {
        let r = (3 + i) as u32;
        ws.write_string(r, 1, *v).unwrap();
        ws.write_number(r, 2, *amt).unwrap();
        ws.write_string(r, 3, *note).unwrap();
    }
    let total_r = (3 + rows.len()) as u32;
    ws.write_string(total_r, 1, "Grand Total").unwrap();
    ws.write_number(total_r, 2, rows.iter().map(|r| r.1).sum::<f64>()).unwrap();
    wb.save(path).unwrap();
}

#[tokio::test]
async fn end_to_end_cursed_xlsx_aggregate_and_warm_cache() {
    let dir = tempdir().unwrap();
    let data_dir = dir.path().join("data");
    fs::create_dir_all(&data_dir).unwrap();
    write_cursed_xlsx(
        &data_dir.join("jan.xlsx"),
        &[("Acme", 1200.50, "on time"), ("Beta", 300.00, "delayed freight")],
    );
    write_cursed_xlsx(
        &data_dir.join("feb.xlsx"),
        &[("Acme", 800.00, "delayed freight"), ("Gamma", 150.00, "ok")],
    );

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}/*.xlsx") AS inv
        MODE STRICT
        EXTRACT {{ vendor: STRING, amount_due: CURRENCY, notes: STRING }}
        AGGREGATE SUM(inv.amount_due) AS total_due, COUNT(*) AS cnt BY inv.vendor
        ORDER BY total_due DESC
        "#,
        data_dir.display()
    );

    let cold = engine.execute(&query).await.unwrap();
    assert_eq!(cold.stats.files_scanned, 2);
    assert_eq!(cold.stats.plans_synthesized, 1);
    assert_eq!(cold.stats.template_hits, 1);
    assert_eq!(cold.stats.cache_hits, 0);

    let vendors = cold.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    let totals = cold.batches[0].column(1).as_any().downcast_ref::<Float64Array>().unwrap();
    let counts = cold.batches[0].column(2).as_any().downcast_ref::<Int64Array>().unwrap();
    assert_eq!(vendors.value(0), "Acme");
    assert!((totals.value(0) - 2000.50).abs() < 1e-6);
    assert_eq!(counts.value(0), 2);

    let warm = engine.execute(&query).await.unwrap();
    assert_eq!(warm.stats.cache_hits, 2);
    assert_eq!(warm.stats.plans_synthesized, 0);
}

#[tokio::test]
async fn joins_messy_xlsx_with_csv_and_supports_semantic_filter() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("inv.xlsx");
    let csv = dir.path().join("tiers.csv");
    write_cursed_xlsx(
        &xlsx,
        &[("Acme", 1000.0, "delayed freight"), ("Beta", 500.0, "standard")],
    );
    fs::write(&csv, "vendor,tier\nAcme,Gold\nBeta,Silver\n").unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}") AS inv
        JOIN source("{}") AS t ON inv.vendor = t.vendor
        WHERE SEMANTIC("delayed freight")
        EXTRACT {{ vendor: STRING, amount_due: CURRENCY, notes: STRING }}
        WITH PROVENANCE
        "#,
        xlsx.display(),
        csv.display()
    );

    let res = engine.execute(&query).await.unwrap();
    let vendors = res.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(vendors.len(), 1);
    assert_eq!(vendors.value(0), "Acme");
}

fn write_cursed_timesheet(path: &Path, week_ending: &str, daily_hours: f64) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "Acme Advisory LLC").unwrap();
    ws.write_string(0, 7, "Week Ending:").unwrap();
    ws.write_string(0, 9, week_ending).unwrap();
    ws.write_string(1, 0, "Consultant Name:   Jane Doe").unwrap();

    for (idx, day) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun", "Weekly Total"].iter().enumerate() {
        ws.write_string(2, 1 + idx as u16, *day).unwrap();
    }
    for d in 0..5u16 {
        ws.write_number(6, 1 + d, daily_hours).unwrap();
    }
    let weekly = daily_hours * 5.0;
    ws.write_number(6, 8, weekly).unwrap();

    ws.write_string(11, 0, "Billable Hours:").unwrap();
    for d in 0..5u16 {
        ws.write_number(11, 1 + d, daily_hours).unwrap();
    }
    ws.write_number(11, 8, weekly).unwrap();
    ws.write_string(14, 0, "Client Manager Name:").unwrap();
    ws.write_string(15, 5, "Date: 12/21/2026").unwrap();
    wb.save(path).unwrap();
}

#[tokio::test]
async fn queries_cursed_timesheets_with_header_metadata_and_billable_hours_proof() {
    let dir = tempdir().unwrap();
    let ts_dir = dir.path().join("ts");
    fs::create_dir_all(&ts_dir).unwrap();
    write_cursed_timesheet(&ts_dir.join("w1.xlsx"), "11/27/2026", 7.5);
    write_cursed_timesheet(&ts_dir.join("w2.xlsx"), "12/18/2026", 8.0);

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}/*.xlsx") AS ts
        MODE STRICT
        EXTRACT {{ consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }}
        AGGREGATE SUM(ts.weekly_total) AS hours BY ts.consultant_name, ts.week_ending
        ORDER BY ts.week_ending ASC
        "#,
        ts_dir.display()
    );

    let res = engine.execute(&query).await.unwrap();
    let names = res.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    let weeks = res.batches[0].column(1).as_any().downcast_ref::<StringArray>().unwrap();
    let hours = res.batches[0].column(2).as_any().downcast_ref::<Float64Array>().unwrap();

    assert_eq!(names.value(0), "Jane Doe");
    assert_eq!(weeks.value(0), "2026-11-27");
    assert!((hours.value(0) - 37.5).abs() < 1e-6);
    assert_eq!(weeks.value(1), "2026-12-18");
    assert!((hours.value(1) - 40.0).abs() < 1e-6);
}

#[tokio::test]
async fn splits_invoice_date_range_into_start_and_end_dates() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("inv_range.xlsx");
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(1, 1, "INVOICE #").unwrap();
    ws.write_string(5, 1, "DATES: 11/23/2026 - 12/18/2026").unwrap();
    ws.write_string(10, 1, "Details").unwrap();
    ws.write_string(10, 2, "Rate").unwrap();
    ws.write_string(10, 3, "Hours").unwrap();
    ws.write_string(10, 4, "AMOUNT").unwrap();
    ws.write_string(11, 1, "Consultation").unwrap();
    ws.write_number(11, 2, 80.0).unwrap();
    ws.write_number(11, 3, 150.0).unwrap();
    ws.write_number(11, 4, 12000.0).unwrap();
    ws.write_string(15, 1, "SUBTOTAL").unwrap();
    ws.write_number(15, 4, 12000.0).unwrap();
    ws.write_string(17, 1, "TOTAL").unwrap();
    ws.write_number(17, 4, 12000.0).unwrap();
    wb.save(&xlsx).unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}") AS inv
        MODE STRICT
        WHERE inv.details IS NOT NULL
        EXTRACT {{ start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY }}
        "#,
        xlsx.display()
    );
    let res = engine.execute(&query).await.unwrap();
    let starts = res.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    let ends = res.batches[0].column(1).as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(starts.value(0), "2026-11-23");
    assert_eq!(ends.value(0), "2026-12-18");
}

fn minimal_pdf_bytes(lines: &[&str]) -> Vec<u8> {
    let mut body = String::from("BT /F1 12 Tf 72 720 Td ");
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            body.push_str("0 -16 Td ");
        }
        body.push_str(&format!("({line}) Tj "));
    }
    body.push_str("ET");
    let objs = [
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n".to_string(),
        "2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n".to_string(),
        "3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >> endobj\n".to_string(),
        format!("4 0 obj << /Length {} >> stream\n{body}\nendstream endobj\n", body.len()),
        "5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj\n".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for obj in &objs {
        offsets.push(out.len());
        out.extend_from_slice(obj.as_bytes());
    }
    let xref_pos = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer << /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n", objs.len() + 1).as_bytes(),
    );
    out
}

#[tokio::test]
async fn multimodal_join_across_xlsx_and_pdf() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("inv.xlsx");
    let pdf = dir.path().join("resume.pdf");

    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(5, 1, "DATES: 11/23/2026 - 12/18/2026").unwrap();
    ws.write_string(6, 1, "BILL TO").unwrap();
    ws.write_string(7, 1, "Northwind Logistics").unwrap();
    ws.write_string(10, 1, "Details").unwrap();
    ws.write_string(10, 4, "AMOUNT").unwrap();
    ws.write_string(11, 1, "Consultation").unwrap();
    ws.write_number(11, 4, 12000.0).unwrap();
    ws.write_string(17, 1, "TOTAL").unwrap();
    ws.write_number(17, 4, 12000.0).unwrap();
    wb.save(&xlsx).unwrap();

    fs::write(&pdf, minimal_pdf_bytes(&["JANE DOE", "Senior Software Engineer Northwind Logistics"])).unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}") AS inv
        JOIN source("{}") AS doc ON CONTAINS(LOWER(doc.text), LOWER(inv.bill_to))
        WHERE inv.details IS NOT NULL
        EXTRACT {{ bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY }}
        AGGREGATE SUM(inv.amount) AS total_billed BY inv.bill_to, inv.start_date, inv.end_date, doc.text
        "#,
        xlsx.display(),
        pdf.display()
    );

    let res = engine.execute(&query).await.unwrap();
    let client = res.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    let matched_line = res.batches[0].column(3).as_any().downcast_ref::<StringArray>().unwrap();
    let total = res.batches[0].column(4).as_any().downcast_ref::<Float64Array>().unwrap();
    assert_eq!(client.value(0), "Northwind Logistics");
    assert!(matched_line.value(0).contains("Northwind Logistics"));
    assert!((total.value(0) - 12000.0).abs() < 1e-6);
}

#[tokio::test]
async fn into_parquet_values_sync_and_strict_abort() {
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("inv.xlsx");
    write_cursed_xlsx(
        &xlsx,
        &[("Northwind", 400.0, "Consulting"), ("Acme", 600.0, "Freight")],
    );

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let out_pq = dir.path().join("out/invoices.parquet");
    let pq_query = format!(
        r#"
        FROM source("{}")
        EXTRACT {{ vendor: STRING, notes: STRING, amount_due: CURRENCY }}
        INTO parquet("{}", mode = "sync")
        VALUES (vendor, amount_due)
        "#,
        xlsx.display(),
        out_pq.display()
    );

    let first = engine.execute(&pq_query).await.unwrap();
    assert_eq!(first.stats.rows_written, 2);
    assert!(!first.stats.sink_skipped);
    assert_eq!(first.batches[0].num_columns(), 2);
    assert_eq!(first.batches[0].schema().field(0).name(), "vendor");
    assert_eq!(first.batches[0].schema().field(1).name(), "amount_due");
    assert!(out_pq.exists());

    // Second run with unchanged upstream hash skips sink write.
    let second = engine.execute(&pq_query).await.unwrap();
    assert!(second.stats.sink_skipped);
    assert_eq!(second.stats.rows_written, 0);

    // CSV append writes header once and appends rows on second call.
    let out_csv = dir.path().join("out/invoices.csv");
    let csv_query = format!(
        r#"
        FROM source("{}")
        EXTRACT {{ vendor: STRING, amount_due: CURRENCY }}
        INTO csv("{}", mode = "append")
        VALUES (vendor, amount_due)
        "#,
        xlsx.display(),
        out_csv.display()
    );
    engine.execute(&csv_query).await.unwrap();
    engine.execute(&csv_query).await.unwrap();
    let csv_text = fs::read_to_string(&out_csv).unwrap();
    assert_eq!(csv_text.lines().count(), 5);

    // Corrupt sheet failing TotalCheck in MODE STRICT must NOT write target file.
    let bad_xlsx = dir.path().join("bad.xlsx");
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "Vendor").unwrap();
    ws.write_string(0, 1, "Amount Due").unwrap();
    ws.write_string(1, 0, "Northwind").unwrap();
    ws.write_number(1, 1, 100.0).unwrap();
    ws.write_string(2, 0, "TOTAL").unwrap();
    ws.write_number(2, 1, 999.0).unwrap();
    wb.save(&bad_xlsx).unwrap();

    let bad_out = dir.path().join("out/should_not_exist.parquet");
    let bad_query = format!(
        r#"
        FROM source("{}")
        MODE STRICT
        EXTRACT {{ vendor: STRING, amount_due: CURRENCY }}
        INTO parquet("{}")
        "#,
        bad_xlsx.display(),
        bad_out.display()
    );
    assert!(engine.execute(&bad_query).await.is_err());
    assert!(!bad_out.exists());
}

#[tokio::test]
async fn auto_extract_quarantine_and_schema_clustering() {
    let dir = tempdir().unwrap();
    let lake = dir.path().join("lake");
    let sub = lake.join("sub");
    fs::create_dir_all(&sub).unwrap();

    // Template A: standard invoice ledger
    write_cursed_xlsx(&lake.join("good_a.xlsx"), &[("Northwind", 300.0, "Audit")]);
    // Template B: extra region column + different header naming
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "Client").unwrap();
    ws.write_string(0, 1, "Charge").unwrap();
    ws.write_string(0, 2, "Region").unwrap();
    ws.write_string(1, 0, "Acme").unwrap();
    ws.write_number(1, 1, 500.0).unwrap();
    ws.write_string(1, 2, "East").unwrap();
    wb.save(sub.join("good_b.xlsx")).unwrap();

    // Corrupted spreadsheet whose TOTAL fails verification
    let mut bad_wb = Workbook::new();
    let bad_ws = bad_wb.add_worksheet();
    bad_ws.write_string(0, 0, "Vendor Name").unwrap();
    bad_ws.write_string(0, 1, "Amount Due ($)").unwrap();
    bad_ws.write_string(0, 2, "Notes").unwrap();
    bad_ws.write_string(1, 0, "BadCo").unwrap();
    bad_ws.write_number(1, 1, 100.0).unwrap();
    bad_ws.write_string(1, 2, "Oops").unwrap();
    bad_ws.write_string(2, 0, "Grand Total").unwrap();
    bad_ws.write_number(2, 1, 999.0).unwrap();
    bad_wb.save(sub.join("bad_total.xlsx")).unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();

    // 1. Cluster all files into distinct layout templates without inspecting one by one.
    let clusters = engine
        .discover_schemas(lake.to_str().unwrap(), &Default::default())
        .unwrap();
    assert!(clusters.len() >= 2);

    // 2. EXTRACT * auto-infers schema across heterogeneous templates in a directory.
    let good_dir = dir.path().join("good_only");
    fs::create_dir_all(&good_dir).unwrap();
    fs::copy(lake.join("good_a.xlsx"), good_dir.join("good_a.xlsx")).unwrap();
    fs::copy(sub.join("good_b.xlsx"), good_dir.join("good_b.xlsx")).unwrap();
    let auto_q = format!(r#"FROM source("{}") EXTRACT *"#, good_dir.display());
    let auto_res = engine.execute(&auto_q).await.unwrap();
    let auto_rows: usize = auto_res.batches.iter().map(|b| b.num_rows()).sum();
    assert_eq!(auto_rows, 2);
    assert!(auto_res.batches[0].schema().index_of("vendor_name").is_ok());
    assert!(auto_res.batches[0].schema().index_of("region").is_ok());

    // 3. MODE QUARANTINE maps company across Vendor Name & Client, Charge -> amount,
    //    extracts valid files cleanly, and isolates bad_total.xlsx without crashing.
    let out_pq = dir.path().join("out/clean.parquet");
    let quar_q = format!(
        r#"
        FROM source("{}")
        MODE QUARANTINE
        EXTRACT {{ company: STRING, amount: CURRENCY }}
        INTO parquet("{}")
        "#,
        lake.display(),
        out_pq.display()
    );
    let q_res = engine.execute(&quar_q).await.unwrap();
    assert_eq!(q_res.stats.quarantined_count, 1);
    assert_eq!(q_res.quarantined.len(), 1);
    assert!(q_res.quarantined[0].source_uri.contains("bad_total.xlsx"));
    assert_eq!(q_res.stats.rows_written, 2);
    assert!(out_pq.exists());

    // Warm run still returns quarantined metadata and fast cache hits.
    let q_warm = engine.execute(&quar_q).await.unwrap();
    assert_eq!(q_warm.stats.quarantined_count, 1);
    assert_eq!(q_warm.quarantined.len(), 1);

    // 4. cloud_only mode blocks local file paths, postgres:// sources, and file sinks.
    let hosted = ShaleEngine::new(dir.path().join("hosted_cache")).unwrap().with_cloud_only(true);
    let local_err = hosted.execute(&auto_q).await.err().expect("local path blocked");
    assert!(local_err.to_string().contains("local paths are disabled"));
    let pg_src_err = hosted
        .execute(r#"FROM source("postgres://localhost/db?table=x") EXTRACT { a: INT }"#)
        .await
        .err()
        .expect("pg source blocked");
    assert!(pg_src_err.to_string().contains("only allowed in INTO sinks"));
}

#[tokio::test]
async fn empty_dir_in_quarantine_and_semantic_returns_zero_rows() {
    let dir = tempdir().unwrap();
    let empty_dir = dir.path().join("empty_folder");
    fs::create_dir_all(&empty_dir).unwrap();
    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();

    for mode in ["MODE QUARANTINE", "MODE SEMANTIC"] {
        for extract in ["EXTRACT *", "EXTRACT { vendor: STRING, total: CURRENCY }"] {
            let q = format!(r#"FROM source("{}") {mode} {extract}"#, empty_dir.display());
            let res = engine.execute(&q).await.unwrap();
            let rows: usize = res.batches.iter().map(|b| b.num_rows()).sum();
            assert_eq!(rows, 0, "expected 0 rows for {mode} {extract}");
            assert_eq!(res.stats.files_scanned, 0);
        }
    }

    let strict_q = format!(r#"FROM source("{}") MODE STRICT EXTRACT *"#, empty_dir.display());
    let err = engine.execute(&strict_q).await.err().expect("strict empty folder errors");
    assert!(err.to_string().contains("empty_folder"));
}

#[tokio::test]
async fn extract_star_multi_sheet_returns_result_sets_and_semantic_explains_skips() {
    let dir = tempdir().unwrap();
    let wb_path = dir.path().join("multi.xlsx");
    let mut wb = Workbook::new();
    let ws1 = wb.add_worksheet();
    ws1.set_name("Invoices").unwrap();
    ws1.write_string(0, 0, "Vendor").unwrap();
    ws1.write_string(0, 1, "Amount").unwrap();
    ws1.write_string(1, 0, "Acme").unwrap();
    ws1.write_number(1, 1, 120.5).unwrap();

    let ws2 = wb.add_worksheet();
    ws2.set_name("Headcount").unwrap();
    ws2.write_string(0, 0, "Department").unwrap();
    ws2.write_string(0, 1, "Seats").unwrap();
    ws2.write_string(1, 0, "Engineering").unwrap();
    ws2.write_number(1, 1, 14).unwrap();
    wb.save(&wb_path).unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let q_multi = format!(r#"FROM source("{}") EXTRACT *"#, wb_path.display());
    let res_multi = engine.execute(&q_multi).await.unwrap();
    assert_eq!(res_multi.result_sets.len(), 2);

    let sem_dir = dir.path().join("sem_mix");
    fs::create_dir_all(&sem_dir).unwrap();
    fs::write(sem_dir.join("good.csv"), "vendor,amount\nAcme,$50.00\n").unwrap();
    fs::write(sem_dir.join("notes.csv"), "author,comment\nJoe,hello world\n").unwrap();
    let q_sem = format!(
        r#"FROM source("{}") MODE SEMANTIC EXTRACT {{ vendor: STRING, amount: CURRENCY }}"#,
        sem_dir.display()
    );
    let res_sem = engine.execute(&q_sem).await.unwrap();
    let rows: usize = res_sem.batches.iter().map(|b| b.num_rows()).sum();
    assert_eq!(rows, 1);
    assert!(
        res_sem.verifications.iter().any(|v| v.source_uri.contains("notes.csv") && !v.warnings.is_empty()),
        "expected SEMANTIC warning explaining skipped notes.csv: {:?}",
        res_sem.verifications
    );
}

#[tokio::test]
async fn hostile_inputs_corrupt_pdf_short_semantic_tokens_and_strict_sheets() {
    let dir = tempdir().unwrap();
    let mix = dir.path().join("mix");
    fs::create_dir_all(&mix).unwrap();
    fs::write(mix.join("valid.csv"), "dept,amount\nHR Onboarding,$100.00\nPayroll,$200.00\n").unwrap();
    fs::write(mix.join("corrupt.pdf"), b"%PDF-1.4\nnot-a-valid-xref-trailer-junk\x00\xff").unwrap();

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();

    // Quarantine isolates corrupt PDF while keeping valid CSV rows and 2-char SEMANTIC('HR') matches cleanly
    let q = format!(
        r#"FROM source("{}") MODE QUARANTINE WHERE SEMANTIC(dept, 'HR') EXTRACT {{ dept: STRING, amount: CURRENCY }}"#,
        mix.display()
    );
    let res = engine.execute(&q).await.unwrap();
    let rows: usize = res.batches.iter().map(|b| b.num_rows()).sum();
    assert_eq!(rows, 1);
    assert!(
        res.quarantined.iter().any(|item| item.source_uri.contains("corrupt.pdf")),
        "expected corrupt.pdf quarantined: {:?}",
        res.quarantined
    );

    // Over-limit expression (>512 tokens) fails cleanly in parser without panicking
    let bloated_pred = vec!["dept = 'HR'"; 200].join(" OR ");
    let q_big = format!(r#"FROM source("{}") WHERE {bloated_pred} EXTRACT *"#, mix.join("valid.csv").display());
    assert!(engine.execute(&q_big).await.is_err());

    // MODE STRICT fails when a visible workbook sheet cannot map to the requested schema
    let wb_path = dir.path().join("strict_two.xlsx");
    let mut wb = Workbook::new();
    let ws1 = wb.add_worksheet();
    ws1.write_string(0, 0, "Vendor").unwrap();
    ws1.write_string(0, 1, "Amount").unwrap();
    ws1.write_string(1, 0, "Acme").unwrap();
    ws1.write_number(1, 1, 10.0).unwrap();
    let ws2 = wb.add_worksheet();
    ws2.write_string(0, 0, "Notes").unwrap();
    ws2.write_string(1, 0, "Just free text").unwrap();
    wb.save(&wb_path).unwrap();

    let q_strict = format!(
        r#"FROM source("{}") MODE STRICT EXTRACT {{ vendor: STRING, amount: CURRENCY }}"#,
        wb_path.display()
    );
    assert!(engine.execute(&q_strict).await.is_err(), "MODE STRICT should fail when second visible sheet fails schema");
}
