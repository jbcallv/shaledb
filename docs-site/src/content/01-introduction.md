---
title: Introduction
slug: introduction
section: Getting Started
order: 1
description: Zero-ETL, late-binding neuro-symbolic query engine in Rust for messy files and live databases.
---

# What is ShaleDB?

**ShaleDB** is a zero-ETL query engine written in Rust that lets you query messy spreadsheets, PDFs, Word documents, PowerPoint decks, CSV/JSON files, images, and live PostgreSQL tables directly at rest using **ShaleQL**—without building rigid ingestion pipelines first.

Traditional databases require clean, normalized tables upfront. Pure LLM wrappers burn tokens and hallucinate arithmetic. ShaleDB separates **structure discovery** from **execution**:

1. **Stat-First Catalog (`redb`):** Tracks `(size_bytes, mtime_nanos, blake3_hash)` in a compact 56-byte binary index—unchanged files read zero bytes on repeat queries.
2. **Declarative Extraction IR:** Synthesizes deterministic extraction plans (header detection, metadata cell anchors, date-range splitting, subtotal filtering) once per template layout.
3. **Mathematical Verification (`MODE STRICT`):** Runs strict cell type contracts and conservation proofs (`TotalCheck`) confirming `SUM(line_items) == TOTAL` cell to within `$0.01`.
4. **Sharded Arrow IPC + Compacted Parquet + DataFusion:** Cold ingest runs in parallel via `rayon`, caches per-file Arrow IPC shards for incremental delta updates, and compacts results into Parquet for sub-2ms vectorized SQL execution.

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
