#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "==> Rust clippy"
cargo clippy --workspace --all-targets --offline -- -D warnings

echo "==> Rust workspace tests"
cargo test --workspace --offline

for app in dashboard docs-site landing-page; do
  if [[ -d "$ROOT/$app/node_modules" ]]; then
    echo "==> Checking & building $app"
    npm --prefix "$ROOT/$app" run check
    npm --prefix "$ROOT/$app" run build
  else
    echo "==> Skipping $app (no node_modules; run npm --prefix $app install first)"
  fi
done

echo "==> All checks passed"
