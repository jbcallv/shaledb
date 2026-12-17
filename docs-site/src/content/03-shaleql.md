---
title: ShaleQL reference
slug: shaleql
section: Language and queries
order: 3
description: Complete syntax for ShaleQL queries, CTEs, types, strict proofs, metadata anchors, and UDFs.
---

# ShaleQL reference

ShaleQL pairs familiar relational SQL clauses with late-binding `EXTRACT { ... }` schemas, execution modes, and semantic/fuzzy operators.

## Query structure

```sql
[WITH <cte_name> AS ( <subquery> ), ...]
FROM source("<glob_or_uri>") [AS <alias>] | <cte_name> [AS <alias>]
[JOIN source("<glob_or_uri>") | <cte_name> [AS <alias>] ON <expr>]
[MODE STRICT | SEMANTIC | QUARANTINE]
[WHERE <predicate>]
EXTRACT * | {
  column_name: TYPE[?] [FROM "<raw_header>"],
  ...
}
[AGGREGATE <SUM|COUNT|AVG|MIN|MAX>(<expr>) [AS <alias>], ... [BY <col>, ...]]
[HAVING <predicate>]
[ORDER BY <col> [ASC | DESC], ...]
[LIMIT <n>]
[WITH PROVENANCE]
[INTO <postgres|parquet|csv>("<uri_or_path>", [table = "<name>",] [mode = "replace|append|sync"])
  [VALUES (<col1>, <col2>, ...)]]
```

## Data types

| Type | Aliases | Notes |
| :--- | :--- | :--- |
| `STRING` | `TEXT` | UTF-8 text |
| `INT` | `INTEGER` | 64-bit signed integer (strips thousands commas) |
| `FLOAT` | `NUMBER` | 64-bit float (`12.5%` automatically converts to `0.125`) |
| `CURRENCY` | `MONEY` | Parses `$`, `€`, `£`, `¥`, commas, and `($420.50)` accounting negatives |
| `DATE` | — | Normalizes `YYYY-MM-DD`, `MM/DD/YYYY`, `Mar 15, 2026`, `15-Mar-2026` to ISO `YYYY-MM-DD` |
| `BOOL` | `BOOLEAN` | `true/yes/y/1` and `false/no/n/0` |

Append `?` to any type (e.g., `details: STRING?`) to mark it nullable.

## Execution modes and schema-less `EXTRACT *`

* **`MODE STRICT` (Default):** Rejects unparseable cells or missing non-nullable fields with exact `file [sheet R{row}:C{col}]` errors, and enforces scaled integer `TotalCheck` conservation proofs (`|SUM(col) - TOTAL| < $0.005`).
* **`MODE SEMANTIC`:** Enables `SEMANTIC("...")` filtering (token + char-trigram similarity) and allows heterogeneous lake scans to skip non-matching files/layouts.
* **`MODE QUARANTINE`:** Enforces full `STRICT` cell & `TotalCheck` proofs per file, but isolates corrupted or drifted files in `quarantined` instead of failing the whole pipeline or writing bad rows to Postgres/Parquet.
* **`EXTRACT *`:** Infers headers, data types, and nullability per layout automatically and unions columns across multi-template directories without guessing column names upfront.
* **Explicit `FROM` Hints & Zero-Cost Mapping:** Use `customer: STRING FROM "BILL TO"` to pin an exact source header, or rely on built-in concept-vector header matching + algebraic `TotalCheck` proof at `$0` API cost.

## Metadata anchors and date-range splitting

If a column in `EXTRACT { ... }` is not in the table header row, ShaleDB automatically searches rows above the header for:
* **Inline `Key: Value`** — `Consultant Name: Rachel Chen`
* **Adjacent right cell** — `Week Ending:` → `11/27/2026`
* **Vertical cell below** — `BILL TO` → `Redwood Freight`
* **Date ranges** — `DATES: 11/23/2026 - 12/18/2026` automatically splits into `start_date: DATE` (`2026-11-23`) and `end_date: DATE` (`2026-12-18`) when using `start`/`from`/`begin` and `end`/`thru`/`through` field names.

## Multi-source CTEs and built-in UDFs

Use `WITH` CTEs to extract heterogeneous messy sources independently and join them cleanly:

```sql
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
  )
FROM inv
JOIN ts ON inv.end_date = ts.week_ending
  AND FUZZY_MATCH(inv.bill_to, 'Redwood Freight Inc', 0.8)
EXTRACT { bill_to: STRING, consultant_name: STRING, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
AGGREGATE SUM(inv.amount) AS billed, SUM(ts.weekly_total) AS hours
  BY inv.bill_to, ts.consultant_name
```

| Function | Signature | Description |
| :--- | :--- | :--- |
| `FUZZY_MATCH` | `(a: STRING, b: STRING, threshold: FLOAT) -> BOOL` | Normalized Jaro-Winkler match |
| `SIMILARITY` | `(a: STRING, b: STRING) -> FLOAT` | Normalized Jaro-Winkler score (`0.0..1.0`) |
| `HAMMING_DIST` | `(dhash_a: STRING, dhash_b: STRING) -> INT` | Bitwise distance between 64-bit hex `dHash`es |
| `SEMANTIC` | `("natural language query")` | Evaluates token + char-trigram similarity across string columns |

## Writing sinks with `INTO` and `VALUES`

Turn messy files directly into typed relational tables or columnar exports after all `WHERE` filters and `TotalCheck` proofs pass:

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
WITH PROVENANCE
INTO postgres("postgres://user:pass@localhost:5432/analytics", table = "clean_invoices", mode = "sync")
VALUES (bill_to, start_date, end_date, amount, _provenance);
```

* **`postgres`**, **`parquet`**, and **`csv`** sinks are supported natively.
* **`table = "..."`**: Target relational table name (required for `postgres`; validated against SQL injection).
* **`mode = "replace" | "append" | "sync"`**:
  * `"replace"` (default): Atomically overwrites Parquet/CSV files or truncates and reloads the Postgres table inside a transaction.
  * `"append"`: Appends verified rows to existing files or Postgres tables.
  * `"sync"`: Computes a `blake3` Arrow IPC signature in `.shale_cache/catalog.redb` and skips redundant rewrites (`sink_skipped = true`) when upstream data has not changed.
* **`VALUES (...)`**: Projects only the listed columns into the destination—letting you extract extra fields solely for filtering or `TotalCheck` math validation.
