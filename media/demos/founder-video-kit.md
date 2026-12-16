# 2-Minute Executive Walkthrough Video Script & Live Commands

**Goal:** Show a CFO, COO, or CTO in under 2 minutes how ShaleDB turns a folder of inconsistent vendor spreadsheets into a verified, cell-audited answer in milliseconds — without building a single custom parser.

---

## Recording Setup
- Terminal font size: 18–20pt, clean prompt, split screen or maximized dark terminal.
- Build binary once before recording:
  ```zsh
  cargo build --release --bin shale
  export PATH="$PWD/target/release:$PATH"
  ```

---

## Beat-by-Beat Script (Target: ~1:50)

### 0:00 – 0:20 | The Pain (Show the ugly folder)
> *"Every finance and ops team sits on folders like this: partner loss runs, vendor invoices, portco spreadsheets. Same business data, completely different headers and layouts every month. Today you either rekey it by hand or ask engineering for an ingestion pipeline."*

Show files on screen:
```zsh
ls -lh examples/industries/insurance/data
shale schemas ./examples/industries/insurance/data --format table
```

### 0:20 – 0:55 | Strict Verification vs. Broken Files (Trust)
> *"Now let's ask a live board question: what is our loss ratio by program across every MGA partner? First in strict mode — notice Shale catches a corrupted total row to the exact file and refuses to poison the answer."*

```zsh
shale run examples/industries/insurance/loss_ratio_by_program.shql
```
(Or run first in `MODE STRICT` on `mga_corrupt_upload.xlsx` to show the `TotalCheck` failure, then show `loss_ratio_by_program.shql` with `MODE QUARANTINE` isolating the corrupt upload automatically!)

### 0:55 – 1:30 | Sub-10ms Warm Execution & Exact Source Cell Audit (`_provenance`)
> *"Second query runs in single-digit milliseconds from the local Parquet cache — zero external LLM calls, files never leave your VPC. And watch what happens for audit when an invoice overbills contracted freight rates:"*

```zsh
shale run examples/industries/logistics-3pl/rate_overbilling.shql
```
Point cursor at `_provenance` showing the exact spreadsheet, tab, row/column (`R4:C3`), and content hash.

### 1:30 – 1:50 | Close & Call to Action
> *"No custom parser per vendor. No SaaS upload. Drop Shale inside your VPC, point it at your real folders on a 3-week proof of concept, and kill the parser backlog. Link to book 30 minutes is below."*

---

## Claude Video Generation Spec (Send Directly to Claude / Remotion)

If generating an animated executive video instead of recording a webcam screen:

- **Brand Palette:** Background `#0B0E14`, Surface Card `#141923`, Border `#252C38`, Accent Amber `#F0A35E` (`shale` mark), Primary Text `#ECEDEE`, Muted Text `#80868E`, Success `#22C55E`, Quarantine Warning `#EF4444`
- **Logo SVG:** Use `docs/assets/shaledb-logo.svg` (interlocking `#F0A35E` shale layers + `shaledb` wordmark)
- **Aspect / Length:** `1920x1080` (`16:9`), 60fps, ~90–110 seconds (matching beats above)
- **Real Verified CLI Output #1 (`examples/industries/insurance/loss_ratio_by_program.shql`):**
  ```text
  +-------------------+---------------+--------------+
  | program           | total_premium | total_losses |
  +-------------------+---------------+--------------+
  | Commercial Auto   | 1870000.0     | 1208500.0    |
  | General Liability | 960000.0      | 528000.0     |
  | Cyber Liability   | 840000.0      | 294000.0     |
  | Inland Marine     | 410000.0      | 143500.0     |
  +-------------------+---------------+--------------+
  [shale] files=3 hits=0 synthesized=3 written=0 skipped=false quarantined=1 elapsed=27ms
  [quarantine] ./examples/industries/insurance/data/mga_corrupt_upload.xlsx -> verification failed: column 'incurred_losses' sums to 310000.00, expected 999999.00 (delta 689999.00)
  ```
- **Warm Run Stat Card:** `elapsed=4ms`, `$0.00 LLM cost`
- **Real Verified CLI Output #2 (`examples/industries/logistics-3pl/rate_overbilling.shql`):**
  ```text
  +------------------+---------+---------------+--------------------------------------------------------------------------------+
  | carrier          | lane    | billed_amount | _provenance                                                                    |
  +------------------+---------+---------------+--------------------------------------------------------------------------------+
  | FastLane Freight | CHI-DAL | 2290.0        | ./examples/industries/logistics-3pl/data/invoices/fastlane_inv.xlsx#Invoice:R5 |
  | Ridgeway Express | ATL-EWR | 1685.0        | ./examples/industries/logistics-3pl/data/invoices/ridgeway_inv.xlsx#Billing:R4 |
  +------------------+---------+---------------+--------------------------------------------------------------------------------+
  [shale] files=3 hits=3 synthesized=0 written=0 skipped=false quarantined=0 elapsed=4ms
  ```
- **End Card:** `"Query all of your messy files directly, today. No ETL project. No custom parsers."` · `shaledb.com` · 2–3 Week Paid POC (`$10k–$25k`, credited 100% toward Year 1)
