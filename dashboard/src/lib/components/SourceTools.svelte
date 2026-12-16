<script lang="ts">
  import {
    api,
    type InspectFile,
    type QueryResult,
    type SchemaColumn,
    type ShaleDataType,
    type TemplateCluster
  } from '$lib/api';

  let {
    tab,
    sourceUri = $bindable(''),
    fields = $bindable<SchemaColumn[]>([]),
    queryText = '',
    onApplyExtract,
    onRunExtract,
    onSelectTab
  }: {
    tab: 'schemas' | 'inspect' | 'verify';
    sourceUri: string;
    fields: SchemaColumn[];
    queryText: string;
    onApplyExtract: (extractBlock: string, targetUri: string) => void;
    onRunExtract: (extractBlock: string, targetUri: string) => void;
    onSelectTab: (next: 'query' | 'schemas' | 'inspect' | 'verify') => void;
  } = $props();

  const dtypes: { value: ShaleDataType; label: string }[] = [
    { value: 'String', label: 'STRING' },
    { value: 'Int', label: 'INT' },
    { value: 'Float', label: 'FLOAT' },
    { value: 'Currency', label: 'CURRENCY' },
    { value: 'Date', label: 'DATE' },
    { value: 'Bool', label: 'BOOL' }
  ];

  let clusters = $state<TemplateCluster[]>([]);
  let inspectFiles = $state<InspectFile[]>([]);
  let reports = $state<QueryResult['verifications']>([]);
  let busy = $state(false);
  let err = $state('');
  let notice = $state('');
  let verifySchema = $state('');
  let verifyAttempted = $state(false);
  let activeSheets = $state<Record<string, number>>({});

  const upperType = (d: ShaleDataType) => dtypes.find((t) => t.value === d)?.label ?? 'STRING';

  function formatExtractBlock(cols: SchemaColumn[]): string {
    if (!cols.length) return 'EXTRACT *';
    const items = cols.map((c) => {
      const n = (c.name.trim() || 'col').replace(/\W+/g, '_');
      const ty = `${upperType(c.dtype)}${c.nullable ? '?' : ''}`;
      const hint = c.source_hint?.trim();
      return hint ? `${n}: ${ty} FROM "${hint.replace(/"/g, '\\"')}"` : `${n}: ${ty}`;
    });
    return items.length <= 3
      ? `EXTRACT { ${items.join(', ')} }`
      : `EXTRACT {\n  ${items.join(',\n  ')}\n}`;
  }

  function formatCliSchema(cols: SchemaColumn[]): string {
    return cols
      .map((c) => `${(c.name.trim() || 'col').replace(/\W+/g, '_')}:${upperType(c.dtype)}${c.nullable ? '?' : ''}`)
      .join(', ');
  }

  function parseExtractFromQuery() {
    const m = queryText.match(/EXTRACT\s*\{([\s\S]*?)\}/i);
    if (!m) {
      err = 'No explicit EXTRACT { ... } block in the current query.';
      return;
    }
    const parsed: SchemaColumn[] = [];
    for (const raw of m[1].split(',')) {
      const f = raw.trim().match(/^([A-Za-z_][A-Za-z0-9_]*)\s*:\s*([A-Za-z]+)(\??)(?:\s+FROM\s+"([^"]*)")?/i);
      if (!f) continue;
      const tUpper = f[2].toUpperCase();
      const dtype: ShaleDataType =
        tUpper === 'INT' || tUpper === 'INTEGER' ? 'Int'
        : tUpper === 'FLOAT' || tUpper === 'NUMBER' ? 'Float'
        : tUpper === 'CURRENCY' || tUpper === 'MONEY' ? 'Currency'
        : tUpper === 'DATE' ? 'Date'
        : tUpper === 'BOOL' || tUpper === 'BOOLEAN' ? 'Bool'
        : 'String';
      parsed.push({ name: f[1], dtype, nullable: f[3] === '?', source_hint: f[4] ?? null });
    }
    if (!parsed.length) {
      err = 'Could not parse any fields from EXTRACT { ... }.';
      return;
    }
    err = '';
    fields = parsed;
    verifySchema = formatCliSchema(parsed);
  }

  async function runDiscoverSchemas() {
    if (!sourceUri.trim()) {
      err = 'Select or enter a source URI first.';
      return;
    }
    busy = true;
    err = '';
    try {
      const res = await api.schemas(sourceUri.trim());
      clusters = res.clusters;
      if (!clusters.length) notice = 'No supported tables or sheets found in this source yet.';
      else notice = '';
    } catch (e) {
      err = (e as Error).message;
    } finally {
      busy = false;
    }
  }

  function loadCluster(c: TemplateCluster) {
    fields = c.columns.map((col) => ({ ...col }));
    verifySchema = formatCliSchema(fields);
    notice = `Loaded ${c.columns.length} fields from ${c.sheet_name}.`;
    err = '';
  }

  async function runInspect() {
    if (!sourceUri.trim()) {
      err = 'Select or enter a source URI first.';
      return;
    }
    busy = true;
    err = '';
    try {
      const res = await api.inspect(sourceUri.trim());
      inspectFiles = res.files;
      activeSheets = {};
      if (!inspectFiles.length) notice = 'No supported files found in this source.';
      else notice = '';
    } catch (e) {
      err = (e as Error).message;
    } finally {
      busy = false;
    }
  }

  function mapHeaderCell(rawCell: string) {
    const clean = rawCell.trim();
    if (!clean) return;
    const base = clean.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '') || 'field';
    const guess: ShaleDataType =
      /amount|total|price|cost|fee|balance|\$/i.test(clean) ? 'Currency'
      : /date|month|year|day|period/i.test(clean) ? 'Date'
      : /count|qty|num|id|age/i.test(clean) ? 'Int'
      : 'String';
    if (!fields.some((f) => f.source_hint === clean)) {
      fields = [...fields, { name: base, dtype: guess, nullable: false, source_hint: clean }];
      verifySchema = formatCliSchema(fields);
    }
    notice = `Added "${clean}" (${upperType(guess)}) to Schema Maker.`;
  }

  async function runVerify() {
    const s = verifySchema.trim() || formatCliSchema(fields);
    if (!sourceUri.trim() || !s) {
      err = 'Provide both a source URI and a col:TYPE schema.';
      return;
    }
    verifySchema = s;
    busy = true;
    err = '';
    verifyAttempted = false;
    try {
      const res = await api.verify(sourceUri.trim(), s);
      reports = res.reports;
      verifyAttempted = true;
    } catch (e) {
      err = (e as Error).message;
      reports = [];
    } finally {
      busy = false;
    }
  }

  function addField() {
    fields = [...fields, { name: `col_${fields.length + 1}`, dtype: 'String', nullable: false, source_hint: null }];
  }

  function removeField(idx: number) {
    fields = fields.filter((_, i) => i !== idx);
  }

  const previewExtract = $derived(formatExtractBlock(fields));
