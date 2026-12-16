# ShaleDB Cloud backend: what the dashboard needs

This is the contract between the dashboard in this folder (`dashboard/`, SvelteKit SPA, deployed at `dashboard.shaledb.com`) and the backend it talks to. Build the backend to this spec and the frontend works with no changes: set `PUBLIC_MOCK=0` and every call goes to `/api/*`.

The frontend's typed client is `src/lib/api.ts`. The mock in `src/lib/mock.ts` returns exactly the shapes below, so it doubles as a working example of every response.

---

## 1. Architecture

```
browser ──► dashboard.shaledb.com (Netlify, static SPA)
              │  /api/*  (Netlify proxy, same origin, so cookies are first-party)
              ▼
            api.shaledb.com  ── control-plane API  (you build this)
              │   ├── Postgres: users, workspaces, encrypted tokens, sources, syncs, quarantine
              │   ├── Stripe: checkout, portal, webhooks
              │   ├── Email: magic links
              │   └── Scheduler: hourly/daily source syncs and destination runs
              ▼
            shale serve  on 127.0.0.1:8080 (same machine/container, never public)
              └── /data/workspaces/<workspace_id>/  per-workspace cache dir on a persistent disk
```

**Where the customer's data lives.** Shale does not become their database. Their files stay in Drive/Dropbox/S3/GCS. Shale keeps a per-workspace cache (catalog + Parquet) on our disk so repeat queries are fast, and writes verified results into *their* Postgres (a destination they configure). Deleting a source deletes its cache.

### Recommended hosting (simple, cheap, upgradeable)

| Piece | Use | Why |
|---|---|---|
| Dashboard | Netlify, base dir `dashboard` | Already how shaledb.com and docs deploy. `netlify.toml` here proxies `/api/*`. |
| API + `shale serve` | One Docker service on **Render** (or Fly.io) with a **persistent disk** at `/data` | Both processes in one container: API on `$PORT`, `shale serve --addr 127.0.0.1:8080`. Render supports disks, cron jobs and private networking. |
| Control-plane DB | **Render Postgres** (or Neon/Supabase) | Small relational schema below. |
| Payments | **Stripe** Checkout + Customer Portal + webhooks | No card handling in our code. |
| Email | Resend or Postmark | Magic-link emails. |
| Secrets | Platform env vars; `TOKEN_ENC_KEY` (32 bytes) | AES-256-GCM for stored tokens. Move to a KMS later. |

Point DNS `api.shaledb.com` at the API service. If you host the API somewhere else, change the proxy target in `dashboard/netlify.toml`.

Scaling later: one engine process per workspace (or per N workspaces) behind the API, cache on S3 instead of local disk. Not needed for launch.

---

## 2. Conventions

- **Base path:** `/api`. All JSON. Timestamps are ISO-8601 UTC strings. IDs are opaque strings.
- **Auth:** an HTTP-only, `Secure`, `SameSite=Lax` session cookie set by the API. The frontend sends `credentials: 'include'`.
- **Errors:** non-2xx with body `{ "error": "Human readable message" }`. The UI shows `error` verbatim, so write it for end users.
  - `401` → frontend redirects to `/login`.
  - `402` → workspace has no active plan (frontend shows the "Start Shale Cloud" screen).
  - `204` for success with no body.
- **Workspace scoping:** every endpoint below acts on the signed-in user's current workspace. Never trust IDs from the client without checking they belong to that workspace.
- **Plan gate:** everything except `/me`, `/auth/*` and `/billing*` returns `402` when `workspace.plan == "none"`.

---

## 3. Endpoints

