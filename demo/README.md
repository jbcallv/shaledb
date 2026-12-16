# Ledger on Shale

A small full-stack finance dashboard whose only database is a folder of messy spreadsheets.

There is no import step, no ETL job and no Postgres. The FastAPI backend sends ShaleQL to a local
Shale engine, the engine reads the `.xls` files in `./data` where they sit, and the API turns the
rows into statistics for the web page.

```
data/*.xls  ──►  shale serve (:8080)  ──►  FastAPI (:8000)  ──►  browser
                  ShaleQL in queries/      stats in api/main.py
```

## Run it

```bash
git clone https://github.com/jbcallv/shaledb
cd shaledb
cargo build --release -p shale-cli    # one-time build of the engine
cd demo
./run.sh                              # starts the engine + API
```

Open http://127.0.0.1:8000.

`run.sh` uses `../target/release/shale` if it exists, otherwise `shale` on your PATH. It creates a
`.venv`, installs `requirements.txt`, starts `shale serve` on port 8080 and the API on port 8000.
Set `SHALE_ENGINE_URL` to point the API at an engine running somewhere else.

## What's on the page

| Tab | Data | What it shows |
| --- | --- | --- |
| Revenue | Two yearly rankings with different headers and firm spellings | Fuzzy join across files, growth distribution, size vs. growth (Spearman), concentration (top-10 share, HHI), CAGR |
| Cash disbursements | One check register, four tabs, columns drift between tabs | Monthly and weekday spend, outliers (Q3 + 3×IQR), Benford first-digit test, round-number share, possible duplicate payments |
| Training program | A state workforce training report | Savings rate distribution, cost per person, concentration (Gini), volume vs. rate, row-level arithmetic check |
| Data quality | The 2001 revenue file in `QUARANTINE` mode | The engine pins the one bad cell (`'n/a'` at R16:C4) instead of turning it into a zero |
| Your files | Everything in `./data` | Layouts Shale detected, raw sheet previews and a ShaleQL playground |

Every panel shows the ShaleQL behind it, engine time, round-trip time and whether the cache was warm.
Warm queries take 2 to 30 ms. First reads take 20 to 50 ms.

## Use your own files

Drop spreadsheets (`.xlsx`, `.xls`, `.csv`, `.ods`, ...) into `data/inbox/`, open **Your files** and
hit Refresh. Click a file to see the layouts Shale found, then write a query in the playground:

```sql
FROM source("./data/inbox/*.xlsx")
MODE SEMANTIC
EXTRACT { vendor: STRING, amount: CURRENCY?, date: DATE? }
LIMIT 50
```

## How the API maps to ShaleQL

Each route loads one or more `.shql` files from `queries/` and runs them through `api/shale.py`:

| Route | Query file |
| --- | --- |
| `GET /api/revenue` | `revenue_by_firm.shql` |
| `GET /api/quality` | `revenue_strict_check.shql` |
| `GET /api/disbursements` | `disbursements.shql` |
| `GET /api/training` | `training_by_company.shql` |
| `GET /api/files/preview` | engine `/inspect` + `/schemas` |
| `POST /api/query` | whatever you send (playground) |

To add an endpoint:

1. Write `queries/my_report.shql`.
2. In `api/main.py`:

```python
@app.get("/api/my-report")
def my_report():
    res = shale.run_named("my_report")
    return {"rows": res.rows, "meta": res.meta()}
```

The engine does the reading, typing and validation. Python only does math the engine's
`AGGREGATE` doesn't cover (median, percentiles, correlation), in `api/stats.py`.

## Host it

`demo/Dockerfile` builds the engine and packs the API, page and sample files into one container.
Build it from the repo root: `docker build -f demo/Dockerfile -t shale-demo .`

The container sets `PUBLIC_DEMO=1`, which locks the playground to `./data/`, blocks `INTO` and
rate-limits queries. On Render: new Web Service, runtime Docker, Dockerfile path `./demo/Dockerfile`,
docker context `.`.

## Layout

```
api/        FastAPI app, engine client, stats helpers
queries/    ShaleQL, one file per report
web/        static page (vanilla JS + vendored Chart.js)
data/       the "database": sample spreadsheets + inbox/
run.sh      starts everything
```

## Data

Sample files come from the public EUSES Spreadsheet Corpus (Fisher & Rothermel, 2005). See
`data/README.md` for details on each file.
