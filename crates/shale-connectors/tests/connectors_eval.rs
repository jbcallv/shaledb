use rust_xlsxwriter::Workbook;
use shale_connectors::{discover_sources, read_sheets, template_signature};
use std::path::Path;
use tempfile::tempdir;

fn write_cursed_invoice_xlsx(path: &Path, amounts: &[f64]) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Q1_Invoices").unwrap();

    ws.write_string(0, 0, "ACME LOGISTICS CORP - INTERNAL").unwrap();
    ws.write_string(1, 0, "Generated: 2026-03-01").unwrap();
    ws.write_string(3, 1, "Vendor Name").unwrap();
    ws.write_string(3, 2, "Amount Due ($)").unwrap();
    ws.write_string(3, 3, "Due Date").unwrap();

    for (i, amt) in amounts.iter().enumerate() {
        let r = (4 + i) as u32;
        ws.write_string(r, 1, format!("Vendor_{i}")).unwrap();
        ws.write_number(r, 2, *amt).unwrap();
        ws.write_string(r, 3, "2026-04-01").unwrap();
    }

    let total_row = (4 + amounts.len()) as u32;
    ws.write_string(total_row, 1, "Grand Total").unwrap();
    ws.write_number(total_row, 2, amounts.iter().sum::<f64>()).unwrap();
    wb.save(path).unwrap();
}

#[test]
fn discovers_reads_and_fingerprints_cursed_xlsx() {
    let dir = tempdir().unwrap();
    let f1 = dir.path().join("inv_a.xlsx");
    let f2 = dir.path().join("inv_b.xlsx");
    write_cursed_invoice_xlsx(&f1, &[100.0, 250.5, 49.5]);
    write_cursed_invoice_xlsx(&f2, &[900.0, 1200.0, 300.0]);

    let pattern = format!("{}/*.xlsx", dir.path().display());
    let sources = discover_sources(&pattern).unwrap();
    assert_eq!(sources.len(), 2);

    let s1 = read_sheets(&sources[0]).unwrap();
    let s2 = read_sheets(&sources[1]).unwrap();
    assert_eq!(s1[0].sheet_name, "Q1_Invoices");
    assert_eq!(s1[0].cell(3, 1).as_text(), "Vendor Name");
    assert_eq!(template_signature(&s1[0]), template_signature(&s2[0]));
}
