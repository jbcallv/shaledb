// In-memory stand-in for the backend so the dashboard runs with `npm run dev` and no server.
// Shapes match BACKEND.md exactly; delete nothing here when the real API lands, just set PUBLIC_MOCK=0.
const minsAgo = (m: number) => new Date(Date.now() - m * 60_000).toISOString();
const minsAhead = (m: number) => new Date(Date.now() + m * 60_000).toISOString();

const db = {
  me: {
    user: { id: 'u_1', email: 'rachel@meridianops.com', name: 'Rachel Chen' },
    workspace: { id: 'w_1', name: 'Meridian Logistics', plan: 'cloud' }
  },
  connections: [
    { id: 'c_1', provider: 'gdrive', status: 'connected', account_label: 'rachel@meridianops.com', created_at: minsAgo(9000) },
    { id: 'c_2', provider: 'dropbox', status: 'connected', account_label: 'ap@meridianops.com', created_at: minsAgo(8000) },
    { id: 'c_3', provider: 's3', status: 'connected', account_label: 'role/shale-read', created_at: minsAgo(7000) }
  ] as any[],
  sources: [
    { id: 's_1', connection_id: 'c_1', provider: 'gdrive', name: 'Vendor invoices', uri: 'gdrive://1FaVendorInvoices', include_subfolders: true, schedule: 'hourly', file_count: 412, quarantined_count: 0, last_sync_at: minsAgo(4), status: 'ok' },
    { id: 's_2', connection_id: 'c_1', provider: 'gdrive', name: 'Contracts', uri: 'gdrive://9QbContracts', include_subfolders: true, schedule: 'daily', file_count: 58, quarantined_count: 0, last_sync_at: minsAgo(4), status: 'ok' },
    { id: 's_3', connection_id: 'c_2', provider: 'dropbox', name: 'Receipts', uri: 'dropbox:///Receipts', include_subfolders: true, schedule: 'hourly', file_count: 626, quarantined_count: 2, last_sync_at: minsAgo(12), status: 'warning' },
    { id: 's_4', connection_id: 'c_3', provider: 's3', name: 'Ledger exports', uri: 's3://meridian-ap/exports', include_subfolders: false, schedule: 'daily', file_count: 88, quarantined_count: 1, last_sync_at: minsAgo(60), status: 'warning' }
  ] as any[],
  saved: [
    { id: 'q_1', name: 'march_vendors', query: 'FROM source("gdrive://1FaVendorInvoices")\nMODE STRICT\nWHERE date >= \'2026-03-01\'\nEXTRACT { vendor: STRING, date: DATE, amount: CURRENCY }\nWITH PROVENANCE', updated_at: minsAgo(30) },
    { id: 'q_2', name: 'receipts_clean', query: 'FROM source("dropbox:///Receipts")\nMODE QUARANTINE\nEXTRACT { merchant: STRING, total: CURRENCY }', updated_at: minsAgo(300) }
  ] as any[],
  quarantine: [
    { id: 'x_1', source_id: 's_3', file: 'receipt_scan_88.jpg', source_uri: 'dropbox:///Receipts', reason: 'R4:C2 total: expected CURRENCY, got "TBD"', seen_at: minsAgo(12) },
    { id: 'x_2', source_id: 's_3', file: 'receipt_scan_91.jpg', source_uri: 'dropbox:///Receipts', reason: 'TotalCheck: items $84.10 != total $94.10', seen_at: minsAgo(12) },
    { id: 'x_3', source_id: 's_4', file: 'gl_export_nov.csv', source_uri: 's3://meridian-ap/exports', reason: 'R1208:C5 date: "31/11/2026" is not a date', seen_at: minsAgo(60) }
  ] as any[],
  destinations: [
    { id: 'd_1', kind: 'postgres', label: 'postgres · fin.invoices', saved_query_id: 'q_1', saved_query_name: 'march_vendors', mode: 'sync', schedule: 'hourly', last_run_at: minsAgo(4), last_result: '412 rows, unchanged', status: 'ok' },
    { id: 'd_2', kind: 'parquet', label: 'parquet · s3://meridian-ap/out/receipts', saved_query_id: 'q_2', saved_query_name: 'receipts_clean', mode: 'replace', schedule: 'daily', last_run_at: minsAgo(12), last_result: '624 rows, 2 skipped', status: 'warning' }
  ] as any[]
};

