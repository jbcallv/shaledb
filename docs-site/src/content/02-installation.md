---
title: Installation & Setup
slug: installation
section: Getting Started
order: 2
description: Build ShaleDB from source, install optional OCR, and configure environment variables.
---

# Installation & Setup

ShaleDB compiles to a single native binary (`shale`) with zero Python or JVM runtime dependencies across Linux, macOS, and Windows.

## 1. Prerequisites

* **Rust toolchain** (`1.85+`, edition `2024`)
* Optional: **Tesseract OCR** (`brew install tesseract` / `apt install tesseract-ocr`) if you want offline OCR text extraction on raster images
* Optional: **Node.js 20+** if running the local SvelteKit Studio & Financial Dashboard

## 2. Build from Source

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

## 3. CLI Subcommands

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

# Start persistent HTTP JSON server (used by Studio, Dashboard, and backend APIs)
./target/release/shale serve --addr 127.0.0.1:8080

# Start stdio MCP server for AI agents
./target/release/shale mcp
```

## 4. `.shql` Syntax Highlighting (VS Code / Cursor)

Enable highlighting for `.shql` files locally or package as a `.vsix` extension:

```zsh
# Symlink directly into VS Code or Cursor (restart editor once)
ln -s "$PWD/editors/vscode-shaleql" ~/.vscode/extensions/shaleql
ln -s "$PWD/editors/vscode-shaleql" ~/.cursor/extensions/shaleql

# Optional: build a .vsix bundle or publish via Microsoft Azure DevOps PAT
cd editors/vscode-shaleql
npx @vscode/vsce package
```

## 5. Environment Variables

| Variable | Purpose | Default |
| :--- | :--- | :--- |
| `SHALE_OCR` | Image OCR mode (`auto`, `tesseract`, `vision`, `cmd:<bin>`, `none`) | `auto` |
| `SHALE_LLM_KEY` | Optional OpenAI-compatible API key for LLM synthesis / vision OCR | unset |
| `SHALE_LLM_URL` | Chat completions endpoint URL | OpenAI v1 |
| `SHALE_LLM_MODEL` | Model name for LLM synthesis / vision OCR | `gpt-4o-mini` |
| `SHALE_GDRIVE_TOKEN` | Google Drive OAuth bearer token for `gdrive://` URIs | unset |
| `SHALE_DROPBOX_TOKEN` | Dropbox access token for `dropbox://` URIs | unset |
