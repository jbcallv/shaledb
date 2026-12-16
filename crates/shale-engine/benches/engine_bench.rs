use criterion::{criterion_group, criterion_main, Criterion};
use rust_xlsxwriter::Workbook;
use shale_engine::ShaleEngine;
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

fn bench_warm_query(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let dir = tempdir().unwrap();
    let xlsx = dir.path().join("bench.xlsx");
    create_5k_row_xlsx(&xlsx);

    let engine = ShaleEngine::new(dir.path().join("cache")).unwrap();
    let query = format!(
        "FROM source(\"{}\") AS s EXTRACT {{ vendor: STRING, amount: CURRENCY }} AGGREGATE SUM(s.amount) AS total BY s.vendor ORDER BY total DESC",
        xlsx.display()
    );
    rt.block_on(engine.execute(&query)).unwrap();

    c.bench_function("warm_5k_xlsx_aggregate", |b| {
        b.to_async(&rt).iter(|| async { engine.execute(&query).await.unwrap() });
    });
}

criterion_group!(benches, bench_warm_query);
criterion_main!(benches);
