# shaledb (Python)

Query messy spreadsheets, CSVs, PDFs, DOCX, and cloud folders directly with ShaleQL.

```bash
pip install shaledb
```

```python
import shaledb

rows = shaledb.query(
    'FROM source("./invoices/*.xlsx") EXTRACT { vendor: STRING, total: CURRENCY }'
)
```

Or run the CLI directly:

```bash
shale query 'FROM source("./invoices/*.xlsx") EXTRACT *'
```

On first run, `shaledb` uses `SHALE_BIN`, an existing `shale` on `PATH`, or downloads the matching prebuilt binary from [GitHub Releases](https://github.com/jbcallv/shaledb/releases) into `~/.cache/shaledb/bin`.
