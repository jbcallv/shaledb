// Typed client for the ShaleDB Cloud backend. Every endpoint here is specified in BACKEND.md.
// With PUBLIC_MOCK unset or "1", calls are answered from ./mock.ts so the UI runs with no backend.
import { env } from '$env/dynamic/public';
import { goto } from '$app/navigation';
import { mock } from './mock';

export const MOCK = (env.PUBLIC_MOCK ?? '1') !== '0';

// ---------- Types (mirror BACKEND.md) ----------
export type Provider = 'gdrive' | 'dropbox' | 's3' | 'gcs' | 'local';
export type Plan = 'none' | 'cloud' | 'enterprise';
export type Status = 'ok' | 'warning' | 'error';

export interface Me {
  user: { id: string; email: string; name: string | null };
  workspace: { id: string; name: string; plan: Plan };
}

export interface Connection {
  id: string;
  provider: Provider;
  status: 'connected' | 'error';
  account_label: string; // email, IAM role name or GCS project
  created_at: string;
}

export interface BrowseItem {
  id: string;
  name: string;
  uri: string; // gdrive://<id> | dropbox:///path | s3://bucket/prefix | gs://bucket/prefix
  has_children: boolean;
}

export interface Source {
  id: string;
  connection_id: string;
  provider: Provider;
  name: string;
  uri: string;
  include_subfolders: boolean;
  schedule: 'manual' | 'hourly' | 'daily';
  file_count: number;
  quarantined_count: number;
  last_sync_at: string | null;
  status: Status;
}

export interface QueryResult {
  columns: { name: string; type: string }[];
  rows: Record<string, unknown>[];
  result_sets?: {
    name: string;
    columns: { name: string; type: string }[];
    rows: Record<string, unknown>[];
  }[];
  verifications: {
    source_uri: string;
    sheet_name: string;
    rows_extracted: number;
    rows_skipped: number;
    checks_passed: number;
    warnings: string[];
  }[];
  quarantined: { source_uri: string; reason: string }[];
  stats: {
    files_scanned: number;
    rows_written: number;
    quarantined_count: number;
    elapsed_ms: number;
    [k: string]: number;
  };
}

export interface SavedQuery {
  id: string;
  name: string;
  query: string;
  updated_at: string;
}

export interface SyncSummary {
  files_synced: number;
  source_count: number;
  quarantined: number;
  last_run_at: string | null;
  next_run_at: string | null;
}

export interface QuarantineItem {
  id: string;
  source_id: string;
  file: string;
  source_uri: string;
  reason: string;
  seen_at: string;
}

export interface Destination {
  id: string;
  kind: 'postgres' | 'parquet' | 'csv';
  label: string; // e.g. "postgres · fin.invoices"
  saved_query_id: string;
  saved_query_name: string;
  mode: 'replace' | 'append' | 'sync';
  schedule: 'manual' | 'hourly' | 'daily';
  last_run_at: string | null;
  last_result: string | null; // "412 rows, unchanged"
  status: Status;
}

export interface Billing {
  plan: Plan;
  price_cents: number;
  interval: 'month';
  renews_at: string | null;
  cancel_at_period_end: boolean;
  card: { brand: string; last4: string } | null;
  usage: { files_processed: number; queries_run: number; sources: number; members: number };
  invoices: { id: string; date: string; amount_cents: number; status: 'paid' | 'open' | 'void'; pdf_url: string }[];
}

export interface S3Setup {
  external_id: string;
  aws_account_id: string;
  trust_policy: string;
  permissions_policy: string;
}

export type ShaleDataType = 'String' | 'Int' | 'Float' | 'Currency' | 'Date' | 'Bool';

export interface SchemaColumn {
  name: string;
  dtype: ShaleDataType;
  nullable: boolean;
  source_hint?: string | null;
}

export interface TemplateCluster {
  template_id: string;
  file_count: number;
  sample_file: string;
  sheet_name: string;
  columns: SchemaColumn[];
  headers_preview: string[];
}

export interface SchemasResult {
  clusters: TemplateCluster[];
}

export interface InspectSheet {
  name: string;
  rows: number;
  cols: number;
  template_id: string;
  preview: string[][];
}

export interface InspectFile {
  path: string;
  format: string;
  size_bytes: number;
  sheets: InspectSheet[];
}

export interface InspectResult {
  files: InspectFile[];
}

export interface VerifyResult {
  reports: QueryResult['verifications'];
}

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