### Auth

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/me` | | `Me` or 401 |
| POST | `/auth/magic-link` | `{ email }` | 204. Emails a one-time link to `GET /api/auth/magic-link/verify?token=...` (15 min, single use) |
| GET | `/auth/magic-link/verify?token=` | | Sets cookie, `302 /` |
| GET | `/auth/google/start` | | `302` to Google OAuth (scopes: `openid email profile`) |
| GET | `/auth/github/start` | | `302` to GitHub OAuth (`read:user user:email`) |
| GET | `/auth/{google,github}/callback` | | Sets cookie, `302 /` |
| POST | `/auth/logout` | | 204, clears cookie |

On any sign-in failure, redirect to `/login?error=<message>`; the page shows it. First sign-in creates the user **and** a workspace (name from email domain, e.g. "acme.com"), `plan: "none"`.

```ts
Me = {
  user: { id, email, name | null },
  workspace: { id, name, plan: "none" | "cloud" | "enterprise" }
}
```

### Connections (cloud accounts)

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/connections` | | `Connection[]` |
| GET | `/connections/gdrive/start` | | `302` Google OAuth: `https://www.googleapis.com/auth/drive.readonly`, `access_type=offline`, `prompt=consent` |
| GET | `/connections/dropbox/start` | | `302` Dropbox OAuth 2 PKCE: `token_access_type=offline`, scopes `files.metadata.read files.content.read` |
| GET | `/connections/gcs/start` | | `302` Google OAuth: `https://www.googleapis.com/auth/devstorage.read_only` |
| GET | `/connections/{provider}/callback` | | Store tokens (encrypted), `302 /connections` (or `/connections?error=...`) |
| GET | `/connections/s3/setup` | | `S3Setup`: a per-workspace `external_id` plus the two IAM policy JSONs to show the user |
| POST | `/connections/s3` | `{ role_arn, region }` | `Connection`. **Verify** with `sts:AssumeRole` (with the external id) before saving; on failure return 400 with a clear reason |
| DELETE | `/connections/{id}` | | 204. Revoke tokens where the provider supports it; delete its sources and their caches |
| GET | `/connections/{id}/browse?parent=` | | `BrowseItem[]` children of `parent` (omit for the root). Folders only for Drive/Dropbox; bucket then prefixes for S3/GCS |

```ts
Connection = { id, provider: "gdrive"|"dropbox"|"s3"|"gcs", status: "connected"|"error",
               account_label /* email, role name or project */, created_at }
BrowseItem = { id, name, uri, has_children }
// uri formats: gdrive://<folder_id>  dropbox:///<path>  s3://<bucket>/<prefix>  gs://<bucket>/<prefix>
S3Setup = { external_id, aws_account_id /* ours */, trust_policy /* JSON string */, permissions_policy /* JSON string */ }
```

Set `status: "error"` when a refresh fails (token revoked). The UI then shows "Needs reconnect".

### Sources (connected folders)

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/sources` | | `Source[]` |
| POST | `/sources` | `{ connection_id, uri, name, include_subfolders, schedule }` | `Source`. Kick off a first sync in the background |
| DELETE | `/sources/{id}` | | 204. Delete its cache; never touch the user's files |

```ts
Source = { id, connection_id, provider, name, uri, include_subfolders,
           schedule: "manual"|"hourly"|"daily", file_count, quarantined_count,
           last_sync_at | null, status: "ok"|"warning"|"error" }
```

A **source sync** = run the engine over the source (warm the cache), update `file_count`, and record failures in quarantine (below). `status` is `warning` if anything is quarantined, `error` if the sync itself failed.

### Query

| Method | Path | Body | Returns |
|---|---|---|---|
| POST | `/query` | `{ query }` | `QueryResult` (the `shale serve` `/query` response, unchanged) |

What the API does:
1. Check session and plan.
2. **Allowlist sources:** every `source("...")` URI in the query must be one of this workspace's sources (or inside one). Reject local paths (`./`, `/`, `file:`), raw `postgres://` and anything else with 400. This is the main tenant-isolation check; see §5.
3. Get fresh credentials for each provider the query uses (refresh OAuth tokens; `AssumeRole` for S3).
4. `POST http://127.0.0.1:8080/query` with `{ query, gdrive_token, dropbox_token, gcs_token, s3_auth }` and this workspace's cache dir (see engine changes).
5. Return the engine's JSON. Pass engine errors through as 400 `{ error }`.
6. Count it for usage (`queries_run`), and add any `quarantined` entries to the quarantine table.

```ts
QueryResult = {
  columns: { name, type }[],
  rows: Record<string, unknown>[],          // includes "_provenance" when WITH PROVENANCE
  verifications: { source_uri, sheet_name, rows_extracted, rows_skipped, checks_passed, warnings[] }[],
  quarantined: { source_uri, reason }[],
  stats: { files_scanned, sheets_processed, cache_hits, template_hits, plans_synthesized,
           rows_written, sink_skipped, quarantined_count, elapsed_ms }
}
```

