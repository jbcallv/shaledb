# ShaleDB Human Guide

**ShaleDB** is a zero-ETL, cross-platform query engine written in Rust. It lets you query messy spreadsheets, PDFs, Word documents, PowerPoint decks, CSV/JSON files, images, and live Postgres tables directly at rest using **ShaleQL**—without building brittle ingestion pipelines first.

---

## 1. How It Works

Instead of running an LLM over every row (slow, expensive, hallucination-prone), ShaleDB separates **structure discovery** from **execution**:

1. **Stat-First Catalog (`redb`):** Unchanged files are verified by `(size_bytes, mtime_nanos)` in microseconds—zero bytes read, zero re-hashing.
2. **Structural Synthesis (`ExtractionPlan` IR):** For each unique layout template, ShaleDB detects the true header row (skipping banners), maps requested `EXTRACT { ... }` columns by normalized token + data-type validation, captures sheet-level metadata anchors (`Week Ending:`, `BILL TO`, `DATES: start - end`), and locates summary/total rows.
3. **Verification Gate (`MODE STRICT`):** Parses every cell deterministically and runs conservation proofs (`TotalCheck`) verifying `SUM(line_items) == TOTAL` cell to within `$0.01`. Any type or math mismatch fails loudly with exact `file [sheet R{row}:C{col}]` coordinates.
4. **Compacted Parquet + DataFusion:** Verified batches are written into a consolidated Apache Parquet cache and queried at sub-2ms speed by Apache DataFusion.

---

## 2. Supported Sources

| Format | Extensions / URI | Notes |
| :--- | :--- | :--- |
| **Spreadsheets** | `.xlsx`, `.xls`, `.ods` | Multi-sheet, offset headers, merged/adjacent metadata cells, date-range splitting, subtotal skipping |
| **PDF** | `.pdf` | 2D `(x, y)` spatial table reconstruction (`pdf_table_p{n}`) + `(page, line, text)` stream |
| **Documents** | `.docx`, `.pptx`, `.txt`, `.md`, `.log` | `.docx` paragraphs + tables; `.pptx` `(slide, line, text)` |
| **Tabular** | `.csv`, `.tsv`, `.json`, `.jsonl` | Flexible ragged rows, nested JSON object/JSONL key flattening |
| **Images** | `.png`, `.jpg`, `.jpeg`, `.webp`, `.tiff`, `.bmp` | Zero-cost `file, width, height, dhash, text` (`dhash` = 64-bit perceptual hash); OCR via `SHALE_OCR` |
| **Postgres** | `postgres://user:pass@host:5432/db?table=...` or `?query=...` | Live federation via pure-Rust `tokio-postgres` |

---

## 3. ShaleQL Syntax

```sql
[WITH <cte_name> AS ( <subquery> ), ...]
FROM source("<dir_glob_or_uri>") [AS <alias>] | <cte_name> [AS <alias>]
[JOIN source("<glob_or_postgres_uri>") | <cte_name> [AS <alias>] ON <condition>]
[MODE STRICT | SEMANTIC | QUARANTINE]
[WHERE <sql_predicate_and_or_SEMANTIC(...)>]
EXTRACT * | {
  col_name: STRING | INT | FLOAT | CURRENCY | DATE | BOOL [?] [FROM "<raw_header>"],
  ...
}
[AGGREGATE <SUM|COUNT|AVG|MIN|MAX>(<expr>) [AS <alias>], ... [BY <col>, ...]]
[HAVING <predicate>]
[ORDER BY <col> [ASC | DESC], ...]
[LIMIT <n>]
[WITH PROVENANCE]
[INTO <postgres|parquet|csv>("<uri_or_path>", [table = "<name>",] [mode = "replace|append|sync"]) [VALUES (<col1>, ...)]]
```

* Append `?` to any type (e.g., `details: STRING?`) to allow nulls.
* **`INTO ... [VALUES (...)]:`** Materialize verified results directly into PostgreSQL (`COPY ... FROM STDIN`), Parquet, or CSV. Use `VALUES (...)` to extract extra columns for `WHERE` or `TotalCheck` proofs while writing only the selected columns. `mode = "sync"` skips rewrites whenever the verified output signature matches `.shale_cache/catalog.redb`.
* **Built-in DataFusion UDFs:**
  * `FUZZY_MATCH(a, b, threshold)` — boolean (`0.0..1.0` Jaro-Winkler on normalized strings)
  * `SIMILARITY(a, b)` — float (`0.0..1.0`)
  * `HAMMING_DIST(dhash_a, dhash_b)` — integer bit distance for near-duplicate images
  * `CONTAINS(haystack, needle)`, `LOWER(...)`, `STRPOS(...)`, and standard DataFusion SQL functions

### Metadata Anchors & Date-Range Splitting
If an `EXTRACT` field isn't in the table header row, ShaleDB checks rows above the header for:
* Inline `Key: Value` (`Consultant Name: Jane Doe`)
* Adjacent cells (`Week Ending:` → `11/27/2026` to the right)
* Vertical label-above-value (`BILL TO` → `Northwind Logistics` directly below)
* Date ranges (`DATES: 11/23/2026 - 12/18/2026`) split automatically when requesting `start_date: DATE` / `end_date: DATE` (`from`/`begin`, `thru`/`through`).

---

## 4. CLI, HTTP Server & MCP

```zsh
# Build optimized release binary
cargo build --release --bin shale

# Inspect raw sheets, top rows, and template fingerprints
./target/release/shale inspect "./data/*.xlsx"

# Cluster any directory or glob by template signature and inferred columns
./target/release/shale schemas "./data" --format table

# Verify schema extraction + conservation proofs without running a full query
./target/release/shale verify "./data/*.xlsx" --schema "vendor:STRING,amount:CURRENCY"

# Run a query (inline or .shql file; format: table | json | csv)
./target/release/shale query 'FROM source("./data/*.xlsx") EXTRACT { vendor: STRING, amount: CURRENCY }' --format json
./target/release/shale run examples/reconcile_invoices.shql --format table

# Start persistent HTTP JSON server (GET /health, /connectors, POST /schemas, /inspect, /verify, /query)
./target/release/shale serve --addr 127.0.0.1:8080

# Start stdio MCP server for AI agents (exposes `shale_query`)
./target/release/shale mcp
```

### Editor Syntax Highlighting (`.shql`)
Enable highlighting for `.shql` files in VS Code, Cursor, or Windsurf in one step:

```zsh
ln -s "$PWD/editors/vscode-shaleql" ~/.vscode/extensions/shaleql   # VS Code
ln -s "$PWD/editors/vscode-shaleql" ~/.cursor/extensions/shaleql   # Cursor
```
Or build a `.vsix` package with `cd editors/vscode-shaleql && npx @vscode/vsce package`.

### Environment Configuration
* `SHALE_OCR`: `auto` (default), `tesseract`, `vision`, `cmd:<binary>`, or `none`
* `SHALE_LLM_KEY`, `SHALE_LLM_URL`, `SHALE_LLM_MODEL`: Optional OpenAI-compatible endpoint for `LlmSynthesizer` or `vision` OCR.