// ---------- Transport ----------
async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  if (MOCK) return mock<T>(method, path, body);
  const res = await fetch(`/api${path}`, {
    method,
    credentials: 'include',
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    body: body ? JSON.stringify(body) : undefined
  });
  if (res.status === 401) {
    if (!location.pathname.startsWith('/login')) goto('/login');
    throw new ApiError(401, 'Signed out');
  }
  if (res.status === 402) {
    if (!location.pathname.startsWith('/billing')) goto('/billing');
    const data = await res.json().catch(() => ({}));
    throw new ApiError(402, (data as { error?: string }).error ?? 'Active Shale Cloud plan required');
  }
  if (res.status === 204) return undefined as T;
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new ApiError(res.status, (data as { error?: string }).error ?? `Request failed (${res.status})`);
  return data as T;
}

/** Full-page redirects (OAuth starts). In mock mode they just go to the next screen. */
export function redirectTo(path: string, mockTarget = '/') {
  if (MOCK) return goto(mockTarget);
  location.href = `/api${path}`;
}

// ---------- Endpoints ----------
export const api = {
  me: () => call<Me>('GET', '/me'),
  sendMagicLink: (email: string) => call<void>('POST', '/auth/magic-link', { email }),
  logout: () => call<void>('POST', '/auth/logout'),

  connections: () => call<Connection[]>('GET', '/connections'),
  deleteConnection: (id: string) => call<void>('DELETE', `/connections/${id}`),
  browse: (connectionId: string, parent?: string) =>
    call<BrowseItem[]>('GET', `/connections/${connectionId}/browse${parent ? `?parent=${encodeURIComponent(parent)}` : ''}`),
  s3Setup: () => call<S3Setup>('GET', '/connections/s3/setup'),
  connectS3: (role_arn: string, region: string) => call<Connection>('POST', '/connections/s3', { role_arn, region }),

  sources: () => call<Source[]>('GET', '/sources'),
  addSource: (b: { connection_id: string; uri: string; name: string; include_subfolders: boolean; schedule: Source['schedule'] }) =>
    call<Source>('POST', '/sources', b),
  deleteSource: (id: string) => call<void>('DELETE', `/sources/${id}`),

  query: (query: string) => call<QueryResult>('POST', '/query', { query }),
  schemas: (uri: string) => call<SchemasResult>('POST', '/schemas', { uri }),
  inspect: (uri: string) => call<InspectResult>('POST', '/inspect', { uri }),
  verify: (uri: string, schema: string) => call<VerifyResult>('POST', '/verify', { uri, schema }),
  savedQueries: () => call<SavedQuery[]>('GET', '/saved-queries'),
  saveQuery: (name: string, query: string, id?: string) =>
    call<SavedQuery>(id ? 'PUT' : 'POST', id ? `/saved-queries/${id}` : '/saved-queries', { name, query }),

  syncSummary: () => call<SyncSummary>('GET', '/syncs/summary'),
  runAll: () => call<void>('POST', '/syncs/run'),
  quarantine: () => call<QuarantineItem[]>('GET', '/quarantine'),
  rerun: (id: string) => call<{ ok: boolean; reason?: string }>('POST', `/quarantine/${id}/rerun`),
  destinations: () => call<Destination[]>('GET', '/destinations'),
  createDestination: (b: {
    saved_query_id: string;
    kind: 'postgres';
    connection_string: string;
    table: string;
    mode: Destination['mode'];
    schedule: Destination['schedule'];
  }) => call<Destination>('POST', '/destinations', b),
  deleteDestination: (id: string) => call<void>('DELETE', `/destinations/${id}`),
  runDestination: (id: string) => call<Destination>('POST', `/destinations/${id}/run`),

  billing: () => call<Billing>('GET', '/billing'),
  checkout: () => call<{ url: string }>('POST', '/billing/checkout'),
  portal: () => call<{ url: string }>('POST', '/billing/portal')
};

// ---------- Formatting helpers ----------
export function ago(iso: string | null): string {
  if (!iso) return 'never';
  const s = Math.round((Date.now() - new Date(iso).getTime()) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} hr ago`;
  return new Date(iso).toLocaleDateString();
}
export const money = (cents: number) => `$${(cents / 100).toFixed(2)}`;
export const providerName: Record<Provider, string> = {
  gdrive: 'Google Drive',
  dropbox: 'Dropbox',
  s3: 'Amazon S3',
  gcs: 'Google Cloud Storage',
  local: 'Local Disk'
};
