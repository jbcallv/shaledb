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
