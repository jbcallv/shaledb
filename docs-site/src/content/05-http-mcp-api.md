---
title: HTTP API and MCP server
slug: api
section: Deployment and API
order: 5
description: Embed ShaleDB behind web apps, backend services, and AI agents over HTTP JSON or stdio MCP.
---

# HTTP API and MCP server

Start the persistent server to keep the `redb` catalog and DataFusion runtime warm:

```zsh
./target/release/shale serve --addr 127.0.0.1:8080
```

## Endpoints

### `GET /health`
Returns server health and version:
```json
{ "status": "ok", "version": "0.1.2" }
```

### `GET /connectors`
Reports active capabilities (`local`, `postgres`, `http`, `gdrive`, `dropbox`, `gcs`, `s3`, `ocr`).

### `POST /inspect`
Discovers matching files, sheet dimensions, `template_id` fingerprints, and the first 15 rows per sheet:

```zsh
curl -s http://127.0.0.1:8080/inspect \
  -H "Content-Type: application/json" \
  -d '{"pattern":"./test_data/*.xlsx"}'
```

### `POST /schemas`
Clusters a directory or glob by `template_id` and returns each distinct inferred layout schema and file count without reading every file manually:

```zsh
curl -s http://127.0.0.1:8080/schemas \
  -H "Content-Type: application/json" \
  -d '{"pattern":"./test_data"}'
```

### `POST /verify`
Runs structural synthesis and `STRICT` `TotalCheck` proofs without executing an analytical query:

```zsh
curl -s http://127.0.0.1:8080/verify \
  -H "Content-Type: application/json" \
  -d '{"pattern":"./test_data/invoice*.xlsx","schema":"details:STRING?,amount:CURRENCY"}'
```

### `POST /query`
Executes a `ShaleQL` query and returns typed columns, rows, verification reports, and latency stats:

```zsh
curl -s http://127.0.0.1:8080/query \
  -H "Content-Type: application/json" \
  -d '{
    "query": "FROM source(\"./test_data/invoice*.xlsx\") AS inv MODE STRICT WHERE inv.details IS NOT NULL EXTRACT { bill_to: STRING, amount: CURRENCY }"
  }'
```

Optional fields on `/inspect`, `/schemas`, `/verify`, and `/query`:
* `"workspace"`: isolates per-tenant caches under `.shale_cache/workspaces/<id>/`
* `"gdrive_token"`: per-request Google Drive OAuth token
* `"dropbox_token"`: per-request Dropbox access token
* `"gcs_token"`: per-request Google Cloud Storage OAuth token
* `"s3_auth"`: per-request `{ "access_key", "secret_key", "session_token", "region" }` credentials

> [!TIP]
> Want a UI for connecting Drive/Dropbox/S3/GCS, browsing quarantine, and scheduling Postgres syncs? Open [dashboard.shaledb.com](https://dashboard.shaledb.com) or run `shale cloud --local` against `dashboard/`.

## TypeScript / backend API client

```ts
export async function queryShale(query: string) {
  const res = await fetch('http://127.0.0.1:8080/query', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ query })
  });
  const data = await res.json();
  if (!res.ok) throw new Error(data.error);
  return data; // { columns, rows, verifications, quarantined, stats }
}
```

Set `SHALE_ENGINE_TOKEN` to require `Authorization: Bearer <token>` on `/connectors`, `/inspect`, `/schemas`, `/verify`, and `/query`. (`GET /health` remains open for container healthchecks.)

## Stdio MCP server (for AI agents)

Add `shale mcp` to Claude Desktop, Cursor, or any MCP client to expose five read-oriented tools (`shale_query`, `shale_schemas`, `shale_inspect`, `shale_verify`, `shale_connectors`):

```json
{
  "mcpServers": {
    "shaledb": {
      "command": "/path/to/shaledb/target/release/shale",
      "args": ["mcp"]
    }
  }
}
```

By default, `shale mcp` enforces read-only execution (`INTO` sinks blocked unless `SHALE_MCP_ALLOW_WRITE=1`) and blocks `http://`/`https://`/`postgres://` source URIs (`SHALE_MCP_ALLOW_NETWORK=1` to enable). Set `SHALE_MCP_ROOT=/path/to/folder` to confine local file reads to a single directory tree.
