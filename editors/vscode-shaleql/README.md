# ShaleQL Language Support (`.shql`)

Syntax highlighting and editor support for **ShaleDB** `.shql` query files in VS Code, Cursor, and Windsurf.

## Highlights
* Keywords: `WITH`, `FROM`, `JOIN`, `MODE STRICT | SEMANTIC | QUARANTINE`, `EXTRACT`, `AGGREGATE`, `HAVING`, `ORDER BY`, `LIMIT`, `WITH PROVENANCE`, `INTO`, `VALUES`
* Types: `STRING`, `INT`, `FLOAT`, `CURRENCY`, `DATE`, `BOOL`
* Functions & Sinks: `source(...)`, `postgres(...)`, `parquet(...)`, `csv(...)`, `FUZZY_MATCH(...)`, `HAMMING_DIST(...)`, `SEMANTIC(...)`
* Built-in comments (`--`) and bracket/quote pairing

## Run `.shql` Files with the CLI

```zsh
shale run query.shql --format table
```

See [docs.shaledb.com](https://docs.shaledb.com) for full language documentation.
