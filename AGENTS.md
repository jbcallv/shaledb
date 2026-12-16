# AGENTS.md — ShaleDB Complete Technical & Query Context

Attach this file to any AI chat/agent session that needs to understand, extend, or query **ShaleDB** (`/Users/jbcallv/Projects/shaledb`).

## 1. Project Overview
ShaleDB is a Rust workspace (edition 2024) implementing a zero-ETL, late-binding, neuro-symbolic query engine (`shale` CLI + library crates). It compiles raw files and databases into verified Apache Arrow/Parquet projections on demand and executes queries via Apache DataFusion 56.

## 2. Crate Dependency Graph & Responsibilities
```text
shale-cli (bin: `shale`: query | run | inspect | schemas | verify | serve | cloud | mcp)
 ├── shale-cloud (Dashboard control-plane API: OAuth, S3 STS, Stripe, redb local / Postgres hosted, scheduler)
 └── shale-engine (ShaleEngine, rayon cold ingest, DataFusion + UDFs, semantic scorer, --cloud-only isolation)
      ├── shale-lang (ShaleQL lexer, parser, AST, CTE planner)
      ├── shale-cache (redb stat-index catalog.redb + template plans + compacted Parquet)
      ├── shale-verifier (strict cell parsing + TotalCheck conservation proofs)
      │    └── shale-synthesizer (ExtractionPlan IR, StructuralSynthesizer, LlmSynthesizer)
      │         └── shale-connectors (glob, blake3, calamine, lopdf 2D, pdf-extract, docx, pptx, image dHash/OCR, GDrive/Dropbox/S3/GCS, tokio-postgres)
      └── shale-types (DataType, Value, Schema, ExecutionMode, Provenance, ShaleError)
```

