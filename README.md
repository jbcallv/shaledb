<p align="center">
  <a href="https://shaledb.com">
    <img src="docs/assets/shaledb-banner.png" alt="ShaleDB — Query the mess. Prove the numbers." width="100%" />
  </a>
</p>

<p align="center">
  <a href="https://shaledb.com">Website</a> ·
  <a href="https://dashboard.shaledb.com">Dashboard</a> ·
  <a href="https://docs.shaledb.com">Docs</a> ·
  <a href="media/demos">Demo Videos</a> ·
  <a href="https://eximotech.zohobookings.com/4939300000000042045">Book a call</a> ·
  <a href="AGENTS.md">Agent Spec</a>
</p>

<p align="center">
  <a href="https://pypi.org/project/shaledb/"><img src="https://img.shields.io/pypi/v/shaledb?style=flat&logo=pypi&logoColor=white&label=PyPI&color=F0A35E" alt="PyPI" /></a>
  <a href="https://github.com/jbcallv/shaledb/releases"><img src="https://img.shields.io/github/v/release/jbcallv/shaledb?style=flat&logo=github&label=Release&color=1f2937" alt="GitHub Release" /></a>
  <a href="https://github.com/jbcallv/shaledb/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/jbcallv/shaledb/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=white&label=CI" alt="CI Status" /></a>
  <a href="https://github.com/jbcallv/shaledb/pkgs/container/shaledb"><img src="https://img.shields.io/badge/docker-ghcr.io-1f2937?style=flat&logo=docker&logoColor=white" alt="Docker Image" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-2563EB?style=flat" alt="Apache-2.0 License" /></a>
</p>

---

# ShaleDB

**ShaleDB** is an open-source, zero-ETL query and verification engine written in Rust. Point it at messy spreadsheets, multi-page PDFs, Word docs, PowerPoint decks, CSV/JSON exports, scanned receipts, or live PostgreSQL tables and query them directly at rest with **ShaleQL** — or verify and stream clean rows straight into Postgres, Parquet, or CSV with **\$0 LLM cost**.

<p align="center">
  <a href="media/demos/exec_walkthrough_1080p.mp4">
    <img src="docs/assets/exec_walkthrough_poster.jpg" alt="Watch the 2-minute walkthrough: messy partner spreadsheets to a verified, cell-audited answer with no ETL" width="100%" />
  </a>
</p>

<p align="center"><sub>2-minute walkthrough: three partners' loss runs in different layouts, one query, the bad file quarantined, and every number traced to its source cell.</sub></p>

