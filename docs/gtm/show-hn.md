# Show HN Launch Kit

**Timing:** Tuesday – Thursday, 8:30–9:30 AM US Eastern. Stay on live to reply to every technical comment for the first 6 hours.

---

## Title Candidates (Pick Clean, Non-Hype)
1. `Show HN: ShaleDB – Query messy Excel, PDFs, and cloud folders directly in Rust`
2. `Show HN: ShaleDB – Zero-ETL query and verification engine for inconsistent spreadsheets`
3. `Show HN: Query folders of messy vendor spreadsheets directly without building custom parsers`

---

## First Comment (Post Immediately After Submitting)

Hey HN — I built ShaleDB (`https://github.com/jbcallv/shaledb`), an open-source query and verification engine written in Rust for querying messy vendor spreadsheets, multi-page PDFs, CSVs, and cloud folders directly without writing custom ingestion parsers.

**Why I built it:**
Teams don't want to replace Postgres or their warehouse. What kills engineering velocity is the backlog of one-off Python/Pandas parsers for partner loss runs, carrier invoices, rent rolls, and monthly portco packs where every sender renames columns or shifts header rows.

Instead of calling an LLM per file on every run, ShaleDB splits the problem into:
1. **Structural synthesis:** Concept-vector header matching + algebraic proof (`TotalCheck` — if column totals match a footer `Grand Total`, it proves the monetary column even under ambiguous headers).
2. **Deterministic execution & quarantine (`STRICT` / `SEMANTIC` / `QUARANTINE`):** Corrupt cells or mismatched `Subtotal`/`Grand Total` math fail with exact coordinates (`file.xlsx [Sheet1 R14:C3]`) or get quarantined instead of silently polluting Postgres.
3. **Cache + DataFusion 56:** Parsed sheets compile into `blake3`-keyed Arrow/Parquet shards backed by `redb`.

**Numbers you can reproduce locally (`BENCH_FILES=1000 python3 benchmarks/run_benchmark.py`):**
On 1,000 multi-template `.xlsx` files across 5 vendor header layouts (10 injected corrupted totals):
- Schema discovery: `108.9 ms`
- Cold consolidation + `TotalCheck`: `258.5 ms` (`10 / 10` corrupted files quarantined)
- Warm median: `42.0 ms` (`$0.00` LLM token cost)

You can try it locally via `pip install shaledb` or `cargo build --release --bin shale`, or explore the live dataset demo at `https://demo.shaledb.com`. Happy to answer questions on the structural synthesizer, legacy `.xls` edge cases, or verification guarantees.

---

## Pre-Launch Checklist
- [ ] Prebuilt binaries live on GitHub Releases (`v0.1.0`) + `pip install shaledb` live on PyPI
- [ ] Benchmark numbers (`benchmarks/run_benchmark.py`) reproducible cleanly in 1 command
- [ ] `README.md` shows install line + query + result + GIF at the top
- [ ] Monitor GitHub Issues every few hours and reply within 1 day during CTO diligence