Add a timeout (e.g. 60 s) and a row cap for the browser (e.g. 10,000 rows; say so in `error` if exceeded).

### Saved queries

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/saved-queries` | | `SavedQuery[]` newest first |
| POST | `/saved-queries` | `{ name, query }` | `SavedQuery` |
| PUT | `/saved-queries/{id}` | `{ name, query }` | `SavedQuery` |

```ts
SavedQuery = { id, name, query, updated_at }
```

### Syncs, quarantine, destinations

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/syncs/summary` | | `SyncSummary` |
| POST | `/syncs/run` | | 204. Queue a sync of every source and a run of every destination |
| GET | `/quarantine` | | `QuarantineItem[]` (current, unresolved) |
| POST | `/quarantine/{id}/rerun` | | `{ ok: true }` if the file now passes (remove it), else `{ ok: false, reason }` |
| GET | `/destinations` | | `Destination[]` |
| POST | `/destinations` | see below | `Destination` |
| POST | `/destinations/{id}/run` | | `Destination` (updated after the run) |
| DELETE | `/destinations/{id}` | | 204. Never drops the user's table |

```ts
SyncSummary = { files_synced, source_count, quarantined, last_run_at | null, next_run_at | null }
QuarantineItem = { id, source_id, file /* file name */, source_uri, reason /* engine text, e.g. "R4:C2 ..." */, seen_at }
Destination = { id, kind: "postgres"|"parquet"|"csv", label /* "postgres · fin.invoices" */,
                saved_query_id, saved_query_name, mode: "replace"|"append"|"sync",
                schedule: "manual"|"hourly"|"daily", last_run_at | null,
                last_result | null /* "412 rows, unchanged" */, status: "ok"|"warning"|"error" }
// POST /destinations body:
{ saved_query_id, kind: "postgres", connection_string, table, mode, schedule }
```

