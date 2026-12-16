# ShaleDB

Zero-ETL, neuro-symbolic query engine in Rust for messy spreadsheets, PDFs, DOCX, CSV, JSON, and images—powered by **ShaleQL**, verified Extraction IR plans, Apache Arrow/Parquet caching, and Apache DataFusion.

## Supported Formats

- **Spreadsheets:** `.xlsx`, `.xls`, `.ods` (multi-header detection, metadata cell anchors, subtotal skipping, conservation proofs)
- **Documents:** `.pdf` (per-page text extraction), `.docx` (paragraphs + tables), `.txt`, `.md`, `.log`
- **Tabular / Semi-structured:** `.csv`, `.tsv`, `.json`, `.jsonl`
- **Images:** `.png`, `.jpg`, `.jpeg`, `.webp`, `.tiff` (via local `tesseract` or `SHALE_LLM_KEY` vision endpoint)

## Architecture

- `shale-types`: Core data types, currency/date parsers, schemas, provenance, `STRICT` vs `SEMANTIC` modes.
- `shale-lang`: Lexer, parser, AST, and logical planner for `ShaleQL`.
- `shale-connectors`: Zero-ETL source discovery (`glob`, `blake3`) and layout extraction (`calamine`, `pdf-extract`, `zip`/`quick-xml`, `csv`, `serde_json`).
- `shale-synthesizer`: Safe declarative Extraction IR generator (offline structural + metadata anchor synthesizer, plus pluggable LLM trait).
- `shale-verifier`: Accuracy gate enforcing `TotalCheck` conservation proofs and `STRICT` type contracts.
- `shale-cache`: Content-addressed template registry + Apache Parquet columnar shadow cache.
- `shale-engine`: Vectorized query execution via Apache Arrow + DataFusion.
- `shale-cli`: `shale` binary (`query`, `inspect`, `verify`, `mcp`).

## Quickstart

```zsh
cargo build --release
./target/release/shale inspect "./invoices/*.xlsx"
./target/release/shale verify "./invoices/*.xlsx" --schema "vendor:STRING,amount_due:CURRENCY"
./target/release/shale query '
  FROM source("./invoices/*.xlsx") AS inv
  MODE STRICT
  EXTRACT { vendor: STRING, amount_due: CURRENCY }
  AGGREGATE SUM(inv.amount_due) AS total BY inv.vendor
  ORDER BY total DESC
'
```
