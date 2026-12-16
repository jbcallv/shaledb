# ShaleDB Cloud dashboard

The hosted app at `dashboard.shaledb.com`: sign in, connect Drive/Dropbox/S3/GCS, run checked queries, watch syncs and quarantine, manage billing. SvelteKit, built as a static single-page app.

```bash
cd dashboard
npm install
npm run dev        # http://localhost:5176, runs on mock data (no backend needed)
```

- **Backend contract:** [`BACKEND.md`](BACKEND.md) lists every endpoint, payload, table and engine change the backend needs. Build to it, then set `PUBLIC_MOCK=0` (see `.env.example`).
- **API client:** `src/lib/api.ts` (typed). **Mock backend:** `src/lib/mock.ts` (same shapes).
- **Deploy:** new Netlify project from this repo with Base directory `dashboard`, domain `dashboard.shaledb.com`. `netlify.toml` proxies `/api/*` to `https://api.shaledb.com`.
