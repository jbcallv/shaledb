# ShaleDB

Zero-ETL, cross-platform neuro-symbolic query engine in Rust for messy spreadsheets, PDFs, DOCX, PPTX, CSV, JSON, images, and live Postgres—powered by **ShaleQL**, verified Extraction IR plans, `redb` stat-first cataloging, compacted Apache Parquet caching, and Apache DataFusion.

## Supported Sources

- **Spreadsheets:** `.xlsx`, `.xls`, `.ods` (multi-header detection, metadata cell anchors, date-range splitting, subtotal skipping, conservation proofs)
- **Documents:** `.pdf` (2D `(x, y)` spatial table reconstruction via `lopdf` + page text), `.docx` (paragraphs + tables), `.pptx` (slides), `.txt`, `.md`, `.log`
- **Tabular / Semi-structured:** `.csv`, `.tsv`, `.json`, `.jsonl`
- **Images:** `.png`, `.jpg`, `.jpeg`, `.webp`, `.tiff`, `.bmp` (zero-cost dimensions + 64-bit `dHash` perceptual fingerprint; configurable OCR via `SHALE_OCR=auto|tesseract|vision|cmd:<bin>`)
- **Databases:** `postgres://user:pass@host:5432/db?table=...` or `?query=...` (pure-Rust `tokio-postgres`)

## Built-in Functions & Language Features

- **CTEs (`WITH ... AS (...)`)** for multi-format joins across heterogeneous messy sources
- **`FUZZY_MATCH(a, b, threshold)`** & **`SIMILARITY(a, b)`** (normalized Jaro-Winkler)
- **`HAMMING_DIST(dhash_a, dhash_b)`** (64-bit perceptual image similarity)
- **`SEMANTIC("...")`** (local TF-IDF + char-trigram similarity)

## Architecture

- `shale-types`: Core types, currency/date parsers, schemas, provenance, `STRICT` vs `SEMANTIC` modes.
- `shale-lang`: Lexer, parser, AST, CTE support, and planner for `ShaleQL`.
- `shale-connectors`: Stat-first source discovery (`glob`, `blake3`), 2D spatial PDF, DOCX/PPTX XML, Image `dHash`/OCR, and Postgres.
- `shale-synthesizer`: Declarative Extraction IR generator (offline structural + metadata anchor synthesizer, plus pluggable LLM trait).
- `shale-verifier`: Accuracy gate enforcing `TotalCheck` conservation proofs and `STRICT` type contracts.
- `shale-cache`: `redb` ACID stat-index + template registry + compacted Apache Parquet shadow cache.
- `shale-engine`: `rayon` parallel cold ingest + DataFusion vectorized execution + UDFs.
- `shale-cli`: `shale` binary (`query`, `inspect`, `verify`, `serve`, `mcp`).

## Quickstart

```zsh
cargo build --release
./target/release/shale inspect "./invoices/*.xlsx"
./target/release/shale query '
  WITH
    inv AS (FROM source("./test_data/invoice*.xlsx") WHERE details IS NOT NULL EXTRACT { bill_to: STRING, end_date: DATE, details: STRING?, amount: CURRENCY }),
    ts  AS (FROM source("./test_data/timesheet_*.xlsx") WHERE mon IS NOT NULL EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT })
  FROM inv
  JOIN ts ON inv.end_date = ts.week_ending
  EXTRACT { bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
  AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours BY inv.bill_to, ts.consultant_name
'
./target/release/shale serve --addr 127.0.0.1:8080
```
