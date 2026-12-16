<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import ProviderIcon from '$lib/components/ProviderIcon.svelte';
  import ShaleEditor from '$lib/components/ShaleEditor.svelte';
  import { api, type QueryResult, type SavedQuery, type Source, type Destination } from '$lib/api';

  type Mode = 'STRICT' | 'SEMANTIC' | 'QUARANTINE';
  const modeLabels: [Mode, string][] = [['STRICT', 'Strict'], ['SEMANTIC', 'Explore'], ['QUARANTINE', 'Quarantine']];

  let sources = $state<Source[]>([]);
  let saved = $state<SavedQuery[]>([]);
  let current = $state<SavedQuery | null>(null);
  let name = $state('untitled');
  let text = $state('');
  let result = $state<QueryResult | null>(null);
  let error = $state('');
  let running = $state(false);
  let saving = $state(false);
  let savedMsg = $state('');
  let editor: ShaleEditor | undefined = $state();

  // "Send to Postgres" dialog
  let dialog: HTMLDialogElement | undefined = $state();
  let dest = $state({ connection_string: '', table: '', mode: 'sync' as Destination['mode'], schedule: 'hourly' as Destination['schedule'] });
  let destError = $state('');
  let destSaving = $state(false);

  const mode = $derived<Mode>(
    (text.match(/^\s*MODE\s+(STRICT|SEMANTIC|QUARANTINE)/im)?.[1]?.toUpperCase() as Mode) ?? 'STRICT'
  );

  onMount(async () => {
    try {
      [sources, saved] = await Promise.all([api.sources(), api.savedQueries()]);
      if (saved[0]) load(saved[0]);
      else text = sources[0] ? `FROM source("${sources[0].uri}")\nMODE STRICT\nEXTRACT *\nLIMIT 100` : '';
    } catch (e) {
      error = (e as Error).message;
    }
  });

  function load(q: SavedQuery) {
    current = q;
    name = q.name;
    text = q.query;
    result = null;
    error = '';
  }
  function newQuery() {
    current = null;
    name = 'untitled';
    text = sources[0] ? `FROM source("${sources[0].uri}")\nMODE STRICT\nEXTRACT *\nLIMIT 100` : 'FROM source("")\nEXTRACT *';
    result = null;
  }

  function setMode(m: Mode) {
    if (/^\s*MODE\s+\w+/im.test(text)) text = text.replace(/^(\s*MODE\s+)\w+/im, `$1${m}`);
    else text = text.replace(/^(\s*FROM[^\n]*)/i, `$1\nMODE ${m}`);
  }

  function isSourceActive(uri: string): boolean {
    return text.includes(`"${uri}"`) || text.includes(`'${uri}'`);
  }

  function insertSource(s: Source) {
    const snippet = `source("${s.uri}")`;
    if (/source\("[^"]*"\)/.test(text)) text = text.replace(/source\("[^"]*"\)/, snippet);
    else text = `FROM ${snippet}\nMODE STRICT\nEXTRACT *\nLIMIT 100`;
    editor?.focus();
  }

  async function run() {
    if (running) return;
    running = true;
    error = '';
    try {
      result = await api.query(text);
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

  const isNumber = (v: unknown) => typeof v === 'number';
  const fmt = (v: unknown, type: string) => {
    if (v === null || v === undefined) return '—';
    if (typeof v === 'number' && type.startsWith('Decimal')) return v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    return String(v);
  };
  const checks = $derived(result?.verifications.reduce((n, v) => n + v.checks_passed, 0) ?? 0);
  const hasInto = $derived(/\bINTO\s+(postgres|pg|parquet|csv)\s*\(/i.test(text));

  function exportCsv() {
    if (!result) return;
    const cols = result.columns.map((c) => c.name);
    const esc = (v: unknown) => {
      const s = v === null || v === undefined ? '' : String(v);
      return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const csv = [cols.join(','), ...result.rows.map((r) => cols.map((c) => esc(r[c])).join(','))].join('\n');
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

<PageHeader title="Query" sub="Ask your connected files anything. Results are checked before they show.">
  {#snippet actions()}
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
    {#each sources as s}
      <button class="src" class:on={isSourceActive(s.uri)} onclick={() => insertSource(s)} title="Use this source">
        <ProviderIcon provider={s.provider} size={26} />
        <span class="src-text"><span>{s.name}</span><span class="mono dim">{s.uri} · {s.file_count}</span></span>
      </button>
    {:else}
      <p class="dim small">No sources yet.</p>
    {/each}
    <a href="/connections" class="small">+ Connect a source</a>
  </section>

  <div class="work">
    <section class="card editor" aria-label="Editor">
      <div class="bar">
        <input class="name mono" bind:value={name} aria-label="Query name" />
        <div class="bar-r">
          <div class="seg" role="tablist" aria-label="Mode">
            {#each modeLabels as [m, label]}
              <button role="tab" aria-selected={mode === m} class:on={mode === m} onclick={() => setMode(m)}>{label}</button>
            {/each}
          </div>
          <button class="btn btn-ghost btn-sm" onclick={save} disabled={saving}>{saving ? 'Saving…' : (savedMsg || 'Save')}</button>
          <button class="btn" onclick={run} disabled={running}>{running ? 'Running…' : 'Run'} <span class="mono kbd">⌘↵</span></button>
        </div>
      </div>
      <label class="sr" for="q">ShaleQL query</label>
      <ShaleEditor id="q" bind:this={editor} bind:value={text} onrun={run} />
    </section>

    {#if error}
      <p class="error-box">{error}</p>
    {/if}

    {#if result}
      <section class="card results" aria-label="Results">
        <div class="bar">
          <div class="stats">
            <span>{result.rows.length} rows</span>
            <span class="mono">{result.stats.elapsed_ms} ms</span>
            <span class="dim">{result.stats.files_scanned} files</span>
            {#if checks > 0}<span class="ok">✓ {checks} checks passed</span>{/if}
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
        <div class="table-wrap">
          <table class="t">
            <thead><tr>{#each result.columns as c}<th scope="col" class:r={result.rows.some((r) => isNumber(r[c.name]))}>{c.name === '_provenance' ? 'source' : c.name}</th>{/each}</tr></thead>
            <tbody>
              {#each result.rows as row}
                <tr>
                  {#each result.columns as c}
                    <td class:r={isNumber(row[c.name])} class:mono={c.name === '_provenance' || isNumber(row[c.name]) || c.type.startsWith('Date')} class:prov={c.name === '_provenance'}>{fmt(row[c.name], c.type)}</td>
                  {/each}
                </tr>
              {:else}
                <tr><td colspan={result.columns.length} class="empty">No rows matched.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {:else if !error}
      <div class="card hint"><p>Pick a source, then press <strong>Run</strong> or <span class="mono">⌘↵</span>.</p><a href="https://docs.shaledb.com/docs/shaleql" class="small">ShaleQL reference ↗</a></div>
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
  .body { flex: 1; display: flex; flex-wrap: wrap; gap: 20px; padding: 24px 28px; align-items: flex-start; }
  .select { width: auto; min-height: 40px; font-size: 14px; }
  .sources { flex: 1 1 230px; max-width: 270px; padding: 16px; display: flex; flex-direction: column; gap: 8px; }
  .src { display: flex; align-items: center; gap: 10px; text-align: left; padding: 9px; border-radius: 9px; border: 1px solid transparent; background: transparent; color: var(--text); cursor: pointer; font-family: var(--sans); }
  .src:hover { background: var(--raised); }
  .src.on { border-color: rgba(240, 163, 94, 0.4); background: rgba(240, 163, 94, 0.06); }
  .src-text { display: flex; flex-direction: column; min-width: 0; font-size: 13px; }
  .src-text .mono { font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 13px; }
  .work { flex: 999 1 520px; min-width: 0; display: flex; flex-direction: column; gap: 16px; }
  .editor, .results { overflow: hidden; }
  .editor { transition: border-color 0.15s ease; }
  .editor:focus-within { border-color: rgba(240, 163, 94, 0.5); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; padding: 10px 14px; border-bottom: 1px solid var(--border); background: var(--surface); }
  .bar-r { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .name { background: transparent; border: 1px solid transparent; border-radius: 7px; padding: 5px 8px; margin-left: -8px; color: var(--text); font-size: 13px; outline: none; min-width: 0; width: 220px; transition: border-color 0.12s ease, background-color 0.12s ease; }
  .name:hover { background: var(--raised); }
  .name:focus { color: var(--text); border-color: rgba(240, 163, 94, 0.45); background: var(--bg); }
  .seg { display: flex; gap: 4px; background: var(--bg); border: 1px solid var(--border); border-radius: 9px; padding: 3px; }
  .seg button { border: 0; border-radius: 6px; padding: 0 12px; min-height: 30px; font: 500 13px var(--sans); background: transparent; color: var(--dim); cursor: pointer; }
  .seg button.on { background: var(--border); color: var(--text); }
  .kbd { font-size: 11px; opacity: 0.75; }
  .stats { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; font-size: 13px; color: var(--muted); }
  .ok { color: var(--ok); }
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