const tree: Record<string, { id: string; name: string; has_children: boolean }[]> = {
  root: [
    { id: 'f_fin', name: 'Finance', has_children: true },
    { id: 'f_con', name: 'Contracts', has_children: false },
    { id: 'f_shr', name: 'Shared with me', has_children: true }
  ],
  f_fin: [
    { id: 'f_inv', name: 'Vendor invoices', has_children: false },
    { id: 'f_pay', name: 'Payroll', has_children: false }
  ],
  f_shr: [{ id: 'f_ops', name: 'Ops reports', has_children: false }]
};

const queryResult = {
  columns: [
    { name: 'vendor', type: 'Utf8' },
    { name: 'date', type: 'Date32' },
    { name: 'amount', type: 'Decimal128(18, 2)' },
    { name: '_provenance', type: 'Utf8' }
  ],
  rows: [
    { vendor: 'Midwest Cold Chain', date: '2026-03-04', amount: 12480.0, _provenance: 'Q1_payables_rev2.xlsx!Sheet1!B14' },
    { vendor: 'Cascade Paper Co.', date: '2026-03-09', amount: 9312.75, _provenance: 'inv_0412.pdf!p1' },
    { vendor: 'Harbor Steel Works', date: '2026-03-15', amount: 7940.0, _provenance: 'harbor_mar.xlsx!Sheet1!D8' },
    { vendor: 'Redwood Packaging', date: '2026-03-22', amount: 11206.25, _provenance: 'redwood_0322.pdf!p2' },
    { vendor: 'Great Lakes Freight', date: '2026-03-28', amount: 7276.5, _provenance: 'greatlakes.xlsx!Sheet1!C21' }
  ],
  verifications: [{ source_uri: 'gdrive://1FaVendorInvoices', sheet_name: 'Sheet1', rows_extracted: 5, rows_skipped: 0, checks_passed: 5, warnings: [] }],
  quarantined: [{ source_uri: 'gdrive://1FaVendorInvoices/draft_freight.xlsx', reason: 'R9:C4 amount: expected CURRENCY, got "see email"' }],
  stats: { files_scanned: 412, sheets_processed: 412, cache_hits: 411, template_hits: 4, plans_synthesized: 0, rows_written: 0, sink_skipped: 0, quarantined_count: 1, elapsed_ms: 9 }
};

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function mock<T>(method: string, path: string, body?: any): Promise<T> {
  await wait(path === '/query' ? 450 : 120);
  const p = path.split('?')[0];
  const r = (v: unknown) => structuredClone(v) as T;

  if (p === '/me') return r(db.me);
  if (p === '/auth/magic-link' || p === '/auth/logout') return undefined as T;
  if (p === '/connections') return r(db.connections);
  if (p.match(/^\/connections\/[^/]+\/browse$/)) {
    const parent = new URLSearchParams(path.split('?')[1] ?? '').get('parent') ?? 'root';
    return r((tree[parent] ?? []).map((f) => ({ ...f, uri: `gdrive://${f.id}` })));
  }
  if (p === '/connections/s3/setup')
    return r({
      external_id: 'shale-7f3c9a21e4b0',
      aws_account_id: '000000000000',
      trust_policy: '{\n  "Version": "2012-10-17",\n  "Statement": [{\n    "Effect": "Allow",\n    "Principal": { "AWS": "arn:aws:iam::000000000000:root" },\n    "Action": "sts:AssumeRole",\n    "Condition": { "StringEquals": { "sts:ExternalId": "shale-7f3c9a21e4b0" } }\n  }]\n}',
      permissions_policy: '{\n  "Version": "2012-10-17",\n  "Statement": [{\n    "Effect": "Allow",\n    "Action": ["s3:ListBucket", "s3:GetObject"],\n    "Resource": ["arn:aws:s3:::YOUR_BUCKET", "arn:aws:s3:::YOUR_BUCKET/*"]\n  }]\n}'
    });
  if (p === '/connections/s3' && method === 'POST') {
    const c = { id: 'c_' + Date.now(), provider: 's3', status: 'connected', account_label: String(body.role_arn).split(':').pop(), created_at: new Date().toISOString() };
    db.connections = db.connections.filter((x) => x.provider !== 's3').concat(c);
    return r(c);
  }
  if (p.startsWith('/connections/') && method === 'DELETE') {
    const id = p.split('/')[2];
    db.connections = db.connections.filter((c) => c.id !== id);
    db.sources = db.sources.filter((s) => s.connection_id !== id);
    return undefined as T;
  }
  if (p === '/sources' && method === 'GET') return r(db.sources);
  if (p === '/sources' && method === 'POST') {
    const conn = db.connections.find((c) => c.id === body.connection_id);
    const s = { id: 's_' + Date.now(), provider: conn?.provider ?? 'gdrive', file_count: 0, quarantined_count: 0, last_sync_at: null, status: 'ok', ...body };
    db.sources.push(s);
    return r(s);
  }
  if (p.startsWith('/sources/') && method === 'DELETE') {
    db.sources = db.sources.filter((s) => s.id !== p.split('/')[2]);
    return undefined as T;
  }
  if (p === '/query') {
    if (!String(body?.query ?? '').trim()) throw Object.assign(new Error('expected {query}'), { status: 400 });
    return r(queryResult);
  }
  if (p === '/schemas') {
    const uri = String(body?.uri ?? '');
    if (!uri) throw Object.assign(new Error('expected {uri}'), { status: 400 });
    return r({
      clusters: [
        {
          template_id: 'tpl_a1b2c3d4e5f6',
          file_count: 340,
          sample_file: 'Q1 vendors.xlsx',
          sheet_name: 'Sheet1',
          headers_preview: ['Vendor Name', 'Invoice Date', 'Total ($)'],
          columns: [
            { name: 'vendor_name', dtype: 'String', nullable: false, source_hint: 'Vendor Name' },
            { name: 'invoice_date', dtype: 'Date', nullable: false, source_hint: 'Invoice Date' },
            { name: 'total', dtype: 'Currency', nullable: false, source_hint: 'Total ($)' }
          ]
        },
        {
          template_id: 'tpl_98f7e6d5c4b3',
          file_count: 72,
          sample_file: 'inv_0412.pdf',
          sheet_name: 'pdf_table_p1',
          headers_preview: ['Bill To', 'Due Date', 'Balance Due'],
          columns: [
            { name: 'bill_to', dtype: 'String', nullable: false, source_hint: 'Bill To' },
            { name: 'due_date', dtype: 'Date', nullable: true, source_hint: 'Due Date' },
            { name: 'balance_due', dtype: 'Currency', nullable: false, source_hint: 'Balance Due' }
          ]
        }
      ]
    });
  }
  if (p === '/inspect') {
    const uri = String(body?.uri ?? '');
    if (!uri) throw Object.assign(new Error('expected {uri}'), { status: 400 });
    return r({
      files: [
        {
          path: 'Q1 vendors.xlsx',
          format: 'Xlsx',
          size_bytes: 18420,
          sheets: [
            {
              name: 'Sheet1',
              rows: 48,
              cols: 4,
              template_id: 'tpl_a1b2c3d4',
              preview: [
                ['MERIDIAN LOGISTICS - VENDOR LEDGER', '', '', ''],
                ['Period: Q1 2026', '', '', ''],
                ['Vendor Name', 'Invoice Date', 'Department', 'Total ($)'],
                ['Midwest Cold Chain', '2026-03-04', 'Operations', '$12,480.00'],
                ['Great Lakes Freight', '2026-03-15', 'Shipping', '$7,940.00']
              ]
            }
          ]
        }
      ]
    });
  }
  if (p === '/verify') {
    const uri = String(body?.uri ?? '');
    const schema = String(body?.schema ?? '').trim();
    if (!uri || !schema) throw Object.assign(new Error('uri and schema required'), { status: 400 });
    return r({
      reports: [
        {
          source_uri: 'Q1 vendors.xlsx',
          sheet_name: 'Sheet1',
          rows_extracted: 44,
          rows_skipped: 2,
          checks_passed: 3,
          warnings: []
        }
      ]
    });
  }
  if (p === '/saved-queries' && method === 'GET') return r(db.saved);
  if (p.startsWith('/saved-queries')) {
    const id = p.split('/')[2];
    const q = { id: id ?? 'q_' + Date.now(), name: body.name, query: body.query, updated_at: new Date().toISOString() };
    db.saved = db.saved.filter((s) => s.id !== q.id).concat(q);
    return r(q);
  }
  if (p === '/syncs/summary')
    return r({
      files_synced: db.sources.reduce((n, s) => n + s.file_count, 0),
      source_count: db.sources.length,
      quarantined: db.quarantine.length,
      last_run_at: minsAgo(4),
      next_run_at: minsAhead(56)
    });
  if (p === '/syncs/run') return undefined as T;
  if (p === '/quarantine') return r(db.quarantine);
  if (p.match(/^\/quarantine\/[^/]+\/rerun$/)) {
    const id = p.split('/')[2];
    const fixed = id === 'x_3';
    if (fixed) db.quarantine = db.quarantine.filter((q) => q.id !== id);
    return r(fixed ? { ok: true } : { ok: false, reason: 'Still failing: same error' });
  }
  if (p === '/destinations' && method === 'GET') return r(db.destinations);
  if (p === '/destinations' && method === 'POST') {
    const q = db.saved.find((x) => x.id === body.saved_query_id);
    const d = { id: 'd_' + Date.now(), kind: 'postgres', label: `postgres · ${body.table}`, saved_query_id: body.saved_query_id, saved_query_name: q?.name ?? 'query', mode: body.mode, schedule: body.schedule, last_run_at: null, last_result: null, status: 'ok' };
    db.destinations.push(d);
    return r(d);
  }
  if (p.match(/^\/destinations\/[^/]+\/run$/)) {
    const d = db.destinations.find((x) => x.id === p.split('/')[2]);
    if (d) { d.last_run_at = new Date().toISOString(); d.last_result = '412 rows, unchanged'; }
    return r(d);
  }
  if (p.startsWith('/destinations/') && method === 'DELETE') {
    db.destinations = db.destinations.filter((x) => x.id !== p.split('/')[2]);
    return undefined as T;
  }
  if (p === '/billing')
    return r({
      plan: db.me.workspace.plan,
      price_cents: 9900,
      interval: 'month',
      renews_at: minsAhead(60 * 24 * 16),
      cancel_at_period_end: false,
      card: { brand: 'Visa', last4: '4242' },
      usage: { files_processed: 1184, queries_run: 2317, sources: db.sources.length, members: 1 },
      invoices: [
        { id: 'in_2', date: '2026-12-01', amount_cents: 9900, status: 'paid', pdf_url: '#' },
        { id: 'in_1', date: '2026-11-01', amount_cents: 9900, status: 'paid', pdf_url: '#' }
      ]
    });
  if (p === '/billing/checkout' || p === '/billing/portal') return r({ url: '/billing' });
  throw new Error(`mock: no handler for ${method} ${path}`);
}
