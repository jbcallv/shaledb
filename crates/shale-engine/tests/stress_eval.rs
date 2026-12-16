use datafusion::arrow::array::{Float64Array, Int64Array, StringArray};
use rust_xlsxwriter::Workbook;
use shale_engine::ShaleEngine;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn write_cursed_vendor_file(path: &Path, id: usize) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, format!("BATCH #{id}")).unwrap();
    ws.write_string(2, 1, "Vendor").unwrap();
    ws.write_string(2, 2, "Amount").unwrap();
    let mut sum = 0.0;
    for r in 0..20u32 {
        let amt = 10.0 + ((id + r as usize) % 50) as f64;
        sum += amt;
        ws.write_string(3 + r, 1, format!("Vendor_{}", (id + r as usize) % 10)).unwrap();
        ws.write_number(3 + r, 2, amt).unwrap();
    }
    ws.write_string(23, 1, "Grand Total").unwrap();
    ws.write_number(23, 2, sum).unwrap();
    wb.save(path).unwrap();
}

#[tokio::test]
async fn stress_500_messy_xlsx_files_parallel_cold_and_fast_warm() {
    let dir = tempdir().unwrap();
    let data = dir.path().join("lake");
    fs::create_dir_all(&data).unwrap();
    for i in 0..500 {
        write_cursed_vendor_file(&data.join(format!("v_{i:04}.xlsx")), i);
    }

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        FROM source("{}/*.xlsx") AS s
        MODE STRICT
        EXTRACT {{ vendor: STRING, amount: CURRENCY }}
        AGGREGATE SUM(s.amount) AS total, COUNT(*) AS cnt BY s.vendor
        ORDER BY total DESC
        "#,
        data.display()
    );

    let cold = engine.execute(&query).await.unwrap();
    assert_eq!(cold.stats.files_scanned, 500);
    assert_eq!(cold.verifications.len(), 500);
    let counts = cold.batches[0].column(2).as_any().downcast_ref::<Int64Array>().unwrap();
    let total_rows: i64 = (0..counts.len()).map(|i| counts.value(i)).sum();
    assert_eq!(total_rows, 10_000);

    let warm = engine.execute(&query).await.unwrap();
    assert_eq!(warm.stats.cache_hits, 500);
    assert!(warm.stats.elapsed_ms < 50, "warm 500-file query took {}ms", warm.stats.elapsed_ms);

    // Mutate 1 file out of 500: 499 unmodified files must hit Arrow IPC shards without re-parsing xlsx
    write_cursed_vendor_file(&data.join("v_0000.xlsx"), 999);
    let delta = engine.execute(&query).await.unwrap();
    assert_eq!(delta.stats.cache_hits, 499);
}

#[tokio::test]
async fn cte_multimodal_join_with_fuzzy_match_across_xlsx_and_timesheets() {
    let dir = tempdir().unwrap();
    let inv_path = dir.path().join("inv.xlsx");
    let ts_path = dir.path().join("ts.xlsx");

    {
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(5, 1, "DATES: 11/23/2026 - 12/18/2026").unwrap();
        ws.write_string(6, 1, "BILL TO").unwrap();
        ws.write_string(7, 1, "Virginia Farm Bureau").unwrap();
        ws.write_string(10, 1, "Details").unwrap();
        ws.write_string(10, 4, "AMOUNT").unwrap();
        ws.write_string(11, 1, "Consultation").unwrap();
        ws.write_number(11, 4, 12000.0).unwrap();
        ws.write_string(17, 1, "TOTAL").unwrap();
        ws.write_number(17, 4, 12000.0).unwrap();
        wb.save(&inv_path).unwrap();
    }
    {
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(0, 7, "Week Ending:").unwrap();
        ws.write_string(0, 9, "12/18/2026").unwrap();
        ws.write_string(1, 0, "Consultant Name: Joseph Call").unwrap();
        ws.write_string(2, 1, "Mon").unwrap();
        ws.write_string(2, 2, "Weekly Total").unwrap();
        ws.write_number(6, 1, 7.5).unwrap();
        ws.write_number(6, 2, 37.5).unwrap();
        ws.write_string(11, 0, "Billable Hours:").unwrap();
        ws.write_number(11, 1, 7.5).unwrap();
        ws.write_number(11, 2, 37.5).unwrap();
        wb.save(&ts_path).unwrap();
    }

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        r#"
        WITH
          inv AS (
            FROM source("{}")
            MODE STRICT
            WHERE details IS NOT NULL
            EXTRACT {{ bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY }}
          ),
          ts AS (
            FROM source("{}")
            MODE STRICT
            WHERE mon IS NOT NULL
            EXTRACT {{ consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }}
          )
        FROM inv
        JOIN ts ON inv.end_date = ts.week_ending AND FUZZY_MATCH(inv.bill_to, 'Virginia Farm Bureau Inc', 0.8)
        EXTRACT {{ bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }}
        AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours BY inv.bill_to, ts.consultant_name
        "#,
        inv_path.display(),
        ts_path.display()
    );

    let res = engine.execute(&query).await.unwrap();
    let client = res.batches[0].column(0).as_any().downcast_ref::<StringArray>().unwrap();
    let consultant = res.batches[0].column(1).as_any().downcast_ref::<StringArray>().unwrap();
    let billed = res.batches[0].column(2).as_any().downcast_ref::<Float64Array>().unwrap();
    let hours = res.batches[0].column(3).as_any().downcast_ref::<Float64Array>().unwrap();

    assert_eq!(client.value(0), "Virginia Farm Bureau");
    assert_eq!(consultant.value(0), "Joseph Call");
    assert!((billed.value(0) - 12000.0).abs() < 1e-6);
    assert!((hours.value(0) - 37.5).abs() < 1e-6);
}
