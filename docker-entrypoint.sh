#!/usr/bin/env sh
set -eu

if [ "$#" -gt 0 ]; then
  exec shale "$@"
fi

CACHE_DIR="${SHALE_CACHE_DIR:-/data}"
mkdir -p "$CACHE_DIR"

shale --cache-dir "$CACHE_DIR" serve --addr 127.0.0.1:8080 --cloud-only &
ENGINE_PID=$!

cleanup() {
  kill "$ENGINE_PID" 2>/dev/null || true
}
trap cleanup INT TERM EXIT

exec shale --cache-dir "$CACHE_DIR" cloud --addr "0.0.0.0:${PORT:-8787}" --engine-url http://127.0.0.1:8080
