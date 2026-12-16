use image::{ImageBuffer, Rgb};
use rust_xlsxwriter::Workbook;
use shale_connectors::{
    build_copy_in_sql, build_create_table_sql, discover_sources, is_remote_uri, parse_list_objects_xml,
    parse_pg_uri, parse_sts_xml, quote_pg_ident, read_sheets, resolve_remote_entries, sign_aws_request,
    template_signature, CloudAuth, PgColType, PgColumn, S3Auth, SourceFormat,
};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use tempfile::tempdir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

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

    let csv_a = dir.path().join("a.csv");
    let csv_b = dir.path().join("b.csv");
    fs::write(&csv_a, "vendor,amount\nAcme,$50.00\n").unwrap();
    fs::write(&csv_b, "author,comment\nJoe,hello world\n").unwrap();
    let sa = read_sheets(&discover_sources(csv_a.to_str().unwrap()).unwrap()[0]).unwrap();
    let sb = read_sheets(&discover_sources(csv_b.to_str().unwrap()).unwrap()[0]).unwrap();
    assert_ne!(template_signature(&sa[0]), template_signature(&sb[0]));
}

fn write_minimal_docx(path: &Path) {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Master Services Agreement</w:t></w:r></w:p>
    <w:tbl>
      <w:tr><w:tc><w:p><w:r><w:t>Service</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Fee</w:t></w:r></w:p></w:tc></w:tr>
      <w:tr><w:tc><w:p><w:r><w:t>Audit</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>$2,500.00</w:t></w:r></w:p></w:tc></w:tr>
    </w:tbl>
  </w:body>
</w:document>"#;
    let file = File::create(path).unwrap();
    let mut zip = ZipWriter::new(file);
    zip.start_file("word/document.xml", SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap();
}

fn minimal_pdf_bytes(text: &str) -> Vec<u8> {
    let body = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET");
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

#[test]
fn reads_docx_pdf_and_markdown() {
    let dir = tempdir().unwrap();
    let docx_path = dir.path().join("contract.docx");
    let pdf_path = dir.path().join("summary.pdf");
    let md_path = dir.path().join("notes.md");

    write_minimal_docx(&docx_path);
    fs::write(&pdf_path, minimal_pdf_bytes("Rust Agentic Systems")).unwrap();
    fs::write(&md_path, "# Title\nShip fast\n").unwrap();

    let docx_src = discover_sources(docx_path.to_str().unwrap()).unwrap();
    assert_eq!(docx_src[0].format, SourceFormat::Docx);
    let docx_sheets = read_sheets(&docx_src[0]).unwrap();
    assert_eq!(docx_sheets.len(), 2);
    assert_eq!(docx_sheets[0].cell(1, 1).as_text(), "Master Services Agreement");
    assert_eq!(docx_sheets[1].cell(1, 1).as_text(), "$2,500.00");

    let pdf_src = discover_sources(pdf_path.to_str().unwrap()).unwrap();
    assert_eq!(pdf_src[0].format, SourceFormat::Pdf);
    let pdf_sheets = read_sheets(&pdf_src[0]).unwrap();
    assert!(pdf_sheets[0].cell(1, 2).as_text().contains("Rust Agentic Systems"));

    let md_src = discover_sources(md_path.to_str().unwrap()).unwrap();
    assert_eq!(md_src[0].format, SourceFormat::Text);
    let md_sheets = read_sheets(&md_src[0]).unwrap();
    assert_eq!(md_sheets[0].cell(2, 1).as_text(), "Ship fast");
}

#[test]
fn reads_pptx_image_dhash_spatial_pdf_and_postgres_uri() {
    let dir = tempdir().unwrap();

    // 1. PPTX
    let pptx_path = dir.path().join("deck.pptx");
    let slide_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
      <p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Q4 Revenue $120,000</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld>
    </p:sld>"#;
    {
        let mut zip = ZipWriter::new(File::create(&pptx_path).unwrap());
        zip.start_file("ppt/slides/slide1.xml", SimpleFileOptions::default()).unwrap();
        zip.write_all(slide_xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    let pptx_src = discover_sources(pptx_path.to_str().unwrap()).unwrap();
    assert_eq!(pptx_src[0].format, SourceFormat::Pptx);
    let pptx_sheets = read_sheets(&pptx_src[0]).unwrap();
    assert_eq!(pptx_sheets[0].cell(1, 2).as_text(), "Q4 Revenue $120,000");

    // 2. Image perceptual dHash (zero external OCR required)
    let img_path = dir.path().join("shot.png");
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(32, 32, |x, _| {
        let v = (x * 7) as u8;
        Rgb([v, v, v])
    });
    img.save(&img_path).unwrap();
    let img_src = discover_sources(img_path.to_str().unwrap()).unwrap();
    assert_eq!(img_src[0].format, SourceFormat::Image);
    let img_sheets = read_sheets(&img_src[0]).unwrap();
    assert_eq!(img_sheets[0].cell(1, 1).as_text(), "32");
    assert_eq!(img_sheets[0].cell(1, 3).as_text().len(), 16);

    // 3. Postgres URI parser
    let pg = parse_pg_uri("postgres://user:pass@localhost:5432/prod?table=orders").unwrap();
    assert_eq!(pg.sql, "SELECT * FROM orders");

    // 4. Remote URI detection & clean token guards
    assert!(is_remote_uri("gdrive://folder123"));
    assert!(is_remote_uri("dropbox:///finance"));
    assert!(is_remote_uri("https://example.com/inv.xlsx"));
    let g_err = resolve_remote_entries("gdrive://folder123", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(g_err.to_string().contains("SHALE_GDRIVE_TOKEN"));
    let d_err = resolve_remote_entries("dropbox:///finance", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(d_err.to_string().contains("SHALE_DROPBOX_TOKEN"));

    // 5. Postgres DDL & COPY helpers + SQL-injection guard
    assert_eq!(quote_pg_ident("public.invoices").unwrap(), r#""public"."invoices""#);
    assert!(quote_pg_ident("bad; DROP TABLE x").is_err());
    let cols = vec![
        PgColumn { name: "bill_to".into(), kind: PgColType::Text },
        PgColumn { name: "amount".into(), kind: PgColType::Double },
        PgColumn { name: "hours".into(), kind: PgColType::BigInt },
    ];
    let ddl = build_create_table_sql("analytics.invoices", &cols).unwrap();
    assert_eq!(
        ddl,
        r#"CREATE TABLE IF NOT EXISTS "analytics"."invoices" ("bill_to" TEXT, "amount" DOUBLE PRECISION, "hours" BIGINT)"#
    );
    let copy = build_copy_in_sql("invoices", &cols).unwrap();
    assert_eq!(copy, r#"COPY "invoices" ("bill_to", "amount", "hours") FROM STDIN (FORMAT csv)"#);

    // 6. Bare directory path & recursive ** glob discovery
    let nested = dir.path().join("nested/q1/deep");
    fs::create_dir_all(&nested).unwrap();
    fs::write(dir.path().join("nested/top.csv"), "a,b\n1,2\n").unwrap();
    fs::write(nested.join("inner.csv"), "a,b\n3,4\n").unwrap();
    fs::write(nested.join("ignore.bin"), [0u8, 1, 2]).unwrap();

    let dir_sources = discover_sources(dir.path().join("nested").to_str().unwrap()).unwrap();
    assert_eq!(dir_sources.len(), 2);
    let glob_sources = discover_sources(&format!("{}/nested/**/*", dir.path().display())).unwrap();
    assert_eq!(glob_sources.len(), 2);

    // 7. S3 & GCS URI detection, credential guards, STS XML & ListObjectsV2 parsing, SigV4
    assert!(is_remote_uri("s3://acme-fin/exports"));
    assert!(is_remote_uri("gs://acme-fin/exports"));
    let gcs_err = resolve_remote_entries("gs://acme-fin/exports", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(gcs_err.to_string().contains("SHALE_GCS_TOKEN"));
    let s3_err = resolve_remote_entries("s3://acme-fin/exports", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(s3_err.to_string().contains("AWS"));

    let sts_xml = r#"<AssumeRoleResponse><AssumeRoleResult><Credentials><AccessKeyId>ASIA123</AccessKeyId><SecretAccessKey>sec456</SecretAccessKey><SessionToken>tok789</SessionToken></Credentials></AssumeRoleResult></AssumeRoleResponse>"#;
    let s3_creds = parse_sts_xml(sts_xml, "us-east-1").unwrap();
    assert_eq!(s3_creds.access_key, "ASIA123");
    assert_eq!(s3_creds.session_token.as_deref(), Some("tok789"));

    let hdrs = sign_aws_request(
        &S3Auth { access_key: "AKIA".into(), secret_key: "SEC".into(), session_token: None, region: "us-east-1".into() },
        "s3",
        "GET",
        "b.s3.us-east-1.amazonaws.com",
        "/",
        "list-type=2",
    );
    assert!(hdrs.iter().any(|(k, v)| k == "Authorization" && v.starts_with("AWS4-HMAC-SHA256")));

    let list_xml = r#"<ListBucketResult><Contents><Key>a/</Key></Contents><Contents><Key>a/inv.xlsx</Key><ETag>"e1"</ETag></Contents><NextContinuationToken>t2</NextContinuationToken></ListBucketResult>"#;
    let (objs, next) = parse_list_objects_xml(list_xml).unwrap();
    assert_eq!(objs.len(), 1);
    assert_eq!(objs[0].key, "a/inv.xlsx");
    assert_eq!(objs[0].etag, "e1");
    assert_eq!(next.as_deref(), Some("t2"));

    // 8. OneDrive & SharePoint URI guards + legacy .xls error message
    assert!(is_remote_uri("onedrive:///Finance/Q4"));
    assert!(is_remote_uri("sharepoint://sites/site123/Shared"));
    let od_err = resolve_remote_entries("onedrive:///Finance", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(od_err.to_string().contains("SHALE_ONEDRIVE_TOKEN"));
    let sp_err = resolve_remote_entries("sharepoint://sites/s1/Docs", dir.path(), &CloudAuth::default()).unwrap_err();
    assert!(sp_err.to_string().contains("SHALE_SHAREPOINT_TOKEN"));

    let bad_xls = dir.path().join("broken_old.xls");
    fs::write(&bad_xls, b"NOT_AN_OLE2_OR_BIFF_WORKBOOK").unwrap();
    let bad_srcs = discover_sources(bad_xls.to_str().unwrap()).unwrap();
    assert_eq!(bad_srcs.len(), 1);
    let xls_err = read_sheets(&bad_srcs[0]).unwrap_err();
    assert!(xls_err.to_string().contains("re-save as .xlsx or .csv"), "got: {xls_err}");
}
