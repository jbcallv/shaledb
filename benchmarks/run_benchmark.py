from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples/industries"))
from xlsx_util import write_xlsx  # noqa: E402

BIN = Path(os.environ.get("SHALE_BIN") or (ROOT / "target/release/shale"))

TEMPLATES = [
    ("Vendor Name", "Due Date", "Amount"),
    ("Supplier", "Period End", "Total Charge"),
    ("Payee", "Invoice Date", "Net Amount"),
    ("Carrier", "Bill Date", "Billed Amount"),
    ("Company", "Statement Date", "Amount Due"),
]


def build_corpus(src_dir: Path, total_files: int = 250, bad_files: int = 5) -> None:
    for i in range(total_files):
        h_vendor, h_date, h_amt = TEMPLATES[i % len(TEMPLATES)]
        corrupt = i < bad_files
        line1 = 100.0 + (i % 50)
        line2 = 250.5 + (i % 25)
        expected_total = (line1 + line2) + (500.0 if corrupt else 0.0)
        rows = [
            [f"MONTHLY STATEMENT — BATCH #{i:04d}"],
            [],
            [None, h_vendor, h_date, h_amt],
            [None, f"Partner {i % 12:02d}", f"2026-11-{(i % 28) + 1:02d}", f"${line1:,.2f}"],
            [None, "Subtotal", None, f"${line1:,.2f}"],
            [None, f"Partner {(i + 1) % 12:02d}", f"2026-11-{(i % 28) + 1:02d}", f"${line2:,.2f}"],
            [None, "Grand Total", None, f"${expected_total:,.2f}"],
        ]
        write_xlsx(src_dir / f"vendor_{i:04d}.xlsx", [("Sheet1", rows)])


def run_cmd(args: list[str]) -> tuple[float, str, str]:
    t0 = time.perf_counter()
    res = subprocess.run([str(BIN), *args], capture_output=True, text=True, check=True)
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    return elapsed_ms, res.stdout, res.stderr


def main() -> None:
    if not BIN.is_file():
        raise SystemExit(f"Release binary missing at {BIN}; run `cargo build --release --bin shale` first.")

    total_files = int(os.environ.get("BENCH_FILES", "250"))
    bad_files = int(os.environ.get("BENCH_BAD", "5"))

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        src = root / "corpus"
        cache = root / "cache"
        build_corpus(src, total_files=total_files, bad_files=bad_files)

        schema_ms, schema_out, _ = run_cmd(["--cache-dir", str(cache), "schemas", str(src), "--format", "json"])
        clusters = json.loads(schema_out)

        query = (
            f'FROM source("{src}") '
            "MODE QUARANTINE "
            "EXTRACT { vendor: STRING, due_date: DATE, amount: CURRENCY } "
            "AGGREGATE SUM(amount) AS total_spend, COUNT(vendor) AS line_items BY vendor"
        )
        cold_ms, cold_out, cold_err = run_cmd(["--cache-dir", str(cache), "query", query, "--format", "json"])
        cold_rows = json.loads(cold_out)

        warm_runs: list[float] = []
        for _ in range(5):
            ms, _, _ = run_cmd(["--cache-dir", str(cache), "query", query, "--format", "json"])
            warm_runs.append(ms)

        summary = {
            "files_total": total_files,
            "layout_variants": len(TEMPLATES),
            "clusters_discovered": len(clusters),
            "injected_corrupt_files": bad_files,
            "quarantined_caught": cold_err.count("[quarantine]"),
            "schema_discovery_ms": round(schema_ms, 1),
            "cold_query_ms": round(cold_ms, 1),
            "warm_median_ms": round(statistics.median(warm_runs), 1),
            "warm_min_ms": round(min(warm_runs), 1),
            "warm_runs_ms": [round(x, 1) for x in warm_runs],
            "aggregated_groups": len(cold_rows),
            "llm_cost_usd": 0.0,
        }
        out_path = ROOT / "benchmarks/latest_results.json"
        out_path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