</script>

<div class="tools">
  <div class="target-row">
    <label class="target-label">
      <span class="eyebrow">Target</span>
      <input class="input mono target-in" bind:value={sourceUri} placeholder="gdrive://... or ./test_data/*.xlsx" />
    </label>
    {#if tab === 'schemas'}
      <button class="btn btn-sm" onclick={runDiscoverSchemas} disabled={busy}>{busy ? 'Scanning…' : 'Discover schemas'}</button>
      <button class="btn btn-ghost btn-sm" onclick={parseExtractFromQuery}>Import from query</button>
    {:else if tab === 'inspect'}
      <button class="btn btn-sm" onclick={runInspect} disabled={busy}>{busy ? 'Inspecting…' : 'Inspect files'}</button>
    {:else}
      <button class="btn btn-ghost btn-sm" onclick={() => (verifySchema = formatCliSchema(fields) || verifySchema)}>Sync from builder</button>
      <button class="btn btn-sm" onclick={runVerify} disabled={busy}>{busy ? 'Verifying…' : 'Run strict verify'}</button>
    {/if}
  </div>

  {#if err}<p class="error-box">{err}</p>{/if}
  {#if notice}<p class="notice">{notice}</p>{/if}

  {#if tab === 'schemas'}
    {#if clusters.length > 0}
      <div class="block">
        <p class="eyebrow">Detected template layouts ({clusters.length})</p>
        <div class="clusters">
          {#each clusters as c}
            <div class="cluster">
              <div class="cluster-top">
                <div>
                  <strong>{c.sheet_name}</strong>
                  <span class="dim small"> · {c.file_count} file{c.file_count === 1 ? '' : 's'} · sample <span class="mono">{c.sample_file}</span></span>
                </div>
                <button class="btn btn-ghost btn-sm" onclick={() => loadCluster(c)}>Use layout</button>
              </div>
              <div class="cols-tags">
                {#each c.columns as col}
                  <span class="tag mono">{col.name}: {upperType(col.dtype)}{col.nullable ? '?' : ''}</span>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <div class="block">
      <div class="block-head">
        <p class="eyebrow">Schema Maker ({fields.length} field{fields.length === 1 ? '' : 's'})</p>
        <div class="row-actions">
          <button class="btn btn-ghost btn-sm" onclick={addField}>+ Add field</button>
          <button class="btn btn-ghost btn-sm" onclick={() => { onApplyExtract(previewExtract, sourceUri); onSelectTab('query'); }}>Apply to query</button>
          <button class="btn btn-sm" onclick={() => onRunExtract(previewExtract, sourceUri)}>Apply & Run</button>
        </div>
      </div>

      {#if fields.length > 0}
        <div class="fields">
          {#each fields as f, i}
            <div class="frow">
              <input class="input mono fin" bind:value={f.name} placeholder="column_name" aria-label="Field name" />
              <select class="input ftype" bind:value={f.dtype} aria-label="Field type">
                {#each dtypes as d}<option value={d.value}>{d.label}</option>{/each}
              </select>
              <label class="fnull"><input type="checkbox" bind:checked={f.nullable} />Nullable (?)</label>
              <input class="input mono fhint" bind:value={f.source_hint} placeholder={'Pin raw header (FROM "...")'} aria-label="Source header hint" />
              <button class="btn btn-ghost btn-sm rm" onclick={() => removeField(i)} aria-label="Remove field">✕</button>
            </div>
          {/each}
        </div>
      {:else}
        <p class="dim small empty-inline">Click <strong>Discover schemas</strong> to auto-detect layouts, or <strong>+ Add field</strong> to define columns manually (leave empty for <code>EXTRACT *</code>).</p>
      {/if}

      <pre class="code preview">{previewExtract}</pre>
    </div>
  {:else if tab === 'inspect'}
    {#if inspectFiles.length > 0}
      <div class="inspect-list">
        {#each inspectFiles as file}
          {@const sIdx = activeSheets[file.path] ?? 0}
          {@const sheet = file.sheets[sIdx]}
          <div class="ifile">
            <div class="ifile-head">
              <span class="mono small">{file.path}</span>
              <span class="dim xs">{file.format} · {(file.size_bytes / 1024).toFixed(1)} KB</span>
            </div>
            {#if file.sheets.length > 1}
              <div class="sheet-tabs">
                {#each file.sheets as s, idx}
                  <button class:on={sIdx === idx} onclick={() => (activeSheets[file.path] = idx)}>{s.name} ({s.rows}×{s.cols})</button>
                {/each}
              </div>
            {/if}
            {#if sheet}
              <p class="dim xs tip">Click any header cell below to pin it as a column in Schema Maker.</p>
              <div class="table-wrap">
                <table class="t grid">
                  <tbody>
                    {#each sheet.preview as row, r}
                      <tr>
                        <th class="rnum mono dim">{r + 1}</th>
                        {#each row as cell}
                          <td>
                            {#if cell.trim()}
                              <button type="button" class="cell-btn mono" onclick={() => mapHeaderCell(cell)} title="Add header to Schema Maker">{cell}</button>
                            {:else}
                              <span class="dim">—</span>
                            {/if}
                          </td>
                        {/each}
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {:else}
      <p class="dim small empty-inline">Inspect shows raw parsed sheets and row grids (up to 15 rows per sheet) so you can see exact header spellings before writing <code>EXTRACT</code>.</p>
    {/if}
  {:else}
    <div class="block">
      <label class="field">Strict verification schema (<span class="mono">col:TYPE?, ...</span>)
        <input class="input mono" bind:value={verifySchema} placeholder="vendor:STRING, amount:CURRENCY, date:DATE?" />
      </label>
      {#if verifyAttempted}
        <div class="table-wrap">
          <table class="t">
            <thead><tr><th>File / Source</th><th>Sheet</th><th class="r">Extracted</th><th class="r">Skipped</th><th class="r">Checks</th><th>Status</th></tr></thead>
            <tbody>
              {#each reports as rep}
                <tr>
                  <td class="mono small">{rep.source_uri}</td>
                  <td class="mono dim small">{rep.sheet_name}</td>
                  <td class="r mono">{rep.rows_extracted}</td>
                  <td class="r mono">{rep.rows_skipped}</td>
                  <td class="r mono">{rep.checks_passed}</td>
                  <td><span class="pill {rep.warnings.length ? 'warning' : 'ok'}">{rep.warnings.length ? rep.warnings[0] : 'PASS'}</span></td>
                </tr>
              {:else}
                <tr><td colspan="6" class="empty">No sheets verified in this source.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .tools { padding: 16px 18px; display: flex; flex-direction: column; gap: 16px; background: var(--bg); }
  .target-row { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 10px; }
  .target-label { flex: 1 1 280px; display: flex; flex-direction: column; gap: 5px; }
  .target-in { min-height: 38px; font-size: 13px; }
  .notice { padding: 10px 12px; border-radius: 9px; background: rgba(127, 209, 160, 0.08); border: 1px solid rgba(127, 209, 160, 0.25); color: var(--ok); font-size: 13px; }
  .block { display: flex; flex-direction: column; gap: 10px; }
  .block-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
  .row-actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .clusters { display: flex; flex-direction: column; gap: 10px; }
  .cluster { padding: 12px 14px; border: 1px solid var(--border); border-radius: 10px; background: var(--surface); display: flex; flex-direction: column; gap: 8px; }
  .cluster-top { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; font-size: 14px; }
  .cols-tags { display: flex; flex-wrap: wrap; gap: 6px; }
  .tag { font-size: 12px; padding: 3px 8px; border-radius: 6px; background: var(--raised); border: 1px solid var(--border); color: var(--body); }
  .fields { display: flex; flex-direction: column; gap: 8px; }
  .frow { display: grid; grid-template-columns: minmax(120px, 1fr) 128px auto minmax(140px, 1.1fr) auto; gap: 8px; align-items: center; }
  .frow .input { min-height: 36px; font-size: 13px; padding: 0 10px; }
  .fnull { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); white-space: nowrap; }
  .fnull input { width: 15px; height: 15px; accent-color: var(--accent); }
  .rm { color: var(--dim); padding: 0 10px; }
  .preview { padding: 12px 14px; border-radius: 10px; border: 1px solid var(--border); background: var(--surface); font-size: 13px; color: #9fd4b5; }
  .inspect-list { display: flex; flex-direction: column; gap: 12px; }
  .ifile { border: 1px solid var(--border); border-radius: 10px; background: var(--surface); overflow: hidden; }
  .ifile-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding: 10px 14px; border-bottom: 1px solid var(--border); }
  .sheet-tabs { display: flex; flex-wrap: wrap; gap: 6px; padding: 8px 14px; border-bottom: 1px solid var(--border); }
  .sheet-tabs button { border: 1px solid var(--border); border-radius: 6px; background: var(--bg); color: var(--muted); padding: 4px 10px; font: 500 12px var(--mono); cursor: pointer; }
  .sheet-tabs button.on { border-color: var(--accent); color: var(--accent); }
  .tip { padding: 8px 14px 0; }
  .grid td, .grid th { padding: 8px 12px; font-size: 12px; white-space: nowrap; }
  .rnum { width: 34px; text-align: right; background: var(--bg); }
  .cell-btn { background: none; border: 1px solid transparent; border-radius: 5px; padding: 2px 6px; color: var(--text); font-size: 12px; cursor: pointer; text-align: left; }
  .cell-btn:hover { border-color: rgba(240, 163, 94, 0.5); background: rgba(240, 163, 94, 0.08); color: var(--accent); }
  .empty-inline { padding: 14px; border: 1px dashed var(--border-strong); border-radius: 10px; }
  .small { font-size: 13px; }
  .xs { font-size: 12px; }
  @media (max-width: 820px) {
    .frow { grid-template-columns: 1fr 1fr; }
    .fhint { grid-column: 1 / -1; }
  }
</style>