### Key Symbols & Files
- `crates/shale-types/src/value.rs`: `DataType::{String, Int, Float, Currency, Date, Bool}`, `parse_value`, `parse_currency` (handles `$`, `€`, `£`, `¥`, `($1,234.50)` negatives, `%` -> decimal, multiple date formats -> `YYYY-MM-DD`).
- `crates/shale-lang/src/parser.rs` & `planner.rs`: `parse_query`, `plan_query`, `QueryAst`, `QueryPlan`, `SourceTarget::{Uri, Cte}`.
- `crates/shale-connectors/src/discover.rs`: `discover_entries` (stat metadata without reading bytes; recursively walks bare directory paths skipping `.git`/`.shale_cache`, or evaluates globs), `discover_sources`, `SourceFormat::{Xlsx, Csv, Json, Pdf, Docx, Pptx, Text, Image, Postgres}`.
- `crates/shale-connectors/src/pdf_spatial.rs`: `extract_spatial_tables` clusters `lopdf` `Tm`/`Td`/`Tj`/`TJ` spans by `(x, y)` into 2D `RawSheet` tables (`pdf_table_p{n}`).
- `crates/shale-connectors/src/document.rs`: `read_pdf`, `read_docx` (paragraphs + `<w:tbl>`), `read_pptx` (slides), `read_text`, `read_image` (64-bit `compute_dhash` + `SHALE_OCR` dispatch).
- `crates/shale-connectors/src/postgres.rs`: `parse_pg_uri`, `read_postgres_async` (`postgres://...?table=...` or `?query=...`), `write_postgres_csv` (`CREATE TABLE IF NOT EXISTS` + streaming `COPY ... FROM STDIN (FORMAT csv)`).
- `crates/shale-engine/src/sink.rs`: `project_batches`, `execute_sink` (`INTO postgres(...) | parquet(...) | csv(...) [VALUES (...)]`, `SinkMode::{Replace, Append, Sync}` tracked in `redb` `SINKS` table).
- `crates/shale-synthesizer/src/structural.rs` & `concepts.rs`: `StructuralSynthesizer` implements `Synthesizer::synthesize(&RawSheet, &Schema) -> Result<ExtractionPlan>`. Maps table columns via normalized token score + `$0` orthogonal concept-vector projection (`semantic_header_score`) + sample type check + algebraic `TotalCheck` disambiguation (`col_passes_total_check`), supports explicit `FROM "<header>"` hints (`source_hint`), falls back to metadata anchors (inline `Key: Value`, adjacent right cell, vertical cell below, and date-range splitting), and provides `infer_sheet_schema` for `EXTRACT *` and `shale schemas`.
- `crates/shale-verifier/src/executor.rs`: `verify_and_extract(&RawSheet, &ExtractionPlan, ExecutionMode)` skips blank/subtotal rows, enforces `STRICT` type/nullability errors with `R{row}:C{col}`, verifies `TotalCheck` (`|computed - expected| <= 0.01`), and emits `Provenance`.
- `crates/shale-cache/src/store.rs`: `ShaleCache` backed by `redb` (`catalog.redb`) + atomic Parquet compaction (`put_parquet_batches`).
- `crates/shale-engine/src/engine.rs`: `ShaleEngine::new(cache_dir)` & `execute(query).await`. Uses `rayon` parallel cold ingest + `Mutex` double-checked synthesis locking.
- `crates/shale-engine/src/udf.rs`: Registers `similarity(str, str) -> f64`, `fuzzy_match(str, str, f64) -> bool`, `hamming_dist(hex, hex) -> i64`.
- `crates/shale-engine/src/semantic.rs`: `filter_batches_semantically` using token + char-trigram similarity (`>= 0.16`).
- `crates/shale-cloud/`: Control-plane API matching `dashboard/BACKEND.md` (`shale cloud` CLI; `--local` embedded `redb` store or hosted Postgres + AES-256-GCM token vault, Google/GitHub/Magic-Link auth, Drive/Dropbox/GCS OAuth, S3 STS `AssumeRole`, Stripe billing, background sync/destination scheduler).
- `crates/shale-cli/src/server.rs` & `mcp.rs`: Per-workspace pooled HTTP engine (`GET /health`, `GET /connectors`, `POST /schemas`, `POST /inspect`, `POST /verify`, `POST /query`, `--cloud-only` tenant lock) and stdio JSON-RPC 2.0 MCP server (`shale_query`, `shale_schemas`, `shale_inspect`, `shale_verify`, `shale_connectors`).
- `editors/vscode-shaleql/`: TextMate `.shql` syntax highlighting extension (ready for `ln -s`, `.vsix` packaging, or `vsce publish`).
- `examples/`: Runnable `.shql` sample scripts (`shale run examples/reconcile_invoices.shql`).

## 3. Exact ShaleQL Grammar Rules (Important Constraints for Agents)
1. **CTEs:** Optional `WITH name AS (<subquery>), ...` at the top. A subquery can use `FROM source("...")` and must end with `EXTRACT { ... }` (plus optional `AGGREGATE`, `ORDER BY`, `LIMIT`).
2. **Main `FROM`:** Either `FROM source("<glob_or_pg_uri>") [AS alias]` or `FROM <cte_name> [AS alias]`.
3. **`EXTRACT *` & `EXTRACT { ... }`:** Required when `FROM` uses `source(...)`; optional when `FROM` references a CTE.
   - `EXTRACT *` auto-infers headers, types, and nullability per sheet template and aligns columns into a unified table across multi-template directories.
   - Explicit `EXTRACT { col: TYPE[?] [FROM "<raw_header>"], ... }` supports `STRING` (`TEXT`), `INT` (`INTEGER`), `FLOAT` (`NUMBER`), `CURRENCY` (`MONEY`), `DATE`, `BOOL` (`BOOLEAN`), `?` for nullable, and optional `FROM "<raw_header>"` pinning.
   - Modes: `MODE STRICT` (fail-fast), `MODE SEMANTIC` (or `MODE EXPLORE` alias: skip non-matching layouts), `MODE QUARANTINE` (strict per-file validation + isolate bad files in `QueryResult.quarantined` without failing good files).
