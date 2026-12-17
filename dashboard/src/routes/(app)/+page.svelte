<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import ProviderIcon from '$lib/components/ProviderIcon.svelte';
  import ShaleEditor from '$lib/components/ShaleEditor.svelte';
  import SourceTools from '$lib/components/SourceTools.svelte';
  import { api, type QueryResult, type SavedQuery, type Source, type Destination, type SchemaColumn } from '$lib/api';

  type Mode = 'STRICT' | 'SEMANTIC' | 'QUARANTINE';
  type Tab = 'query' | 'schemas' | 'inspect' | 'verify';
  const modeLabels: [Mode, string][] = [['STRICT', 'Strict'], ['SEMANTIC', 'Semantic'], ['QUARANTINE', 'Quarantine']];
  const toolTabs: [Tab, string][] = [['query', 'Query'], ['schemas', 'Schema Maker'], ['inspect', 'Inspect'], ['verify', 'Verify']];

  let sources = $state<Source[]>([]);
  let loaded = $state(false);
  let saved = $state<SavedQuery[]>([]);
  let current = $state<SavedQuery | null>(null);
  let name = $state('untitled');
  let text = $state('');
  let toolTab = $state<Tab>('query');
  let toolUri = $state('');
  let schemaFields = $state<SchemaColumn[]>([]);
  let result = $state<QueryResult | null>(null);
  let activeSet = $state(0);
  let showChecks = $state(false);
  let error = $state('');
  let running = $state(false);
  let saving = $state(false);
  let savedMsg = $state('');
  let editor: ShaleEditor | undefined = $state();
  let shqlInput: HTMLInputElement | undefined = $state();

  // "Send to Postgres" dialog
  let dialog: HTMLDialogElement | undefined = $state();
  let dest = $state({ connection_string: '', table: '', mode: 'sync' as Destination['mode'], schedule: 'hourly' as Destination['schedule'] });
  let destError = $state('');
  let destSaving = $state(false);

  const mode = $derived<Mode>(
    ((m) => (m === 'EXPLORE' ? 'SEMANTIC' : (m as Mode)))(
      text.match(/^\s*MODE\s+(STRICT|SEMANTIC|EXPLORE|QUARANTINE)/im)?.[1]?.toUpperCase() ?? 'STRICT'
    )
  );
  const modeHelp: Record<Mode, string> = {
    STRICT: 'Strict mode: stops and reports exact row/column errors if any cell or total check fails.',
    SEMANTIC: 'Semantic mode: best for messy mixed folders — skips non-matching sheets and unparseable cells cleanly.',
    QUARANTINE: 'Quarantine mode: extracts all valid files and isolates broken files into Syncs → Quarantine.'
  };
  const hasProvenance = $derived(/\bWITH\s+PROVENANCE\b/i.test(text));

  function applyRecipe(kind: 'auto' | 'quarantine' | 'agg' | 'prov') {
    const uri = toolUri || extractFirstSource(text) || sources[0]?.uri || '';
    if (kind === 'auto') {
      text = `FROM source("${uri}")\nMODE SEMANTIC\nEXTRACT *\nLIMIT 100`;
    } else if (kind === 'quarantine') {
      text = `FROM source("${uri}")\nMODE QUARANTINE\nEXTRACT { vendor: STRING, date: DATE?, amount: CURRENCY }\nLIMIT 100`;
    } else if (kind === 'agg') {
      text = `FROM source("${uri}") AS src\nMODE STRICT\nEXTRACT { vendor: STRING, amount: CURRENCY }\nAGGREGATE SUM(src.amount) AS total, COUNT(*) AS items BY src.vendor\nORDER BY total DESC`;
    } else {
      text = `FROM source("${uri}")\nMODE STRICT\nEXTRACT { vendor: STRING, amount: CURRENCY }\nWITH PROVENANCE\nLIMIT 50`;
    }
    toolTab = 'query';
    editor?.focus();
  }

  onMount(async () => {
    try {
      [sources, saved] = await Promise.all([api.sources(), api.savedQueries()]);
      if (saved[0]) load(saved[0]);
      else if (sources[0]) {
        text = `FROM source("${sources[0].uri}")\nMODE STRICT\nEXTRACT *\nLIMIT 100`;
        toolUri = sources[0].uri;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loaded = true;
    }
  });

  function extractFirstSource(q: string): string {
    return q.match(/source\("([^"]+)"\)/i)?.[1] ?? sources[0]?.uri ?? '';
  }

  function load(q: SavedQuery) {
    current = q;
    name = q.name;
    text = q.query;
    toolUri = extractFirstSource(q.query);
    result = null;
    showChecks = false;
    error = '';
  }

  function newQuery() {
    current = null;
    name = 'untitled';
    const u = sources[0]?.uri ?? '';
    text = u ? `FROM source("${u}")\nMODE STRICT\nEXTRACT *\nLIMIT 100` : 'FROM source("")\nEXTRACT *';
    toolUri = u;
    result = null;
    showChecks = false;
  }

  function setMode(m: Mode) {
    if (/^\s*MODE\s+\w+/im.test(text)) text = text.replace(/^(\s*MODE\s+)\w+/im, `$1${m}`);
    else text = text.replace(/^(\s*FROM[^\n]*)/i, `$1\nMODE ${m}`);
  }

  function toggleProvenance() {
    if (hasProvenance) {
      text = text.replace(/\n?\s*WITH\s+PROVENANCE\b/gi, '').trim();
    } else if (/\bEXTRACT\b/i.test(text)) {
      text = text.replace(/(\bEXTRACT\s*(?:\*|\{[\s\S]*?\}))/i, '$1\nWITH PROVENANCE');
    } else {
      text = `${text.trim()}\nWITH PROVENANCE`.trim();
    }
  }

  function isSourceActive(uri: string): boolean {
    return text.includes(`"${uri}"`) || text.includes(`'${uri}'`) || (toolTab !== 'query' && toolUri === uri);
  }

  function insertSource(s: Source) {
    toolUri = s.uri;
    const snippet = `source("${s.uri}")`;
    if (/source\("[^"]*"\)/.test(text)) text = text.replace(/source\("[^"]*"\)/, snippet);
    else text = `FROM ${snippet}\nMODE STRICT\nEXTRACT *\nLIMIT 100`;
    if (toolTab === 'query') editor?.focus();
  }

  function applyExtract(extractBlock: string, targetUri: string) {
    const cleanUri = targetUri.trim();
    if (cleanUri) {
      toolUri = cleanUri;
      if (/source\("[^"]*"\)/.test(text)) text = text.replace(/source\("[^"]*"\)/, `source("${cleanUri}")`);
      else text = `FROM source("${cleanUri}")\nMODE STRICT\n${extractBlock}`;
    }
    if (/\bEXTRACT\s*(?:\*|\{[\s\S]*?\})/i.test(text)) {
      text = text.replace(/\bEXTRACT\s*(?:\*|\{[\s\S]*?\})/i, extractBlock);
    } else {
      text = `${text.trim()}\n${extractBlock}`.trim();
    }
  }

  async function runExtract(extractBlock: string, targetUri: string) {
    applyExtract(extractBlock, targetUri);
    toolTab = 'query';
    await run();
  }

  async function run() {
    if (running) return;
    running = true;
    error = '';
    showChecks = false;
    try {
      result = await api.query(text);
      activeSet = 0;
    } catch (e) {
      error = (e as Error).message;
      result = null;
    } finally {
      running = false;
    }
  }

  async function save(): Promise<boolean> {
    if (saving) return false;
    saving = true;
    error = '';
    try {
      const q = await api.saveQuery(name.trim() || 'untitled', text, current?.id);
      current = q;
      saved = await api.savedQueries();
      savedMsg = 'Saved';
      setTimeout(() => (savedMsg = ''), 1500);
      return true;
    } catch (e) {
      error = (e as Error).message;
      return false;
    } finally {
      saving = false;
    }
  }

  function importShql(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    file.text().then((content) => {
      current = null;
      name = file.name.replace(/\.shql$/i, '') || 'imported';
      text = content;
      toolUri = extractFirstSource(content);
      toolTab = 'query';
      error = '';
    });
    (e.currentTarget as HTMLInputElement).value = '';
  }

  function downloadShql() {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' }));
    a.download = `${(name.trim() || 'query').replace(/\W+/g, '_')}.shql`;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  const isNumber = (v: unknown) => typeof v === 'number';
  const fmt = (v: unknown, type: string) => {
    if (v === null || v === undefined) return '—';
    if (typeof v === 'number' && type.startsWith('Decimal')) return v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    return String(v);
  };
  const checks = $derived(result?.verifications.reduce((n, v) => n + v.checks_passed, 0) ?? 0);
  const warnCount = $derived(result?.verifications.reduce((n, v) => n + v.warnings.length, 0) ?? 0);
  const activeCols = $derived(
    (result?.result_sets && result.result_sets.length > 1 ? result.result_sets[activeSet]?.columns : undefined) ?? result?.columns ?? []
  );
  const activeRows = $derived(
    (result?.result_sets && result.result_sets.length > 1 ? result.result_sets[activeSet]?.rows : undefined) ?? result?.rows ?? []
  );
  const hasInto = $derived(/\bINTO\s+(postgres|pg|parquet|csv)\s*\(/i.test(text));

  function exportCsv() {
    if (!result) return;
    const cols = activeCols.map((c) => c.name);
    const esc = (v: unknown) => {
      const s = v === null || v === undefined ? '' : String(v);
      return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const csv = [cols.join(','), ...activeRows.map((r) => cols.map((c) => esc(r[c])).join(','))].join('\n');
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
    a.download = `${name || 'query'}.csv`;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  async function openDest() {
    destError = '';
    if (!current && !(await save())) return;
    dest.table = dest.table || name.replace(/\W+/g, '_');
    dialog?.showModal();
  }
  async function createDest(e: SubmitEvent) {
    e.preventDefault();
    if (!current) return;
    destSaving = true;
    destError = '';
    try {
      await api.createDestination({ saved_query_id: current.id, kind: 'postgres', ...dest });
      dialog?.close();
      location.href = '/syncs';
    } catch (err) {
      destError = (err as Error).message;
    } finally {
      destSaving = false;
    }
  }
</script>

<PageHeader title="Query" sub="Ask your connected files anything. Discover schemas, inspect sheets, verify checks and write clean rows.">
  {#snippet actions()}
    <input bind:this={shqlInput} type="file" accept=".shql,.sql,.txt" class="sr" onchange={importShql} />
    <button class="btn btn-ghost" onclick={() => shqlInput?.click()}>Import .shql</button>
    <label class="sr" for="saved">Saved queries</label>
    <select id="saved" class="input select" onchange={(e) => { const q = saved.find((s) => s.id === e.currentTarget.value); if (q) load(q); }} value={current?.id ?? ''}>
      <option value="" disabled>Saved queries</option>
      {#each saved as q}<option value={q.id}>{q.name}</option>{/each}
    </select>
    <button class="btn btn-ghost" onclick={newQuery}>+ New query</button>
  {/snippet}
</PageHeader>

<div class="body">
  <section class="card sources" aria-label="Sources">
    <p class="eyebrow">Sources</p>
    {#if !loaded}
      {#each [0, 1, 2, 3] as i}<span class="src-skel"><span class="skel" style="width: 26px; height: 26px"></span><span class="skel-lines"><span class="skel" style="width: {60 + i * 8}%; height: 10px"></span><span class="skel" style="width: 85%; height: 8px"></span></span></span>{/each}
    {:else}
    {#each sources as s, i}
      <button class="src appear" style="animation-delay: {i * 0.04}s" class:on={isSourceActive(s.uri)} onclick={() => insertSource(s)} title="Use this source">
        <ProviderIcon provider={s.provider} size={26} />
        <span class="src-text"><span>{s.name}</span><span class="mono dim">{s.uri} · {s.file_count}</span></span>
      </button>
    {:else}
      <p class="dim small">No sources yet.</p>
    {/each}
    {/if}
    <a href="/connections" class="small">+ Connect a source</a>
  </section>

  <div class="work">
    <section class="card editor" aria-label="Editor">
      <div class="bar top">
        <input class="name mono" bind:value={name} aria-label="Query name" />
        <div class="tabs" role="tablist" aria-label="Workbench view">
            {#each toolTabs as [t, label]}
              <button
                role="tab"
                aria-selected={toolTab === t}
                class:on={toolTab === t}
                title={t === 'query' ? 'Write & run ShaleQL' : t === 'schemas' ? 'Visually detect & build EXTRACT schemas' : t === 'inspect' ? 'Preview raw sheet grids before querying' : 'Verify strict col:TYPE rules'}
                onclick={() => { if (t !== 'query' && !toolUri) toolUri = extractFirstSource(text); toolTab = t; }}
              >{label}</button>
            {/each}
        </div>
      </div>
      {#if toolTab === 'query'}
        <div class="bar tools">
          <div class="seg" role="radiogroup" aria-label="Mode">
            {#each modeLabels as [m, label]}
              <button role="radio" aria-checked={mode === m} class:on={mode === m} title={modeHelp[m]} onclick={() => setMode(m)}>{label}</button>
            {/each}
          </div>
          <button type="button" class="toggle" role="switch" aria-checked={hasProvenance} onclick={toggleProvenance} title="Include a _provenance column with the exact file, sheet and cell">
            <span class="track"><span class="knob"></span></span>Provenance
          </button>
          <span class="spacer"></span>
          <button class="btn btn-ghost btn-sm" onclick={downloadShql} title="Download as a runnable .shql script">.shql</button>
          <button class="btn btn-ghost btn-sm" onclick={save} disabled={saving}>{saving ? 'Saving…' : (savedMsg || 'Save')}</button>
          <button class="btn btn-sm run" onclick={run} disabled={running}>{running ? 'Running…' : 'Run'} <span class="mono kbd">⌘↵</span></button>
        </div>
      {/if}

      {#if toolTab === 'query'}
        <div class="helper-strip">
          <span class="dim xs help">{modeHelp[mode]}</span>
          <div class="recipes">
            <span class="dim xs">Start from</span>
            <button type="button" class="chip" onclick={() => applyRecipe('auto')}>Explore *</button>
            <button type="button" class="chip" onclick={() => applyRecipe('quarantine')}>Quarantine</button>
            <button type="button" class="chip" onclick={() => applyRecipe('agg')}>Aggregate</button>
            <button type="button" class="chip" onclick={() => applyRecipe('prov')}>Provenance</button>
          </div>
        </div>
        <label class="sr" for="q">ShaleQL query</label>
        <ShaleEditor
          id="q"
          bind:this={editor}
          bind:value={text}
          {sources}
          extraCols={schemaFields.map((f) => f.name)}
          onrun={run}
        />
      {:else}
        <SourceTools
          tab={toolTab}
          bind:sourceUri={toolUri}
          bind:fields={schemaFields}
          queryText={text}
          onApplyExtract={applyExtract}
          onRunExtract={runExtract}
          onSelectTab={(t) => (toolTab = t)}
        />
      {/if}
    </section>

    {#if error}
      <p class="error-box">{error}</p>
    {/if}

    {#if result}
      <section class="card results appear" aria-label="Results">
        <div class="bar">
          <div class="stats">
            <span>{activeRows.length} rows</span>
            <span class="mono">{result.stats.elapsed_ms} ms</span>
            <span class="dim">{result.stats.files_scanned} files</span>
            {#if result.verifications.length > 0}
              <button type="button" class="checks-btn" class:warn-btn={checks === 0 && warnCount > 0} onclick={() => (showChecks = !showChecks)}>
                {#if checks > 0}✓ {checks} check{checks === 1 ? '' : 's'} passed{:else if warnCount > 0}{warnCount} skipped/warning{warnCount === 1 ? '' : 's'}{:else}Verification details{/if} {showChecks ? '▴' : '▾'}
              </button>
            {/if}
            {#if result.quarantined.length}<a href="/syncs">{result.quarantined.length} file{result.quarantined.length > 1 ? 's' : ''} quarantined →</a>{/if}
          </div>
          <div class="bar-r">
            <button class="btn btn-ghost btn-sm" onclick={exportCsv}>Export CSV</button>
            <button
              class="btn btn-ghost btn-sm"
              disabled={hasInto}
              title={hasInto ? 'Remove the INTO clause before attaching a scheduled Postgres destination' : ''}
              onclick={openDest}
            >Send to Postgres</button>
          </div>
        </div>
        {#if showChecks && result.verifications.length > 0}
          <div class="checks-panel table-wrap">
            <table class="t">
              <thead><tr><th>Source</th><th>Sheet</th><th class="r">Extracted</th><th class="r">Skipped</th><th class="r">Proofs</th><th>Warnings</th></tr></thead>
              <tbody>
                {#each result.verifications as v}
                  <tr>
                    <td class="mono xs">{v.source_uri}</td>
                    <td class="mono dim xs">{v.sheet_name}</td>
                    <td class="r mono xs">{v.rows_extracted}</td>
                    <td class="r mono xs">{v.rows_skipped}</td>
                    <td class="r mono xs ok">{v.checks_passed}</td>
                    <td class="xs dim">{v.warnings.length ? v.warnings.join('; ') : 'none'}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if result.result_sets && result.result_sets.length > 1}
          <div class="set-tabs">
            {#each result.result_sets as rs, i}
              <button type="button" class:on={activeSet === i} onclick={() => (activeSet = i)}>{rs.name} ({rs.rows.length})</button>
            {/each}
          </div>
        {/if}
        <div class="table-wrap">
          <table class="t">
            <thead><tr>{#each activeCols as c}<th scope="col" class:r={activeRows.some((r) => isNumber(r[c.name]))}>{c.name === '_provenance' ? 'source' : c.name}</th>{/each}</tr></thead>
            <tbody>
              {#each activeRows as row}
                <tr>
                  {#each activeCols as c}
                    <td class:r={isNumber(row[c.name])} class:mono={c.name === '_provenance' || isNumber(row[c.name]) || c.type.startsWith('Date')} class:prov={c.name === '_provenance'}>{fmt(row[c.name], c.type)}</td>
                  {/each}
                </tr>
              {:else}
                <tr><td colspan={Math.max(activeCols.length, 1)} class="empty">No rows matched.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {:else if !error}
      <div class="card hint appear"><p>Pick a source, build a schema or run a query (<span class="mono">⌘↵</span>).</p><a href="https://docs.shaledb.com/docs/shaleql" class="small">ShaleQL reference ↗</a></div>
    {/if}
  </div>
</div>

<dialog bind:this={dialog} class="card dlg" aria-labelledby="dlg-title">
  <form onsubmit={createDest}>
    <h2 id="dlg-title">Send results to Postgres</h2>
    <p class="dim small">Runs <span class="mono">{name}</span> on a schedule and writes the checked rows. Nothing is written if a check fails.</p>
    <label class="field">Connection string<input class="input mono" required placeholder="postgres://user:pass@host:5432/db" bind:value={dest.connection_string} /></label>
    <label class="field">Table<input class="input mono" required bind:value={dest.table} /></label>
    <div class="row2">
      <label class="field">Write mode
        <select class="input" bind:value={dest.mode}><option value="sync">Sync (skip unchanged)</option><option value="replace">Replace</option><option value="append">Append</option></select>
      </label>
      <label class="field">Schedule
        <select class="input" bind:value={dest.schedule}><option value="hourly">Every hour</option><option value="daily">Daily</option><option value="manual">Manual</option></select>
      </label>
    </div>
    {#if destError}<p class="error-box">{destError}</p>{/if}
    <div class="dlg-actions">
      <button type="button" class="btn btn-ghost" onclick={() => dialog?.close()}>Cancel</button>
      <button class="btn" disabled={destSaving}>{destSaving ? 'Saving…' : 'Create sync'}</button>
    </div>
  </form>
</dialog>

<style>
  .body { flex: 1; display: flex; flex-wrap: wrap; gap: 20px; padding: 32px 40px 56px; align-items: flex-start; }
  .select { width: auto; min-height: 40px; font-size: 14px; }
  .sources { flex: 1 1 230px; max-width: 270px; min-height: 300px; padding: 16px; display: flex; flex-direction: column; gap: 8px; }
  .src { display: flex; align-items: center; gap: 10px; text-align: left; padding: 9px; border-radius: 9px; border: 1px solid transparent; background: transparent; color: var(--text); cursor: pointer; font-family: var(--sans); transition: background-color 0.15s ease, border-color 0.15s ease; }
  .src:hover { background: var(--raised); }
  .src.on { border-color: rgba(240, 163, 94, 0.4); background: rgba(240, 163, 94, 0.06); }
  .src-text { display: flex; flex-direction: column; min-width: 0; font-size: 13px; }
  .src-text .mono { font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 13px; }
  .xs { font-size: 12px; }
  .work { flex: 999 1 520px; min-width: 0; display: flex; flex-direction: column; gap: 16px; }
  .editor { overflow: visible; transition: border-color 0.15s ease; }
  .results { overflow: hidden; }
  .editor:focus-within { border-color: rgba(240, 163, 94, 0.5); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; padding: 10px 14px; border-bottom: 1px solid var(--border); background: var(--surface); }
  .bar.top { border-radius: 14px 14px 0 0; padding: 0 14px 0 10px; min-height: 52px; gap: 12px 20px; }
  .bar.tools { justify-content: flex-start; gap: 10px; padding: 10px 14px; }
  .spacer { flex: 1; }
  .tabs { display: flex; gap: 4px; align-self: stretch; }
  .tabs button { position: relative; border: 0; background: none; padding: 0 10px; min-height: 52px; font: 500 14px var(--sans); color: var(--dim); cursor: pointer; transition: color 0.15s ease; }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { color: var(--text); }
  .tabs button::after { content: ''; position: absolute; left: 10px; right: 10px; bottom: -1px; height: 2px; background: var(--accent); transform: scaleX(0); transition: transform 0.2s ease; }
  .tabs button.on::after { transform: scaleX(1); }
  .toggle { display: inline-flex; align-items: center; gap: 9px; min-height: 34px; padding: 0 10px; border: 0; background: none; color: var(--muted); font: 500 13px var(--sans); cursor: pointer; }
  .track { position: relative; width: 30px; height: 18px; border-radius: 9px; background: #23272e; transition: background-color 0.2s ease; }
  .knob { position: absolute; top: 3px; left: 3px; width: 12px; height: 12px; border-radius: 50%; background: #80868e; transition: transform 0.2s ease, background-color 0.2s ease; }
  .toggle[aria-checked='true'] { color: var(--text); }
  .toggle[aria-checked='true'] .track { background: rgba(240, 163, 94, 0.3); }
  .toggle[aria-checked='true'] .knob { transform: translateX(12px); background: var(--accent); }
  .run { padding: 0 14px; }
  .src-skel { display: flex; align-items: center; gap: 10px; padding: 9px; }
  .skel-lines { flex: 1; display: flex; flex-direction: column; gap: 6px; }
  .help { flex: 1 1 260px; }
  .helper-strip { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; padding: 9px 16px; border-bottom: 1px solid var(--border); background: #0b0c0f; }
  .recipes { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .chip { border: 1px solid var(--border); background: var(--surface); color: var(--muted); border-radius: 999px; padding: 2px 9px; font: 500 11px var(--sans); cursor: pointer; }
  .chip:hover { border-color: rgba(240, 163, 94, 0.5); color: var(--accent); }
  .bar-r { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .name { background: transparent; border: 1px solid transparent; border-radius: 7px; padding: 5px 8px; margin-left: -4px; color: var(--text); font-size: 13px; outline: none; min-width: 0; width: 170px; transition: border-color 0.12s ease, background-color 0.12s ease; }
  .name:hover { background: var(--raised); }
  .name:focus { color: var(--text); border-color: rgba(240, 163, 94, 0.45); background: var(--bg); }
  .seg { display: flex; gap: 3px; background: var(--bg); border: 1px solid var(--border); border-radius: 9px; padding: 3px; }
  .seg button { border: 0; border-radius: 6px; padding: 0 11px; min-height: 28px; font: 500 13px var(--sans); background: transparent; color: var(--dim); cursor: pointer; white-space: nowrap; transition: background-color 0.15s ease, color 0.15s ease; }
  .seg button.on { background: var(--border); color: var(--text); }
  .kbd { font-size: 11px; opacity: 0.75; }
  .stats { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; font-size: 13px; color: var(--muted); }
  .ok { color: var(--ok); }
  .checks-btn { border: 0; background: transparent; padding: 2px 6px; border-radius: 6px; color: var(--ok); font: inherit; cursor: pointer; }
  .checks-btn:hover { background: var(--ok-soft); }
  .checks-btn.warn-btn { color: var(--accent); }
  .checks-btn.warn-btn:hover { background: var(--warn-soft); }
  .set-tabs { display: flex; flex-wrap: wrap; gap: 6px; padding: 8px 14px; border-bottom: 1px solid var(--border); background: var(--raised); }
  .set-tabs button { border: 1px solid var(--border); border-radius: 7px; background: var(--surface); color: var(--muted); padding: 4px 10px; font: 500 12px var(--mono); cursor: pointer; }
  .set-tabs button.on { border-color: var(--accent); color: var(--accent); background: rgba(240, 163, 94, 0.08); }
  .checks-panel { border-bottom: 1px solid var(--border); background: var(--bg); }
  .prov { color: var(--dim); font-size: 12px; }
  .hint { padding: 28px; display: flex; flex-direction: column; align-items: center; gap: 8px; color: var(--muted); font-size: 14px; }
  .dlg { width: min(520px, calc(100vw - 32px)); padding: 0; color: var(--text); }
  .dlg::backdrop { background: rgba(0, 0, 0, 0.6); }
  .dlg form { padding: 24px; display: flex; flex-direction: column; gap: 14px; }
  .dlg h2 { font-family: var(--display); font-size: 20px; }
  .row2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .dlg-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  @media (max-width: 700px) {
    .body { padding: 16px; }
    .sources { max-width: none; }
    .row2 { grid-template-columns: 1fr; }
  }
</style>