* **Layout discovery & auto-mapping** (`shale schemas`, `EXTRACT *`, orthogonal concept vectors, algebraic proofs). [Docs](https://docs.shaledb.com/docs/shaleql)
* **Mathematical verification** (`TotalCheck` proving `SUM(line_items) == TOTAL` to the cent + cell-level `_provenance`). [Docs](https://docs.shaledb.com/docs/shaleql)
* **Sub-2ms warm execution** (`redb` binary stat-index, Arrow IPC shards, compacted Parquet, DataFusion 56). [Docs](https://docs.shaledb.com/docs/introduction)
* **Direct Postgres & file sinks** (`INTO postgres | parquet | csv` with `VALUES (...)` projection and `sync` hashing). [Docs](https://docs.shaledb.com/docs/connectors)
* **Local-first HTTP API, Cloud Control Plane & MCP** (`shale serve`, `shale cloud --local`, `shale mcp`, Dashboard & Docs). [Docs](https://docs.shaledb.com/docs/api)

<p align="center">
  <a href="media/demos/clip2_quarantine_postgres_sync.mp4">
    <img src="docs/assets/demo.gif" alt="ShaleDB live demo — strict verification, quarantine isolation, and 2ms incremental sync" width="100%" />
  </a>
</p>

<p align="center">
  <sub>Full 1080p MP4s: <a href="media/demos/exec_walkthrough_1080p.mp4">Executive Walkthrough (2 min)</a> · <a href="media/demos/clip1_euses_809_files.mp4">809 Real Corporate Spreadsheets (14ms warm)</a> · <a href="media/demos/clip2_quarantine_postgres_sync.mp4">Quarantine + Incremental Sync (2ms)</a></sub>
</p>

### 60-Second Try

**Install** (`pip`, prebuilt [Release](https://github.com/jbcallv/shaledb/releases) binary, Docker, or `cargo build --release --bin shale`):

```zsh
pip install shaledb
```

**Query any messy folder** (`MODE QUARANTINE`, exact cell provenance, zero custom parsers):

```zsh
shale query 'FROM source("./invoices") MODE QUARANTINE EXTRACT { bill_to: STRING, amount: CURRENCY } WITH PROVENANCE'
```

**Result:**

```text
+-----------------------+----------+----------------------------------------------------------+
| bill_to               | amount   | _provenance                                              |
+-----------------------+----------+----------------------------------------------------------+
| Northwind Logistics   | 12500.00 | inv_q4.xlsx [Sheet1 R12:C4] · hash:a19f02 · TotalCheck   |
| Summit Freight LLC    |  4820.50 | oct_bill.pdf [p2 R4:C2]    · hash:8b3d11 · TotalCheck   |
+-----------------------+----------+----------------------------------------------------------+
[shale] files=24 cached=23 quarantined=1 (bad_scan.xlsx: TotalCheck 1420.00 != 1200.00) elapsed=9ms
```

Runs 100% locally or inside your VPC — read-only source access, zero data egress. See [Deployment & Security](docs/deployment-and-security.md).

---

## Try the demo app

[`demo/`](demo) is a small finance dashboard whose only database is a folder of messy spreadsheets: FastAPI on top of `shale serve`, every endpoint backed by a `.shql` file. Clone, `cd demo && ./run.sh`, drop your own files in `demo/data/inbox`.

## Architecture

ShaleDB separates **one-time structure planning** from **deterministic verification and vectorized execution** — compiling raw files into verified Apache Arrow/Parquet projections on demand:

<p align="center">
  <img src="docs/assets/shaledb-architecture.png" alt="ShaleDB Architecture" width="100%" />
</p>

| Crate | Role |
| :--- | :--- |
| `shale-types` | Core data types, currency/date parsers, `Schema`, `ExecutionMode`, `Provenance` |
| `shale-lang` | `ShaleQL` lexer, parser, CTE planner, `EXTRACT *`, `FROM` hints, `INTO` / `VALUES` |
| `shale-connectors` | Recursive dir & glob discovery, streaming `blake3`, `calamine`, `lopdf` 2D PDF, DOCX/PPTX, `dHash`/OCR, Cloud, Postgres `COPY` |
| `shale-synthesizer` | `ExtractionPlan` IR, concept-vector matcher, algebraic `TotalCheck` inference, `infer_sheet_schema` |
| `shale-verifier` | Deterministic `StrictType` + conservation proof gate (`Strict` / `Semantic` / `Quarantine`) |
| `shale-cache` | ACID `redb` catalog (`catalog.redb`), Arrow IPC delta shards, compacted Parquet, `sync` state signatures |
| `shale-engine` | `rayon` parallel ingest, DataFusion runtime, UDFs (`FUZZY_MATCH`, `HAMMING_DIST`, `SEMANTIC`), schema clustering, quarantine |
| `shale-cloud` | Control-plane API (`--local` `redb` or hosted Postgres), AES-256-GCM token vault, OAuth/S3 STS/GCS/Stripe, sync scheduler |
| `shale-cli` | Single native binary (`query`, `run`, `schemas`, `inspect`, `verify`, `serve`, `cloud`, `mcp`) |

---

## Demos

MP4 launch clips live in [`media/demos/`](media/demos) (ready to preview or share):

| Demo | Highlights | File |
| :--- | :--- | :--- |
| **809 Real Corporate `.xls` Files** | `shale schemas` clustering → `3,029 ms` cold → **`14 ms` warm** (`$0.00` LLM) | [Watch `clip1_euses_809_files.mp4`](media/demos/clip1_euses_809_files.mp4) |
| **Zero-LLM Mapping & Quarantine** | `MODE STRICT` catches `$8,799` delta → `MODE QUARANTINE` isolates bad file + **`2 ms` `sync`** | [Watch `clip2_quarantine_postgres_sync.mp4`](media/demos/clip2_quarantine_postgres_sync.mp4) |

---

## Execution Modes (`STRICT`, `SEMANTIC`, `QUARANTINE`)

| Mode | Missing / Unparseable Cells | Bad `TOTAL` Math | Unrelated Files in Folder | Best For |
| :--- | :--- | :--- | :--- | :--- |
| **`MODE STRICT`** *(Default)* | Fails query with `file [sheet R:C]` | Fails query loudly | Fails if schema doesn't match | Financial closes & books where any error must stop the run |
| **`MODE SEMANTIC`** | Coerces to `NULL` + logs warning | Enforces if total row present | Skips incompatible files quietly | Exploring chaotic folders (`EXTRACT *`, `SEMANTIC("...")`) |
| **`MODE QUARANTINE`** | Rejects bad file (strict per file) | Isolates bad file cleanly | Isolates in `quarantined` report | Production `INTO postgres(...)` syncs — bad uploads never block or pollute good rows |

---

## Quickstart

```zsh
git clone https://github.com/jbcallv/shaledb
cd shaledb
cargo build --release --bin shale
```

### 1. Discover Layouts Across Any Directory
Point `shale schemas` at a folder path directly — subdirectories walk recursively:

```zsh
./target/release/shale schemas "./invoices" --format table
```

### 2. Explore Unknown Files Without Guessing Columns (`EXTRACT *`)

```zsh
./target/release/shale query '
  FROM source("./invoices")
  MODE SEMANTIC
  EXTRACT *
  LIMIT 20
'
```

### 3. Strictly Verified Sync → PostgreSQL (`MODE QUARANTINE` + `INTO ... VALUES`)
Extract extra columns (`notes`, `amount`) for filtering and `TotalCheck` proofs, quarantine any broken spreadsheets, and sync only verified projections into Postgres:

```zsh
./target/release/shale query '
  FROM source("./invoices") AS inv
  MODE QUARANTINE
  WHERE inv.notes IS NOT NULL AND inv.amount > 0
  EXTRACT {
    bill_to: STRING,
    start_date: DATE,
    end_date: DATE,
    notes: STRING?,
    amount: CURRENCY
  }
  WITH PROVENANCE
  INTO postgres("postgres://user:pass@localhost:5432/analytics",
                table = "clean_invoices",
                mode = "sync")
  VALUES (bill_to, start_date, end_date, amount, _provenance)
'
```

### 4. Multi-Modal Joins Across Excel, PDFs, Images & Live Postgres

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

## Measured Performance

Benchmarked on Apple Silicon (`release` profile):

| Workload | Cold | Warm |
| :--- | :--- | :--- |
| **5,000-row messy `.xlsx` (`Criterion`)** | — | **`677 µs`** |
| **200 separate `.xlsx` files (`5,000` rows, `Criterion`)** | — | **`1.89 ms`** |
| **710 real corporate `.xls` files (`MODE SEMANTIC`)** | `784 ms` | **`9 ms`** |
| **626 receipt scans (`4961×7016` JPEG `dHash`)** | `1.69 s` | **`8 ms`** |

---

## Supported Sources, Sinks & UDFs

* **Files & Directories:** `.xlsx`, `.xls`, `.ods`, `.csv`, `.tsv`, `.json`, `.jsonl`, `.pdf` (`pdf-extract` + `lopdf` 2D tables), `.docx`, `.pptx`, `.txt`, `.md`, `.log`, `.png`, `.jpg`, `.webp`, `.tiff`, `.bmp`
* **Cloud & Databases:** `gdrive://`, `dropbox://`, `s3://` (SigV4 + STS `AssumeRole`), `gs://`, `https://`, `postgres://` (federation read + transactional `COPY ... FROM STDIN` write sink)
* **Sinks:** `INTO postgres(...)`, `INTO parquet(...)`, `INTO csv(...)` supporting `replace`, `append`, and `blake3` `sync` modes + `VALUES (...)`
* **UDFs:** `FUZZY_MATCH(a, b, threshold)`, `SIMILARITY(a, b)`, `HAMMING_DIST(dhash_a, dhash_b)`, `SEMANTIC("...")`

---

## CLI, HTTP Server & Tests

```zsh
./target/release/shale run examples/reconcile_invoices.shql --format table   # Run any .shql file
./target/release/shale serve --addr 127.0.0.1:8080                          # HTTP JSON API (/health, /schemas, /inspect, /verify, /query)
./target/release/shale cloud --local --addr 127.0.0.1:8787                  # Local Dashboard API + auto-spawned engine (zero Postgres required)
./target/release/shale mcp                                                  # Stdio MCP server for AI agents

# VS Code / Cursor / Windsurf `.shql` syntax highlighting:
code --install-extension JosephCall.shaleql                          # VS Code Marketplace
ln -s "$PWD/editors/vscode-shaleql" ~/.vscode/extensions/shaleql      # Local symlink (VS Code)
ln -s "$PWD/editors/vscode-shaleql" ~/.cursor/extensions/shaleql      # Local symlink (Cursor)

# Or package a .vsix / publish to VS Code Marketplace:
npx @vscode/vsce package --out shaleql.vsix && code --install-extension shaleql.vsix

cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## License

Apache License 2.0 — see [LICENSE](LICENSE).
