<p align="center">
  <a href="https://shaledb.com">
    <img src="https://raw.githubusercontent.com/jbcallv/shaledb/main/docs/assets/shaledb-banner.png" alt="ShaleDB — Query the mess. Prove the numbers." width="100%" />
  </a>
</p>

<p align="center">
  <a href="https://shaledb.com">Website</a> ·
  <a href="https://docs.shaledb.com">Docs</a> ·
  <a href="https://dashboard.shaledb.com">Dashboard</a> ·
  <a href="https://github.com/jbcallv/shaledb/releases">Releases</a>
</p>

# shaledb
<!-- mcp-name: io.github.jbcallv/shaledb -->

Query messy spreadsheets, multi-page PDFs, Word docs, PowerPoint decks, CSV/JSON exports, and cloud folders (`s3://`, `sharepoint://`, `onedrive://`, `gdrive://`, `dropbox://`, `gs://`) directly with **ShaleQL** — zero ETL project, zero custom parsers, and **\$0 LLM cost**.

<p align="center">
  <a href="https://github.com/jbcallv/shaledb/blob/main/media/demos/exec_walkthrough_1080p.mp4">
    <img src="https://raw.githubusercontent.com/jbcallv/shaledb/main/docs/assets/readme_hero.gif" alt="ShaleDB: one query over three mismatched partner spreadsheets returns verified rows with cell provenance and quarantines the file whose totals do not add up" width="100%" />
  </a>
</p>

<p align="center"><sub>One query over three partner loss runs in different layouts: verified rows, the bad file quarantined, every number traced to its cell. <a href="https://github.com/jbcallv/shaledb/blob/main/media/demos/exec_walkthrough_1080p.mp4">Watch the full 2-minute walkthrough</a>.</sub></p>

## Install

```bash
pip install shaledb
```

On first run, `shaledb` resolves `SHALE_BIN`, an existing `shale` on `PATH`, or automatically downloads and caches the matching prebuilt native binary from [GitHub Releases](https://github.com/jbcallv/shaledb/releases).

## Python Quickstart

```python
import shaledb

rows = shaledb.query(
    'FROM source("./invoices") MODE QUARANTINE '
    'EXTRACT { bill_to: STRING, amount: CURRENCY } WITH PROVENANCE'
)
for row in rows:
    print(row["bill_to"], row["amount"], row["_provenance"])
```

Available helpers: `shaledb.query(shql)`, `shaledb.schemas(pattern)`, `shaledb.inspect(pattern)`, and `shaledb.verify(pattern, schema)`.

## CLI & MCP Server

```bash
shale schemas "./invoices" --format table
shale query 'FROM source("./invoices") EXTRACT *'
shale mcp   # stdio MCP server for Claude / Cursor / Antigravity
```
