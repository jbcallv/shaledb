---
title: Deployment architecture
slug: deployment
section: Deployment and API
order: 6
description: How to deploy the static docs, SvelteKit Dashboard on Netlify, and ShaleDB Cloud + Engine control plane.
---

# Deployment architecture

ShaleDB splits cleanly into the **static dashboard & docs frontends** (CDN-hosted on Netlify) and the **Rust control-plane + query engine** (`shale cloud` + `shale serve`) running locally or inside a single Docker container.

```text
  Browser (User)
       │
       ├──► Netlify CDN (dashboard.shaledb.com — SvelteKit SPA + Docs)
       │         /api/* proxied same-origin
       ▼
  api.shaledb.com  (`shale cloud`)
       │   ├── Control-plane Postgres (users, workspaces, encrypted tokens, sources, syncs)
       │   ├── OAuth + STS AssumeRole + Stripe Billing + Resend Email
       │   └── Background Scheduler (hourly/daily source & destination syncs)
       ▼
  shale serve --addr 127.0.0.1:8080 --cloud-only
       ├── /data/workspaces/<workspace_id>/  isolated per-workspace cache
       ├── Google Drive / Dropbox / AWS S3 / GCS (incremental ETag sync)
       └── PostgreSQL (`INTO postgres(...)` verified sinks)
```

## 1. Local mode (free, zero external DB)

Run the dashboard locally against `shale cloud --local` backed by an embedded `redb` store:

```zsh
# Terminal 1: unified control-plane + engine (auto-spawns internal engine)
cargo run --release --bin shale -- cloud --local

# Terminal 2: dashboard UI
cd dashboard && cp .env.example .env && sed -i '' 's/PUBLIC_MOCK=1/PUBLIC_MOCK=0/' .env
npm i && npm run dev
```

## 2. Hosted cloud deployment

### Control plane + engine (`Dockerfile`)
The root `Dockerfile` packages both `shale serve --cloud-only` (loopback `127.0.0.1:8080`) and `shale cloud` (`0.0.0.0:$PORT`) with a persistent `/data` disk for per-workspace caches:

```zsh
docker build -t shaledb-cloud .
docker run -p 8787:8787 -v shale_data:/data --env-file .env shaledb-cloud
```

See [`.env.example`](https://github.com/jbcallv/shaledb/blob/main/.env.example) for required environment variables (`DATABASE_URL` via Neon/Render Postgres with `?sslmode=require` — auto-migrated with `FORCE ROW LEVEL SECURITY` policies on every table — `TOKEN_ENC_KEY`, `SESSION_SECRET`, Google/GitHub OAuth, `RESEND_API_KEY`, `AWS_*`, and `STRIPE_*`).

### Dashboard and docs on Netlify
- **Dashboard:** deploy `dashboard/` (`base = "dashboard"`, `publish = "build"`). `dashboard/netlify.toml` proxies `/api/*` to `https://api.shaledb.com/api/:splat` so session cookies stay first-party. Set `PUBLIC_MOCK=0` in Netlify build env vars.
- **Docs:** root `netlify.toml` deploys `docs-site/`.

## 3. Production security checklist
* Always run hosted engines with `--cloud-only` so `source(...)` accepts only remote cloud URIs while keeping `postgres://` restricted to `INTO` sinks.
* Generate a 32-byte random `TOKEN_ENC_KEY` (AES-256-GCM) so OAuth refresh tokens and Postgres destination strings stay encrypted at rest.
* Keep `shale serve` bound strictly to `127.0.0.1:8080` behind `shale cloud`.