4. **Automatic Sheet Schemas (for `JOIN source(...)` or direct queries):**
   - `.pdf`: `page: INT, line: INT, text: STRING` (plus any detected 2D `pdf_table_p{n}` sheets).
   - `.docx`: `line: INT, text: STRING` (`document`) + `table_{n}` sheets.
   - `.pptx`: `slide: INT, line: INT, text: STRING`.
   - `.png/.jpg/.webp/.tiff/.bmp`: `file: STRING, width: INT, height: INT, dhash: STRING, text: STRING?`.
   - `.txt/.md/.log`: `line: INT, text: STRING`.
5. **`WHERE` Splitting:** Clauses separated by ` AND ` are split into `SEMANTIC("...")` filters (evaluated before DataFusion aggregation) and SQL predicates (passed directly to DataFusion). Avoid `||` string concat in `WHERE`/`ON`; use `CONTAINS(...)`, `LOWER(...)`, `STRPOS(...)`, `FUZZY_MATCH(a, b, 0.85)`, `SIMILARITY(a, b)`, `HAMMING_DIST(a, b)`.
6. **`AGGREGATE`:** `AGGREGATE SUM(col) AS alias, COUNT(*) AS alias BY col1, col2` (supports `SUM`, `COUNT`, `AVG`, `MIN`, `MAX`).
7. **`INTO` Sinks:** Optional `INTO <postgres|parquet|csv>("<target>", [table = "<name>",] [mode = "replace|append|sync"]) [VALUES (col1, col2, ...)]`. `VALUES` projects & reorders columns right before sinking; `mode = "sync"` hashes the projected Arrow batches into `redb` and skips unchanged writes; `MODE STRICT` verification aborts BEFORE any sink file or table is touched.

## 4. Proven Query Recipes

### Multi-File Messy Excel with Metadata & Conservation Proofs
```sql
FROM source("./invoices/*.xlsx") AS inv
MODE STRICT
WHERE inv.details IS NOT NULL AND inv.amount > 0
EXTRACT { bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY }
AGGREGATE SUM(inv.amount) AS total_billed BY inv.bill_to, inv.start_date, inv.end_date
ORDER BY inv.start_date ASC
```

### Multi-Modal CTE Join (Excel + Timesheets + PDF + Fuzzy Match)
```sql
WITH
  inv AS (
    FROM source("./invoice*.xlsx")
    MODE STRICT
    WHERE details IS NOT NULL
    EXTRACT { bill_to: STRING, end_date: DATE, details: STRING?, amount: CURRENCY }
  ),
  ts AS (
    FROM source("./timesheet_*.xlsx")
    MODE STRICT
    WHERE mon IS NOT NULL
    EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }
  ),
  doc AS (
    FROM source("./resume.pdf")
    EXTRACT { page: INT, line: INT, text: STRING }
  )
FROM inv
JOIN ts  ON inv.end_date = ts.week_ending
JOIN doc ON CONTAINS(LOWER(doc.text), LOWER(inv.bill_to))
EXTRACT { bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours BY inv.bill_to, ts.consultant_name, doc.page
```

### Hybrid Live Postgres + Local Messy Files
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
AGGREGATE SUM(inv.amount) AS spend BY pg.vendor_name, pg.tier
```

### Image Perceptual Search / Deduplication
```sql
FROM source("./screenshots/*.png") AS img
EXTRACT { file: STRING, width: INT, height: INT, dhash: STRING, text: STRING? }
ORDER BY img.width DESC
```

## 5. Build, Test & Run Commands
```zsh
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
cargo bench -p shale-engine --bench engine_bench --offline
cargo build --release --bin shale
./target/release/shale serve --addr 127.0.0.1:8080
```
