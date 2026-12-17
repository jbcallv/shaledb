---
title: Installation and setup
slug: installation
section: Getting started
order: 2
description: Build ShaleDB from source, install optional OCR, and configure environment variables.
---

# Installation and setup

ShaleDB compiles to a single native binary (`shale`) with zero Python or JVM runtime dependencies across Linux, macOS, and Windows.

## 1. Quick install (prebuilt binary, Python, or Docker)

* **Python wrapper:** `pip install shaledb` (auto-downloads the matching prebuilt `shale` release binary on first run, and exposes both `shale` CLI and `import shaledb`)
* **Prebuilt binaries:** Download macOS (`arm64`/`x86_64`), Linux (`x86_64`/`aarch64`), or Windows (`x86_64`) archives from [GitHub Releases](https://github.com/jbcallv/shaledb/releases)
* **Docker:** `docker run --rm -v "$PWD:/work:ro" ghcr.io/jbcallv/shaledb query 'FROM source("/work/*.xlsx") EXTRACT *'`

## 2. Prerequisites (building from source)

* **Rust toolchain** (`1.88+`, edition `2024`)
* Optional: **Tesseract OCR** (`brew install tesseract` / `apt install tesseract-ocr`) if you want offline OCR text extraction on raster images
* Optional: **Node.js 20+** if running the local SvelteKit Web Dashboard (`dashboard/`)

## 3. Build from source

```zsh
git clone https://github.com/jbcallv/shaledb
cd shaledb
cargo build --release --bin shale
```

The release binary is output to `./target/release/shale`.

Verify your build and run the workspace test suite:

```zsh
cargo test --workspace
./target/release/shale --help
```

## 4. CLI subcommands

```zsh
# Cluster any directory or glob by template signature and inferred columns
./target/release/shale schemas "./data" --format table

# Inspect raw sheets, top rows, and layout template fingerprints
./target/release/shale inspect "./data/*.xlsx"

# Verify schema mapping and TotalCheck conservation proofs
./target/release/shale verify "./data/*.xlsx" --schema "vendor:STRING,amount:CURRENCY"

# Run a ShaleQL query (table | json | csv), a .shql script, or schema-less EXTRACT *
./target/release/shale run examples/reconcile_invoices.shql --format table
./target/release/shale query 'FROM source("./data") MODE SEMANTIC EXTRACT * LIMIT 20' --format table
./target/release/shale query 'FROM source("./data/*.xlsx") EXTRACT { vendor: STRING, amount: CURRENCY }' --format json

# Start persistent HTTP JSON server (used by local tooling and backend APIs)
./target/release/shale serve --addr 127.0.0.1:8080

# Start the local Dashboard control-plane API (zero Postgres required)
./target/release/shale cloud --local --addr 127.0.0.1:8787

# Start stdio MCP server for AI agents
./target/release/shale mcp
```

## 5. `.shql` syntax highlighting (VS Code / Cursor)

Install the **ShaleQL (`.shql`)** extension from the VS Code Marketplace or symlink locally:

```zsh
# Install directly from the VS Code Marketplace (publisher: JosephCall)
code --install-extension JosephCall.shaleql

# Or symlink directly into VS Code / Cursor from the repo (restart editor once)
ln -s "$PWD/editors/vscode-shaleql" ~/.vscode/extensions/shaleql
ln -s "$PWD/editors/vscode-shaleql" ~/.cursor/extensions/shaleql

# Or package a .vsix locally
cd editors/vscode-shaleql
npx @vscode/vsce package
```

## 6. Environment variables

| Variable | Purpose | Default |
| :--- | :--- | :--- |
| `SHALE_OCR` | Image OCR mode (`auto`, `tesseract`, `vision`, `cmd:<bin>`, `none`) | `auto` |
| `SHALE_LLM_KEY` | Optional OpenAI-compatible API key for LLM synthesis / vision OCR | unset |
| `SHALE_LLM_URL` | Chat completions endpoint URL | OpenAI v1 |
| `SHALE_LLM_MODEL` | Model name for LLM synthesis / vision OCR | `gpt-4o-mini` |
| `SHALE_GDRIVE_TOKEN` | Google Drive OAuth bearer token for `gdrive://` URIs | unset |
| `SHALE_DROPBOX_TOKEN` | Dropbox access token for `dropbox://` URIs | unset |
| `SHALE_GCS_TOKEN` | GCS OAuth bearer token for `gs://` URIs | unset |
| `AWS_ACCESS_KEY_ID` | AWS access key / STS credentials for `s3://` URIs | unset |
| `AWS_SECRET_ACCESS_KEY` | AWS secret key for `s3://` URIs | unset |
