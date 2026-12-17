---
title: Connectors and storage
slug: connectors
section: Connectors and storage
order: 4
description: Query local spreadsheets, PDFs, DOCX, PPTX, images, Google Drive, Dropbox, HTTP, and Postgres.
---

# Connectors and storage

ShaleDB discovers and reads sources natively without upfront ETL.

## Local files, directories and globs

Pass either a bare directory path (recursively walks all subfolders) or any standard filesystem glob inside `source("...")`:

```sql
FROM source("./finance")
FROM source("./finance/**/*.xlsx")
FROM source("./exports/*.csv")
FROM source("./logs/*.jsonl")
```

Supported formats: `.xlsx`, `.xls` (including HTML-disguised `.xls` exports), `.ods`, `.csv`, `.tsv`, `.json`, `.jsonl`, `.pdf`, `.docx`, `.pptx`, `.txt`, `.md`, `.log`, `.png`, `.jpg`, `.jpeg`, `.webp`, `.tiff`, `.bmp`.

## PDFs, Word and PowerPoint

* **`.pdf`:** Extracts both a clean `(page: INT, line: INT, text: STRING)` sheet via `pdf-extract` and 2D `(x, y)` coordinate-clustered tables (`pdf_table_p{n}`) via `lopdf` (automatically filtering unmapped CID glyph streams).
* **`.docx`:** Extracts paragraphs (`document`: `line, text`) and every Word `<w:tbl>` (`table_1`, `table_2`, ...).
* **`.pptx`:** Extracts slide text (`slides`: `slide, line, text`).

## Images, screenshots and receipts

Every image decodes in pure Rust via `image` into a queryable table with zero external dependencies:

```sql
FROM source("./receipts/*.jpg") AS img
WHERE HAMMING_DIST(img.dhash, "00000c0c0e0c0800") <= 10
EXTRACT { file: STRING, width: INT, height: INT, dhash: STRING, text: STRING? }
ORDER BY img.file ASC
```

If `tesseract` is on `PATH` or `SHALE_OCR=vision` with `SHALE_LLM_KEY` is set, the `text` column automatically populates with OCR output.

## Cloud connectors (`gdrive://`, `dropbox://`, `s3://`, `gs://`, `onedrive://`, `sharepoint://`, `https://`)

Remote files sync incrementally into `.shale_cache/remote/` using `ETag` / `md5Checksum` / `content_hash`:

```sql
-- Google Drive folder or file ID (exports Google Sheets -> .xlsx, Docs -> .docx)
FROM source("gdrive://1A2B3C4D5E_FOLDER_ID")
EXTRACT { vendor: STRING, amount: CURRENCY }

-- SharePoint site document library or OneDrive path (SHALE_SHAREPOINT_TOKEN / SHALE_ONEDRIVE_TOKEN)
FROM source("sharepoint://sites/SITE_ID/Finance/2026")
EXTRACT { vendor: STRING, amount: CURRENCY }

FROM source("onedrive:///Finance/2026")
EXTRACT { vendor: STRING, amount: CURRENCY }

-- Dropbox path
FROM source("dropbox:///finance/2026")
EXTRACT { vendor: STRING, amount: CURRENCY }

-- Amazon S3 bucket/prefix (SigV4 + optional STS AssumeRole via Dashboard)
FROM source("s3://meridian-finance/invoices/2026")
EXTRACT { vendor: STRING, amount: CURRENCY }

-- Google Cloud Storage bucket/prefix
FROM source("gs://meridian-finance/invoices")
EXTRACT { vendor: STRING, amount: CURRENCY }

-- Direct HTTP/HTTPS or presigned URL
FROM source("https://example.com/q4_report.csv")
EXTRACT { region: STRING, revenue: CURRENCY }
```

## Live PostgreSQL federation

Query live PostgreSQL tables or custom SQL via pure-Rust `tokio-postgres` (`?table=...` or `?query=...`) and join them directly with local files:

```sql
WITH
  pg AS (
    FROM source("postgres://user:pass@localhost:5432/prod?table=vendors")
    EXTRACT { vendor_name: STRING, tier: STRING }
  ),
  inv AS (
    FROM source("./invoices/*.xlsx")
    WHERE details IS NOT NULL
    EXTRACT { bill_to: STRING, details: STRING?, amount: CURRENCY }
  )
FROM inv
JOIN pg ON FUZZY_MATCH(inv.bill_to, pg.vendor_name, 0.85)
AGGREGATE SUM(inv.amount) AS total_spend BY pg.vendor_name, pg.tier
```

## Destination sinks (`INTO postgres | parquet | csv`)

ShaleDB can also act as a zero-boilerplate ingestion compiler, streaming verified rows straight into PostgreSQL via `COPY ... FROM STDIN (FORMAT csv)` inside a transaction (`CREATE TABLE IF NOT EXISTS`), or atomically writing Apache Parquet and CSV:

```sql
FROM source("./invoices/*.xlsx")
MODE STRICT
WHERE details IS NOT NULL
EXTRACT { bill_to: STRING, end_date: DATE, details: STRING?, amount: CURRENCY }
INTO postgres("postgres://user:pass@localhost:5432/analytics", table = "invoices", mode = "sync")
VALUES (bill_to, end_date, amount);
```
