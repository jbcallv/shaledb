---
title: Real-world use cases
slug: use-cases
section: Real-world use cases
order: 7
description: Production query patterns for consulting reconciliation, M&A due diligence, receipt deduplication, and hybrid data lakes.
---

# Real-world use cases

## 1. Consulting invoice and timesheet reconciliation

Reconcile multi-banner vendor invoices (splitting `DATES: start - end`, extracting `BILL TO` vertically, verifying `TOTAL`) against weekly consultant timesheets and resume PDFs:

```sql
WITH
  inv AS (
    FROM source("./invoices/invoice*.xlsx")
    MODE STRICT
    WHERE details IS NOT NULL AND amount > 0
    EXTRACT { bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY }
  ),
  ts AS (
    FROM source("./timesheets/timesheet_*.xlsx")
    MODE STRICT
    WHERE mon IS NOT NULL
    EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, weekly_total: FLOAT }
  )
FROM inv
JOIN ts ON inv.end_date = ts.week_ending
EXTRACT { bill_to: STRING, consultant_name: STRING, start_date: DATE, end_date: DATE, amount: CURRENCY, weekly_total: FLOAT }
AGGREGATE SUM(inv.amount) AS total_billed, SUM(ts.weekly_total) AS logged_hours
  BY inv.bill_to, ts.consultant_name, inv.start_date, inv.end_date
ORDER BY inv.start_date ASC
```

## 2. PE / M&A financial due diligence (heterogeneous lakes)

Scan hundreds of inconsistent corporate `.xls`/`.xlsx` exports (such as the EUSES financial corpus) in `MODE SEMANTIC`—skipping cover sheets and unrelated layouts while keeping only verified numeric matches:

```sql
FROM source("./euses/financial/*.xls") AS e
MODE SEMANTIC
WHERE e.total_public_cost > 0
EXTRACT {
  company_name: STRING?,
  total_public_cost: CURRENCY?
}
ORDER BY total_public_cost DESC
LIMIT 20
```

## 3. Receipt and screenshot deduplication at scale

Compute 64-bit perceptual `dHash` across hundreds of thousands of scanned receipts or screenshots at `$0` API cost, then detect near-duplicates (`HAMMING_DIST <= 8`):

```sql
WITH imgs AS (
  FROM source("./receipts/*.jpg")
  EXTRACT { file: STRING, width: INT, height: INT, dhash: STRING }
)
FROM imgs AS a
JOIN imgs AS b ON a.file < b.file AND HAMMING_DIST(a.dhash, b.dhash) <= 8
EXTRACT { file_a: STRING, file_b: STRING }
```
*(Or filter directly against a reference `dhash` using `WHERE HAMMING_DIST(img.dhash, "00000c0c0e0c0800") <= 10`.)*

## 4. Supply chain and vendor audit with live Postgres

Join messy carrier rate spreadsheets directly against your production `vendors` table in Postgres using `FUZZY_MATCH`:

```sql
WITH
  carriers AS (
    FROM source("./carrier_rates/*.xlsx")
    MODE STRICT
    EXTRACT { carrier: STRING, lane: STRING, rate: CURRENCY }
  ),
  approved AS (
    FROM source("postgres://readonly:pass@db.internal:5432/ops?table=approved_vendors")
    EXTRACT { vendor_name: STRING, contract_cap: CURRENCY }
  )
FROM carriers
JOIN approved ON FUZZY_MATCH(carriers.carrier, approved.vendor_name, 0.85)
WHERE carriers.rate > approved.contract_cap
EXTRACT { carrier: STRING, lane: STRING, rate: CURRENCY }
```

## 5. Continuous sync from messy folders to Postgres tables

Compile messy client spreadsheets into a clean PostgreSQL schema with `mode = "sync"`—extracting `notes` for filtering and `TotalCheck` verification while persisting only `(bill_to, start_date, end_date, amount, _provenance)`. Re-running after no files changed completes in milliseconds and skips writing:

```sql
FROM source("./client_drop/*.xlsx")
MODE STRICT
WHERE notes IS NOT NULL AND amount > 0
EXTRACT {
  bill_to: STRING,
  start_date: DATE,
  end_date: DATE,
  notes: STRING?,
  amount: CURRENCY
}
WITH PROVENANCE
INTO postgres("postgres://app:secret@localhost:5432/prod", table = "client_invoices", mode = "sync")
VALUES (bill_to, start_date, end_date, amount, _provenance);
```
