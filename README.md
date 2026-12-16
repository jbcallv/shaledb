# ShaleDB

**Zero-ETL, verifiable query engine in Rust for messy files and live databases.**

[Website](https://shaledb.com) · [Docs](https://docs.shaledb.com) · [Book a call](https://eximotech.zohobookings.com/4939300000000042045)

Query unnormalized spreadsheets, multi-page PDFs, Word documents, PowerPoint decks, CSV/JSON exports, scanned images, and PostgreSQL tables directly at rest using **ShaleQL** — or project and stream verified outputs straight into PostgreSQL, Parquet, and CSV without building brittle ingestion scripts.

* **Zero LLM API cost:** Deterministic structural synthesis, orthogonal concept-vector header matching, algebraic `TotalCheck` proofs, and perceptual image hashing run locally in Rust.
* **Sub-2ms warm latency:** Stat-first `redb` catalog (`56`-byte binary entries), per-file Arrow IPC shards, compacted Parquet, and Apache DataFusion vectorized execution.
* **Deterministic accuracy gates:** `MODE STRICT` and `MODE QUARANTINE` prove cell types and `SUM(line_items) == TOTAL` math before a single row reaches downstream tables.

---

## Architecture

```text
  Raw Files / Folders / Cloud / Postgres
     │  (local dir, ** glob, gdrive://, dropbox://, https://, postgres://)
     ▼
  shale-connectors       Stat-first metadata (size, mtime, streaming blake3) + format decoders
     │                   calamine (.xlsx/.xls/.ods), lopdf 2D PDF, DOCX/PPTX XML, image dHash
     ▼
  shale-synthesizer      Declarative ExtractionPlan IR (once per unique layout template)
     │                   Header detection · concept vectors · algebraic TotalCheck · EXTRACT *
     ▼
  shale-verifier         Row & conservation proof gate (Strict | Semantic | Quarantine)
     │                   Enforces strict types + |SUM(col) - TOTAL| <= $0.01 + cell provenance
     ▼
  shale-cache            ACID redb index + Arrow IPC delta shards + compacted Parquet + sink sigs
     │
     ▼
  shale-engine           Apache DataFusion 56 SQL + UDFs (FUZZY_MATCH, HAMMING_DIST, SEMANTIC)
     │
     └──► Outputs        CLI (table / json / csv) · HTTP API · MCP · INTO postgres | parquet | csv
```

---

## Why Not DuckDB or an LLM Wrapper?

| Dimension | Traditional ETL / DuckDB | Pure LLM Wrappers | **ShaleDB** |
| :--- | :--- | :--- | :--- |
| **Messy banners, offset headers, merged metadata cells** | Breaks or needs custom scripts | Slow, expensive per row | Synthesizes reusable `ExtractionPlan` IR once per template |
| **Numeric & math correctness** | Assumes clean columns | Hallucinates arithmetic | Enforces `StrictType` + `TotalCheck` (`SUM == TOTAL`) proofs |
| **Header mismatch & unknown layouts** | Fails unless exact match | Pays tokens on every call | `$0` concept-vector + algebraic mapping, `EXTRACT *`, `shale schemas` |
| **Drifted / corrupted incoming files** | Crashes pipeline or silent nulls | Undetectable silent errors | `MODE QUARANTINE` isolates bad files with exact coordinates |
| **Cost per million files** | Pipeline engineering time | Token cost scales linearly | `$0` external API cost, single native Rust binary |

---

## Quickstart

```zsh
git clone https://github.com/jbcallv/shaledb
cd shaledb
cargo build --release --bin shale
```

### 1. Discover Layouts Across Any Unseen Directory
Pass a directory path directly (ShaleDB walks subdirectories recursively) to cluster files by template layout:

```zsh
./target/release/shale schemas "./invoices" --format table
```

### 2. Schema-Less Exploration (`EXTRACT *`)
Inspect unfamiliar folders without guessing column names upfront:

```zsh
./target/release/shale query '
  FROM source("./invoices")
  MODE SEMANTIC
  EXTRACT *
  LIMIT 20
'
```

### 3. Strictly Verified Multi-File Reconciliation → Postgres Sink (`INTO ... VALUES`)
Extract extra columns (`notes`, `amount`) for filtering and `TotalCheck` math verification, keep only the columns you want in PostgreSQL, and skip unchanged re-runs automatically with `mode = "sync"`:

```zsh
./target/release/shale query '
  FROM source("./invoices") AS inv
  MODE STRICT
  WHERE inv.notes IS NOT NULL AND inv.amount > 0
  EXTRACT {
    bill_to: STRING,
    start_date: DATE,
    end_date: DATE,
    notes: STRING?,
    amount: CURRENCY
  }
  WITH PROVENANCE
  INTO postgres("postgres://user:pass@localhost:5432/analytics", table = "clean_invoices", mode = "sync")
  VALUES (bill_to, start_date, end_date, amount, _provenance)
'
```

### 4. Multi-Modal Joins Across Excel, PDFs, Images, and Live Postgres

```zsh
./target/release/shale query '
  WITH
    inv AS (
      FROM source("./invoices/*.xlsx")
      MODE STRICT
      WHERE details IS NOT NULL
      EXTRACT { bill_to: STRING, end_date: DATE, details: STRING?, amount: CURRENCY }
    ),
    ts AS (
      FROM source("./timesheets/*.xlsx")
      MODE STRICT
      WHERE mon IS NOT NULL
      EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }
    ),
    contracts AS (
      FROM source("./contracts/*.pdf")
      EXTRACT { page: INT, line: INT, text: STRING }
    )
  FROM inv
  JOIN ts        ON inv.end_date = ts.week_ending
  JOIN contracts ON CONTAINS(LOWER(contracts.text), LOWER(inv.bill_to))
  EXTRACT { bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
  AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours
    BY inv.bill_to, ts.consultant_name
'
```

---

## Supported Sources & Sinks

| Source / Sink | Extensions / URI | Capabilities |
| :--- | :--- | :--- |
| **Directories & Globs** | `./dir`, `./dir/**/*.xlsx` | Bare directory recursive walk (ignores `.git`/`.shale_cache`) & glob matching |
| **Spreadsheets** | `.xlsx`, `.xls`, `.ods` | Multi-sheet, offset headers, `Key: Value` / adjacent / vertical anchors, date-range splitting, `TotalCheck` |
| **PDFs & Office Docs** | `.pdf`, `.docx`, `.pptx`, `.txt`, `.md`, `.log` | 2D `(x, y)` coordinate PDF table reconstruction (`pdf_table_p{n}`), page/slide streams, Word `<w:tbl>` |
| **Tabular & Semi-Structured** | `.csv`, `.tsv`, `.json`, `.jsonl` | Flexible ragged rows, nested object key flattening |
| **Images** | `.png`, `.jpg`, `.jpeg`, `.webp`, `.tiff`, `.bmp` | Zero-cost `width`, `height`, 64-bit perceptual `dHash` (`HAMMING_DIST`), optional `SHALE_OCR` |
| **Cloud Storage** | `gdrive://`, `dropbox://`, `https://` | Incremental `ETag` / `md5Checksum` sync into `.shale_cache/remote/` |
| **PostgreSQL (Read & Write)** | `postgres://user:pass@host:5432/db` | Federation read (`?table=` / `?query=`) + transactional `COPY ... FROM STDIN (FORMAT csv)` write sink |
| **File Sinks** | `INTO parquet(...)`, `INTO csv(...)` | Atomic `replace`, `append`, and `blake3` Arrow IPC `sync` modes with `VALUES (...)` projection |

---

## Execution Modes & Built-in UDFs

* **`MODE STRICT`** *(Default)* — Fails fast on type violations (`file [sheet R{row}:C{col}]`) and `TotalCheck` mismatches (`|SUM(col) - TOTAL| > $0.01`).
* **`MODE SEMANTIC`** — Evaluates `SEMANTIC("...")` filters and skips incompatible file templates in heterogeneous lakes.
* **`MODE QUARANTINE`** — Enforces full `STRICT` verification per file while isolating drifted/corrupted files in `quarantined` instead of halting pipelines or writing dirty rows.

**Built-in DataFusion UDFs:**
* `FUZZY_MATCH(a, b, threshold)` — normalized Jaro-Winkler boolean match (`0.0..1.0`)
* `SIMILARITY(a, b)` — normalized Jaro-Winkler score
* `HAMMING_DIST(dhash_a, dhash_b)` — bitwise perceptual distance between 64-bit hex `dHash`es
* `SEMANTIC("natural language query")` — local token + character-trigram similarity

---

## CLI, HTTP Server & MCP

```zsh
# Discover template clusters and inferred schemas across any directory
./target/release/shale schemas "./data" --format table

# Inspect raw top rows and sheet fingerprints
./target/release/shale inspect "./data/*.xlsx"

# Run strict extraction & TotalCheck verification without running a full query
./target/release/shale verify "./data/*.xlsx" --schema "vendor:STRING,amount:CURRENCY"

# Run HTTP JSON API server (/health, /connectors, /schemas, /inspect, /verify, /query)
./target/release/shale serve --addr 127.0.0.1:8080

# Run stdio MCP server for AI coding agents (exposes `shale_query`)
./target/release/shale mcp
```

Environment variables: `SHALE_OCR` (`auto`, `tesseract`, `vision`, `cmd:<bin>`, `none`), `SHALE_GDRIVE_TOKEN`, `SHALE_DROPBOX_TOKEN`, and optional `SHALE_LLM_KEY` / `SHALE_LLM_URL` / `SHALE_LLM_MODEL`.

---

## Measured Performance

Benchmarked on Apple Silicon (`release` profile):

| Workload | Cold | Warm |
| :--- | :--- | :--- |
| **5,000-row messy `.xlsx` (`Criterion`)** | — | **`677 µs`** |
| **200 separate `.xlsx` files (`5,000` rows, `Criterion`)** | — | **`1.89 ms`** |
| **710 real EUSES corporate `.xls` files (`MODE SEMANTIC`)** | `784 ms` | **`9 ms`** |
| **626 SROIE receipt scans (`4961×7016` JPEG `dHash`)** | `1.69 s` | **`8 ms`** |

---

## Workspace & Apps

```text
shaledb/
├── crates/
│   ├── shale-types        Core values, currency/date parsers, Schema, ExecutionMode, Provenance
│   ├── shale-lang         ShaleQL lexer, parser, CTE planner, INTO / VALUES syntax
│   ├── shale-connectors   Local dir/glob, blake3, calamine, lopdf 2D, DOCX/PPTX, image dHash/OCR, cloud, Postgres
│   ├── shale-synthesizer  Structural IR planner, concept-vector matcher, algebraic TotalCheck, infer_sheet_schema
│   ├── shale-verifier     Strict type & conservation verification gate
│   ├── shale-cache        redb stat/plan/sink store + Arrow IPC shards + Parquet streaming
│   ├── shale-engine       rayon cold ingest, DataFusion runtime, schema clustering, quarantine, sinks
│   └── shale-cli          CLI, HTTP server, and stdio MCP server
├── studio/                SvelteKit Financial Dashboard + SQL Query Studio
├── docs-site/             SvelteKit docs site for docs.shaledb.com, rendered from docs-site/src/content/*.md
├── landing-page/          SvelteKit marketing site for shaledb.com (Netlify base dir: landing-page)
└── docs/                  Markdown human reference (docs/GUIDE.md) & agent spec (AGENTS.md)
```

### Verification

```zsh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## License

ShaleDB is open source under the [Apache License 2.0](LICENSE). You can use, modify and distribute it, including commercially, as long as you keep the license and copyright notices.
