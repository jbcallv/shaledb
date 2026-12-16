---
title: Deployment Architecture
slug: deployment
section: Deployment & API
order: 6
description: How to deploy the static docs, SvelteKit Studio/Dashboard on Netlify, and ShaleDB engine in production.
---

# Deployment Architecture

ShaleDB splits cleanly into **static frontends** (CDN-hosted on Netlify) and the **Rust query engine** (single binary on any Linux VM, Docker container, or local machine).

```text
  Browser (User)
       │
       ├──► Netlify CDN (Static Docs + SvelteKit Studio/Dashboard)
       │
       └──► HTTPS API Gateway (Caddy / Nginx / Cloudflare Tunnel + Auth)
                 │
                 ▼
            shale serve --addr 0.0.0.0:8080 --cache-dir /var/lib/shale_cache
                 │
                 ├──► Local Disk / Mounted Volume (Invoices, PDFs, Parquet cache)
                 ├──► Google Drive / Dropbox / S3 (Incremental ETag sync)
                 └──► PostgreSQL (Live SQL federation)
```

## 1. Deploying Docs to Netlify

This repository includes a root `netlify.toml` configured for `docs-site/`:

```toml
[build]
  base = "docs-site"
  command = "npm run build"
  publish = "build"
```

1. Push your GitHub repository (`git push`).
2. In Netlify, click **Add new site → Import an existing project** and select `jbcallv/shaledb`.
3. Netlify reads `netlify.toml` automatically, builds `docs-site/`, and serves the prerendered static HTML worldwide.

## 2. Deploying the Studio / Financial Dashboard (`studio/`)

`studio/` uses `@sveltejs/adapter-static` and compiles to `studio/build`:

```zsh
cd studio
npm run build
```

Deploy `studio/build` to Netlify (or Cloudflare Pages / Vercel) and point its server URL field at your secured `shale serve` endpoint.

## 3. Deploying `shale serve` in Production

Run the compiled Rust binary on a lightweight VPS (`2–4 vCPU`, `1–2 GB RAM`) with persistent disk for `--cache-dir` so `.shale_cache/catalog.redb`, `shards/`, and `parquet/` survive restarts:

```dockerfile
FROM rust:1.85-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin shale

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates tesseract-ocr && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/shale /usr/local/bin/shale
VOLUME ["/data", "/cache"]
EXPOSE 8080
ENTRYPOINT ["shale", "--cache-dir", "/cache", "serve", "--addr", "0.0.0.0:8080"]
```

### Production Security Checklist
* Place `shale serve` behind a reverse proxy (**Caddy**, **Nginx**, or **Cloudflare Access**) for TLS and bearer-token authentication before exposing it to the public internet.
* Restrict `source(...)` globs in multi-tenant API backends by validating user-supplied parameters on your backend rather than passing raw unvalidated queries from untrusted browsers.
