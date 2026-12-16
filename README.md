# ShaleDB

Zero-ETL, neuro-symbolic query engine in Rust for messy spreadsheets, CSVs, and JSON—powered by **ShaleQL**, verified Extraction IR plans, Apache Arrow/Parquet caching, and Apache DataFusion.

## Architecture

- `shale-types`: Core data types, currency/date parsers, schemas, provenance, `STRICT` vs `SEMANTIC` modes.
- `shale-lang`: Lexer, parser, AST, and logical planner for `ShaleQL`.
- `shale-connectors`: Zero-ETL source discovery (`glob`, `blake3`) and raw grid extraction (`calamine`, `csv`, `serde_json`) + layout fingerprinting.
- `shale-synthesizer`: Safe declarative Extraction IR generator (offline structural synthesizer + pluggable LLM trait).
- `shale-verifier`: Accuracy gate enforcing `TotalCheck` conservation proofs and `STRICT` type contracts.
- `shale-cache`: Content-addressed template registry + Apache Parquet columnar shadow cache.
- `shale-engine`: Vectorized query execution via Apache Arrow + DataFusion.
- `shale-cli`: `shale` binary (`query`, `inspect`, `verify`, `mcp`).

## Quickstart

```zsh
cargo build --release
./target/release/shale inspect "./invoices/*.xlsx"
./target/release/shale verify "./invoices/*.xlsx" --schema "vendor:STRING,amount_due:CURRENCY"
./target/release/shale query '
  FROM source("./invoices/*.xlsx") AS inv
  MODE STRICT
  EXTRACT { vendor: STRING, amount_due: CURRENCY }
  AGGREGATE SUM(inv.amount_due) AS total BY inv.vendor
  ORDER BY total DESC
'
```