Creating a Postgres destination: test the connection first (400 with the driver's message if it fails), store `connection_string` **encrypted**, never return it. A run = the saved query + `INTO postgres("<conn>", table = "<table>", mode = "<mode>")`, executed by the engine. STRICT failures write nothing (engine already guarantees this) and become quarantine items.

### Billing (Stripe)

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/billing` | | `Billing` (allowed without a plan) |
| POST | `/billing/checkout` | | `{ url }` Stripe Checkout session for the Cloud price ($99/mo), `success_url=https://dashboard.shaledb.com/`, `cancel_url=.../billing` |
| POST | `/billing/portal` | | `{ url }` Stripe Customer Portal (card, cancel/resume, receipts) |
| POST | `/stripe/webhook` | Stripe event | Verify signature. On `checkout.session.completed` / `customer.subscription.updated|deleted` set `workspace.plan` and period fields |

```ts
Billing = { plan, price_cents, interval: "month", renews_at | null, cancel_at_period_end,
            card: { brand, last4 } | null,
            usage: { files_processed, queries_run, sources, members },
            invoices: { id, date, amount_cents, status: "paid"|"open"|"void", pdf_url }[] }
```

`usage` is for the current calendar month. Card and invoices can come straight from the Stripe API (cache briefly).

---

## 4. Database schema (control plane)

```sql
users           (id, email unique, name, created_at)
auth_identities (id, user_id, provider /* google|github|email */, subject, unique(provider, subject))
sessions        (id /* random 32B, cookie value hashed */, user_id, workspace_id, expires_at, created_at)
magic_links     (token_hash, email, expires_at, used_at)
workspaces      (id, name, plan /* none|cloud|enterprise */, stripe_customer_id, stripe_subscription_id,
                 current_period_end, cancel_at_period_end, s3_external_id, created_at)
memberships     (workspace_id, user_id, role /* owner */, primary key(workspace_id, user_id))
cloud_connections (id, workspace_id, provider, account_email_or_label,
                 refresh_token_enc, access_token_enc, expires_at, role_arn, region, status, created_at)
sources         (id, workspace_id, connection_id, name, uri, include_subfolders, schedule,
                 file_count, last_sync_at, status, created_at)
saved_queries   (id, workspace_id, name, query, updated_at)
destinations    (id, workspace_id, saved_query_id, kind, target_label, connection_string_enc, table_name,
                 mode, schedule, last_run_at, last_result, status, created_at)
quarantine      (id, workspace_id, source_id, file, source_uri, reason, seen_at, resolved_at)
usage_events    (id, workspace_id, kind /* query|file_processed */, count, at)
```

---

## 5. Security must-haves

1. **Tenant isolation in the engine.** `shale serve` today has one cache dir and can read any local path. In hosted mode a user must never be able to read another workspace's cache or the server's disk. Enforce both: the URI allowlist in `/query` (§3) **and** the engine changes below.
2. **Encrypt secrets at rest** (OAuth refresh/access tokens, Postgres connection strings) with AES-256-GCM, per-row random nonce. Never return them to the browser or write them to logs.
3. **`shale serve` binds to 127.0.0.1 only.** Nothing public talks to it.
4. **CSRF:** cookie is `SameSite=Lax`; additionally require `Content-Type: application/json` on every POST/PUT/DELETE.
5. **OAuth `state`** parameter on every flow (and PKCE for Dropbox); validate the callback against it.
6. **S3:** only `AssumeRole` with the workspace's `ExternalId`; never accept long-lived access keys.
7. Rate-limit `/auth/magic-link` and `/query` per user.

---

## 6. Engine changes the backend depends on (`crates/`)

From the connector spec, plus what hosting needs:

- `crates/shale-connectors/src/cloud.rs`
  - Add `gcs_token: Option<String>` and `s3_auth: Option<S3Auth { access_key, secret_key, session_token, region }>` to `CloudAuth`.
  - Support `gs://` (GCS JSON API `storage/v1/b/{bucket}/o?prefix=` + media download) and `s3://` (`ListObjectsV2` + `GetObject`, SigV4 via `hmac` + `sha2`, or `aws-sdk-s3`) in `is_remote_uri` / `resolve_remote_entries`.
  - Recurse subfolders: use `discover_entries(&dir.to_string_lossy())` instead of `format!("{}/*", dir.display())`, and recurse folder IDs in `sync_gdrive` / `sync_dropbox`.
- `crates/shale-cli/src/server.rs`
  - Add `gcs_token` and `s3_auth` to `QueryPayload`, `InspectPayload`, `VerifyPayload` and `merge_auth`; report `"gcs"` and `"s3"` in `GET /connectors`.
  - **New:** a `workspace` (or `cache_dir`) field on each payload so one server can keep each workspace's cache under `/data/workspaces/<id>`, or run one `shale serve` per workspace. Either way, no shared cache between workspaces.
  - **New:** a `--cloud-only` flag (hosted mode) that rejects local paths and `file:` URIs in `source(...)`, and allows `postgres://` only for `INTO` sinks, not as a query source.

---

## 7. Running it together locally

```bash
# terminal 1: engine
cargo run --release --bin shale -- serve --addr 127.0.0.1:8080
# terminal 2: your API on :8787 (talks to the engine on :8080)
# terminal 3: dashboard against the real API
cd dashboard && cp .env.example .env && sed -i 's/PUBLIC_MOCK=1/PUBLIC_MOCK=0/' .env && npm i && npm run dev
```

The dev server proxies `/api` to `API_PROXY` (default `http://localhost:8787`). Without a backend, leave `PUBLIC_MOCK=1` and everything runs on mock data.

## 8. Done when

- [ ] Sign in with Google, GitHub and magic link; first sign-in creates a workspace on `plan: "none"`.
- [ ] Stripe checkout flips the workspace to `cloud`; portal cancel flips it back at period end.
- [ ] Drive, Dropbox, GCS connect via OAuth; S3 connects via role + external id; browse works for all four.
- [ ] Adding a source syncs it; failures show in quarantine; Re-run clears fixed files.
- [ ] `/query` only reads the workspace's own sources and returns the engine's JSON.
- [ ] A Postgres destination runs on its schedule and writes nothing when a check fails.
- [ ] No secret ever appears in a response or a log line.
