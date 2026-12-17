---
title: Introduction
slug: introduction
section: Getting Started
order: 1
description: Zero-ETL Rust query and verification engine for spreadsheets, PDFs, receipts, and PostgreSQL.
---

# What is ShaleDB?

**ShaleDB** is a zero-ETL query engine written in Rust that queries spreadsheets, PDFs, Word documents, PowerPoint decks, CSV/JSON files, receipt scans, and live PostgreSQL tables directly at rest using **ShaleQL**.

Traditional databases require clean, normalized schemas upfront. LLM extraction pipelines charge per page and can misread arithmetic. ShaleDB separates **structure synthesis** from **verified execution**:

1. **Stat-First Catalog (`redb`):** Tracks `(size_bytes, mtime_nanos, ctime_nanos, blake3_hash)` in a compact 64-byte binary index so unchanged files read zero bytes on repeat queries.
2. **Declarative Extraction IR:** Synthesizes deterministic extraction plans (header detection, metadata cell anchors, date-range splitting, subtotal/tax classification) once per template layout.
3. **Fixed-Point Verification (`MODE STRICT`):** Runs cell type contracts and scaled integer `TotalCheck` conservation proofs (`SUM(line_items) == TOTAL` within `$0.005`).
4. **Sharded Arrow IPC + Compacted Parquet + DataFusion 56:** Cold ingest runs in parallel via `rayon`, caches per-file Arrow IPC shards for incremental delta updates, and compacts results into ZSTD-compressed Parquet for sub-2ms SQL execution.

## Measured Performance

| Workload | Cold | Warm |
| :--- | :--- | :--- |
| **5,000-row messy `.xlsx` (`Criterion`)** | — | **`677 µs`** |
| **200 separate `.xlsx` files (`5,000` rows, `Criterion`)** | — | **`1.89 ms`** |
| **710 real EUSES corporate `.xls` files (`MODE SEMANTIC`)** | `784 ms` | **`9 ms`** |
| **626 SROIE receipt scans (`4961×7016` JPEG `dHash`)** | `1.69 s` | **`8 ms`** |

## Quick Example

```sql
FROM source("./invoices/*.xlsx") AS inv
MODE STRICT
WHERE inv.details IS NOT NULL AND inv.amount > 0
EXTRACT {
  bill_to: STRING,
  start_date: DATE,
  end_date: DATE,
  details: STRING?,
  amount: CURRENCY
}
AGGREGATE SUM(inv.amount) AS total_billed, COUNT(*) AS items
  BY inv.bill_to, inv.start_date, inv.end_date
ORDER BY inv.start_date ASC
WITH PROVENANCE
```
