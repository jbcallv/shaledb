# ShaleDB 60-Day GTM & Pipeline CLI

Automation tools matching the 60-day traction plan:

- **Signal detection:** scans public Greenhouse job boards (`gtm/signals.py`) for hiring posts mentioning bordereaux, loss runs, rent rolls, carrier invoices, custom parsers, or spreadsheet consolidation.
- **Cold outreach drafting:** generates CFO / COO / CTO email drafts across the 5 target verticals (`insurance`, `cre`, `pe`, `logistics`, `defense`) with booking link (`eximotech.zohobookings.com`), `tryshaledb.com` domain note, unsubscribe line, and physical address placeholder.
- **Monday Scoreboard:** aggregates `gtm/pipeline.csv` against Day-60 targets (`25` executive convos, `6` POCs scoped, `3` paid POCs, `1` annual contract, `$300k` pipeline, `500` GitHub stars).

## Commands

```zsh
# 1. Scan target Greenhouse boards for high-pain hiring signals
python3 gtm/cli.py signals <board_slug_1> <board_slug_2>

# 2. Add a target company / update stage
python3 gtm/cli.py add \
  --company "Apex Specialty MGA" \
  --industry insurance \
  --buyer-name "Pat Taylor" \
  --buyer-role CFO \
  --stage convo_held \
  --value 100000

# 3. Draft outreach email for approval before sending from tryshaledb.com
python3 gtm/cli.py draft \
  --company "Apex Specialty MGA" \
  --industry insurance \
  --buyer-name "Pat Taylor" \
  --buyer-role CFO \
  --signal-evidence "your posting for a Bordereaux Analyst" \
  --address "Your Company Address"

# 4. Pull Monday scoreboard (plus live GitHub stars)
python3 gtm/cli.py scoreboard --live-stars
```
