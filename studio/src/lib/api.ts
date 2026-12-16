export interface SheetPreview {
  name: string;
  rows: number;
  cols: number;
  template_id: string;
  preview: string[][];
}

export interface InspectedFile {
  path: string;
  format: string;
  size_bytes: number;
  sheets: SheetPreview[];
}

export interface VerificationReport {
  source_uri: string;
  sheet_name: string;
  rows_extracted: number;
  rows_skipped: number;
  checks_passed: number;
  warnings: string[];
}

export interface QueryStats {
  files_scanned: number;
  sheets_processed: number;
  cache_hits: number;
  template_hits: number;
  plans_synthesized: number;
  elapsed_ms: number;
}

export interface QueryResponse {
  columns: { name: string; type: string }[];
  rows: Record<string, unknown>[];
  verifications: VerificationReport[];
  stats: QueryStats;
}

export interface ConnectorStatus {
  local: boolean;
  postgres: boolean;
  http: boolean;
  gdrive: boolean;
  dropbox: boolean;
  ocr: string;
}

export interface CloudTokens {
  gdrive_token?: string;
  dropbox_token?: string;
}

async function postJson<T>(baseUrl: string, path: string, body: unknown): Promise<T> {
  const res = await fetch(`${baseUrl}${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body)
  });
  const data = await res.json();
  if (!res.ok) {
    throw new Error(data.error || `HTTP ${res.status}`);
  }
  return data as T;
}

export async function checkHealth(baseUrl: string): Promise<boolean> {
  try {
    const res = await fetch(`${baseUrl}/health`);
    return res.ok;
  } catch {
    return false;
  }
}

export async function fetchConnectors(baseUrl: string): Promise<ConnectorStatus> {
  const res = await fetch(`${baseUrl}/connectors`);
  return res.json();
}

export async function inspectSource(
  baseUrl: string,
  pattern: string,
  tokens: CloudTokens
): Promise<{ files: InspectedFile[] }> {
  return postJson(baseUrl, '/inspect', { pattern, ...tokens });
}

export async function runShaleQuery(
  baseUrl: string,
  query: string,
  tokens: CloudTokens
): Promise<QueryResponse> {
  return postJson(baseUrl, '/query', { query, ...tokens });
}
