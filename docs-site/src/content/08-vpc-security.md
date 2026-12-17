---
title: VPC and on-prem security
slug: vpc-security
section: Deployment and API
order: 8
description: Self-hosted VPC/on-prem deployment, read-only connectors, zero data egress, and verification audit guarantees.
---

# Self-hosted VPC and on-prem security

**Your files never leave your environment.**

ShaleDB compiles into a single native binary (`shale`) with zero external model calls in the query path, zero telemetry, and zero file uploads to external SaaS APIs. Deploy inside your AWS/GCP/Azure VPC, on-prem server, or an air-gapped network.

## 1. Security model at a glance

| Control | Guarantee |
| :--- | :--- |
| **Zero Data Egress** | All parsing (`.xlsx`, `.xls`, `.pdf`, `.docx`, `.csv`, OCR), `TotalCheck` proofs, and DataFusion SQL run locally inside your process/container. `$0` LLM API calls during execution. |
| **Read-Only Source Access** | Connectors (`S3`, `SharePoint / OneDrive`, `Google Drive`, `Dropbox`, `GCS`, network file shares) only require read scopes. ShaleDB never modifies source files. |
| **Per-Workspace Isolation** | Each workspace keeps an isolated `/data/workspaces/<id>/` catalog & Parquet cache (`redb`). Hosted mode (`--cloud-only`) blocks local host paths and restricts `postgres://` to `INTO` destinations. |
| **Encrypted Credentials & Postgres RLS** | OAuth tokens and destination Postgres strings use **AES-256-GCM** encryption at rest. Control-plane Postgres enforces `FORCE ROW LEVEL SECURITY`. S3 uses **STS `AssumeRole` + `ExternalId`**. |
| **SSRF & Traversal Guards** | Hosted `INTO postgres(...)` blocks private/loopback/link-local targets; cloud URIs reject `..` traversal segments; SQL identifiers pass strict quoting validation. |
| **Deterministic Audit Trail** | Every extracted row can emit `_provenance` (`source_uri`, `sheet`, exact `R:C` cell, `content_hash`) and `TotalCheck` verifies `SUM(line_items) == TOTAL` before writing rows. |

## 2. Quick VPC deployment

### CLI / Python

```zsh
pip install shaledb
shale query 'FROM source("/mnt/finance-share/**/*.xlsx") MODE QUARANTINE EXTRACT *'
```

### Read-only Docker container

```zsh
docker run --rm -v /mnt/finance:/data/src:ro -v shale_cache:/cache \
  ghcr.io/jbcallv/shaledb query \
  --cache-dir /cache \
  'FROM source("/data/src/**/*.xlsx") MODE STRICT EXTRACT { vendor: STRING, amount: CURRENCY } WITH PROVENANCE'
```

## 3. Enterprise connector scopes (read-only)

| Source | URI Scheme | Minimum Scope |
| :--- | :--- | :--- |
| **Network Share / NAS** | `/mnt/share/...` | OS read-only mount (`:ro`) |
| **Amazon S3** | `s3://bucket/prefix` | `s3:ListBucket`, `s3:GetObject` (`AssumeRole` + `ExternalId`) |
| **SharePoint / OneDrive** | `sharepoint://sites/<id>/...`, `onedrive:///...` | Microsoft Graph `Files.Read.All` / `Sites.Read.All` |
| **Google Drive** | `gdrive://<folder_id>` | `drive.readonly` |
| **Google Cloud Storage** | `gs://bucket/prefix` | `devstorage.read_only` |
| **Dropbox** | `dropbox:///folder` | `files.metadata.read files.content.read` |
