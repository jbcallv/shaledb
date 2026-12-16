use criterion::{criterion_group, criterion_main, Criterion};
use rust_xlsxwriter::Workbook;
use shale_engine::ShaleEngine;
use std::fs;
use std::path::Path;
use tempfile::tempdir;
use tokio::runtime::Runtime;

fn create_5k_row_xlsx(path: &Path) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "BIG BENCHMARK").unwrap();
    ws.write_string(2, 0, "vendor").unwrap();
    ws.write_string(2, 1, "amount").unwrap();
    let mut sum = 0.0;
    for i in 0..5000u32 {
        let v = format!("Vendor_{}", i % 25);
        let a = (i % 100) as f64 + 0.25;
        sum += a;
        ws.write_string(3 + i, 0, &v).unwrap();
        ws.write_number(3 + i, 1, a).unwrap();
    }
    ws.write_string(5003, 0, "Grand Total").unwrap();
    ws.write_number(5003, 1, sum).unwrap();
    wb.save(path).unwrap();
}

fn create_200_file_lake(dir: &Path) {
    for id in 0..200 {
        let mut wb = Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(1, 0, "vendor").unwrap();
        ws.write_string(1, 1, "amount").unwrap();
        let mut sum = 0.0;
        for r in 0..25u32 {
            let amt = 20.0 + r as f64;
            sum += amt;
            ws.write_string(2 + r, 0, format!("V_{}", r % 10)).unwrap();
            ws.write_number(2 + r, 1, amt).unwrap();
        }
        ws.write_string(27, 0, "Total").unwrap();
        ws.write_number(27, 1, sum).unwrap();
        wb.save(dir.join(format!("f_{id:03}.xlsx"))).unwrap();
    }
}

fn bench_warm_queries(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let dir = tempdir().unwrap();

    let xlsx = dir.path().join("bench.xlsx");
    create_5k_row_xlsx(&xlsx);
    let engine = ShaleEngine::new(dir.path().join("cache_5k")).unwrap();
    let q_5k = format!(
        "FROM source(\"{}\") AS s EXTRACT {{ vendor: STRING, amount: CURRENCY }} AGGREGATE SUM(s.amount) AS total BY s.vendor ORDER BY total DESC",
        xlsx.display()
    );
    rt.block_on(engine.execute(&q_5k)).unwrap();
    c.bench_function("warm_5k_xlsx_aggregate", |b| {
        b.to_async(&rt).iter(|| async { engine.execute(&q_5k).await.unwrap() });
    });

    let lake = dir.path().join("lake");
    fs::create_dir_all(&lake).unwrap();
    create_200_file_lake(&lake);
    let lake_eng = ShaleEngine::new(dir.path().join("cache_200")).unwrap();
    let q_200 = format!(
        "FROM source(\"{}/*.xlsx\") AS s EXTRACT {{ vendor: STRING, amount: CURRENCY }} AGGREGATE SUM(s.amount) AS total BY s.vendor",
        lake.display()
    );
    rt.block_on(lake_eng.execute(&q_200)).unwrap();
    c.bench_function("warm_200_files_5k_rows_compacted", |b| {
        b.to_async(&rt).iter(|| async { lake_eng.execute(&q_200).await.unwrap() });
    });
}

criterion_group!(benches, bench_warm_queries);
criterion_main!(benches);
