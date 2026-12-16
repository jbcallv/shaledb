# ShaleDB Self-Hosted Deployment & Security Architecture

**Your files never leave your environment.**

ShaleDB compiles into a single self-contained binary (`shale`) with zero external model calls in the query path, zero telemetry, and zero file uploads to third-party SaaS APIs. Deploy inside your AWS/GCP/Azure VPC, an on-prem server, or an air-gapped network.

---

## 1. Security Model at a Glance

| Control | Guarantee |
| :--- | :--- |
| **Zero Data Egress** | All parsing (`.xlsx`, `.xls`, `.pdf`, `.docx`, `.csv`, OCR), `TotalCheck` proofs, and DataFusion SQL run locally inside your process/container. `$0` LLM API calls on query execution. |
| **Read-Only Source Access** | Connectors (`S3`, `SharePoint / OneDrive`, `Google Drive`, `Dropbox`, `GCS`, network file shares) only require read scopes (`s3:GetObject`, `drive.readonly`, Graph `Files.Read.All`). ShaleDB never mutates or deletes source files. |
| **Per-Workspace Isolation** | Each workspace gets an isolated `/data/workspaces/<id>/` catalog & Parquet cache (`redb`). Hosted mode (`--cloud-only`) blocks local host paths (`./`, `/`, `file:`) and restricts `postgres://` to `INTO` destinations. |
| **Encrypted Credentials & Postgres RLS** | OAuth refresh tokens and destination Postgres strings are encrypted at rest with **AES-256-GCM** (per-row random nonce). Control-plane Postgres enforces `FORCE ROW LEVEL SECURITY` on all tables. S3 uses short-lived **STS `AssumeRole` + `ExternalId`**. |
| **SSRF & Traversal Guards** | `INTO postgres(...)` rejects private/loopback/link-local IP targets in hosted mode. Cloud URIs reject `..` traversal segments; all SQL identifiers pass strict quoting validation. |
| **Deterministic Audit Trail** | Every extracted row can emit `_provenance` (`source_uri`, `sheet`, exact `R:C` coordinates, `content_hash`) and `TotalCheck` proves `SUM(line_items) == TOTAL` before writing a single row to Postgres. |

---

## 2. Deployment Options

### Option A: Single Binary / Python CLI (VPC or Workstation)

Download a prebuilt binary from [GitHub Releases](https://github.com/jbcallv/shaledb/releases) or install via `pip`:

```zsh
pip install shaledb
shale query 'FROM source("/mnt/finance-share/**/*.xlsx") MODE QUARANTINE EXTRACT *'
```

### Option B: Docker Container (`ghcr.io/jbcallv/shaledb`)

Mount your network share / volume read-only (`:ro`) and keep cache storage on an encrypted volume (`/data`):

```zsh
docker run --rm -v /mnt/finance:/data/src:ro -v shale_cache:/cache \
  ghcr.io/jbcallv/shaledb query \
  --cache-dir /cache \
  'FROM source("/data/src/**/*.xlsx") MODE STRICT EXTRACT { vendor: STRING, amount: CURRENCY } WITH PROVENANCE'
```

To run the internal HTTP API + Control Plane inside your private VPC:

```zsh
docker run -d -p 8787:8787 \
  -v shale_data:/data \
  -e SHALE_CACHE_DIR=/data \
  -e DATABASE_URL="postgres://...?sslmode=require" \
  -e TOKEN_ENC_KEY="<32-byte-hex-or-base64>" \
  -e SESSION_SECRET="<random-32-byte-secret>" \
  ghcr.io/jbcallv/shaledb
```

`shale serve --cloud-only` binds strictly to `127.0.0.1:8080` inside the container, behind `shale cloud` on `$PORT`.

---

## 3. Enterprise Connector Scopes (Read-Only)

| Source | URI Scheme | Recommended Minimum Permission |
| :--- | :--- | :--- |
| **Network Share / NAS** | `/mnt/share/...` | OS read-only mount (`:ro`) |
| **Amazon S3** | `s3://bucket/prefix` | IAM Role with `s3:ListBucket`, `s3:GetObject` + `ExternalId` trust policy |
| **SharePoint / OneDrive** | `sharepoint://sites/<id>/...`, `onedrive:///...` | Microsoft Graph `Files.Read.All` / `Sites.Read.All` |
| **Google Drive** | `gdrive://<folder_id>` | `https://www.googleapis.com/auth/drive.readonly` |
| **Google Cloud Storage** | `gs://bucket/prefix` | `https://www.googleapis.com/auth/devstorage.read_only` |
| **Dropbox** | `dropbox:///folder` | `files.metadata.read files.content.read` |

---

## 4. Audit & Verification Guarantees

1. **Content-Addressed Caching:** Files are fingerprinted with `blake3`. Stale or modified files automatically invalidate their Arrow/Parquet cache entry on the next query.
2. **Quarantine Instead of Silent Corruption:** Under `MODE QUARANTINE`, malformed sheets or failed `TotalCheck` proofs never reach Postgres `INTO` tables — they are recorded with exact file URI, sheet, and reason for review.
3. **Full Line-to-Cell Provenance:** Appending `WITH PROVENANCE` binds every aggregated or synced row to its origin file, tab, row/column coordinates, and file hash for auditor sign-off.
