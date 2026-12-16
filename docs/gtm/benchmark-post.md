# Custom Parsers vs. LLM File Readers vs. ShaleDB: Time to First Answer, Accuracy & Cost

Companies don’t suffer from a lack of warehouses. They suffer from a backlog of inconsistent spreadsheets and PDFs — partner loss runs, carrier invoices, rent rolls, portco reporting packs — that require a new custom parser for every vendor format.

We benchmarked **ShaleDB** (`v0.1.0`) end-to-end on a **1,000-workbook messy vendor corpus** across **5 distinct header layouts** (with offset title rows, renamed headers like `Vendor Name` / `Supplier` / `Payee` / `Carrier` / `Company`, currency strings, interleaved `Subtotal` noise, and **10 corrupted `Grand Total` files**), comparing the engineering and operational trade-offs against building custom Python/ETL parsers or calling an LLM per document.

> **Reproduce locally on your machine in under 10 seconds:**
> ```zsh
> cargo build --release --bin shale
> BENCH_FILES=1000 BENCH_BAD=10 python3 benchmarks/run_benchmark.py
> ```

---

## 1. Measured Results (1,000 Messy `.xlsx` Files, Apple Silicon)

Source run recorded in [`benchmarks/latest_results.json`](../../benchmarks/latest_results.json):

| Metric | Measured Result |
| :--- | :--- |
| Corpus Size | **1,000 `.xlsx` workbooks** (5 vendor header templates) |
| Schema Discovery (`shale schemas`) | **108.9 ms** |
| First Query Cold (`MODE QUARANTINE` + `TotalCheck`) | **258.5 ms** |
| Warm Query Median (process wall-clock, 5 runs) | **42.0 ms** (min **39.8 ms**) |
| Corrupted Totals Isolated (`10 / 10` bad `Grand Total` rows) | **10 / 10 caught (100%)** |
| Runtime LLM API Calls & Token Cost | **$0.00** |

---

## 2. Architecture Comparison: How Teams Solve This Today

| Approach | Time to First Answer | Accuracy on Bad Math / Format Drift | Marginal Runtime Cost | Security Review |
| :--- | :--- | :--- | :--- | :--- |
| **Custom Parsers / ETL** | Weeks of engineering + ongoing maintenance every time a vendor renames a column | Breaks silently when rows shift unless every partner gets bespoke validation tests | Engineer hours per new template | Stays in-house |
| **LLM Document Readers** | Fast to prototype (`hours`), slow per run (`seconds × files`) | Probabilistic — LLMs hallucinate decimals or silently miss an out-of-balance `Subtotal`/`Grand Total` | Linear API token spend on every ingest + re-run | Requires uploading sensitive financials to third-party APIs |
| **ShaleDB** | **Under 5 minutes** (`258.5 ms` cold / `42.0 ms` warm on 1,000 files) | **Mathematical proof (`TotalCheck`)**: rejects bad math to exact `file [sheet R:C]` or isolates in `quarantined` | **$0.00** (compiles to Rust + Arrow/Parquet cache) | Single static binary inside your VPC; read-only source access |

---

## 3. Why CFOs, COOs, and CTOs Adopt ShaleDB

1. **Zero migration risk:** ShaleDB replaces the custom ingestion/parser backlog — **not** your existing Postgres warehouse or BI stack (`INTO postgres(...)`).
2. **Audit-grade `_provenance`:** Every extracted number carries its exact origin file, tab, cell coordinate, and `blake3` hash so auditors verify reconciliations in seconds.
3. **Quarantine instead of silent corruption:** Under `MODE QUARANTINE`, 990 valid spreadsheets stream cleanly while the 10 mismatched `Grand Total` files are flagged with exact dollar deltas.
