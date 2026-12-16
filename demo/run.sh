#!/usr/bin/env bash
# Start the ShaleDB engine and the demo API. Open http://127.0.0.1:8000
set -euo pipefail
cd "$(dirname "$0")"

SHALE_BIN="${SHALE_BIN:-}"
if [ -z "$SHALE_BIN" ]; then
  if [ -x ../target/release/shale ]; then SHALE_BIN=../target/release/shale
  elif command -v shale >/dev/null 2>&1; then SHALE_BIN="$(command -v shale)"
  else
    echo "ShaleDB engine not found. Build it once from the repo root:"
    echo "  cargo build --release --bin shale"
    exit 1
  fi
fi

if [ ! -d .venv ]; then
  python3 -m venv .venv
  .venv/bin/pip install -q -r requirements.txt
fi

# The engine reads ./data in place and keeps its cache in ./.shale_cache.
"$SHALE_BIN" --cache-dir .shale_cache serve --addr 127.0.0.1:8080 &
ENGINE_PID=$!
trap 'kill $ENGINE_PID 2>/dev/null' EXIT

echo "Ledger on Shale → http://127.0.0.1:8000"
.venv/bin/python -m uvicorn api.main:app --host 127.0.0.1 --port 8000 --reload --reload-dir api --reload-dir queries
