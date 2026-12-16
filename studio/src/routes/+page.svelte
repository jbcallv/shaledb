<script lang="ts">
  import { onMount } from 'svelte';
  import {
    checkHealth,
    fetchConnectors,
    inspectSource,
    runShaleQuery,
    type CloudTokens,
    type ConnectorStatus,
    type InspectedFile,
    type QueryResponse,
    type SheetPreview
  } from '$lib/api';
  import { PRESETS, SOURCE_EXAMPLES } from '$lib/presets';

  let serverUrl = $state('http://127.0.0.1:8080');
  let connected = $state(false);
  let connectors = $state<ConnectorStatus | null>(null);

  let connectorKind = $state<'local' | 'gdrive' | 'dropbox' | 'postgres' | 'http'>('local');
  let sourcePattern = $state(SOURCE_EXAMPLES.local);
  let gdriveToken = $state('');
  let dropboxToken = $state('');
  let showAuthModal = $state(false);

  let inspecting = $state(false);
  let inspectedFiles = $state<InspectedFile[]>([]);
  let selectedSheet = $state<{ file: string; sheet: SheetPreview } | null>(null);

  let query = $state(PRESETS[0].query);
  let running = $state(false);
  let errorMsg = $state('');
  let result = $state<QueryResponse | null>(null);

  function authTokens(): CloudTokens {
    return {
      gdrive_token: gdriveToken.trim() || undefined,
      dropbox_token: dropboxToken.trim() || undefined
    };
  }

  async function refreshStatus() {
    connected = await checkHealth(serverUrl);
    if (connected) {
      connectors = await fetchConnectors(serverUrl);
    }
  }

  onMount(() => {
    refreshStatus();
  });

  function selectKind(kind: typeof connectorKind) {
    connectorKind = kind;
    sourcePattern = SOURCE_EXAMPLES[kind];
  }

  async function handleInspect() {
    inspecting = true;
    errorMsg = '';
    try {
      const data = await inspectSource(serverUrl, sourcePattern, authTokens());
      inspectedFiles = data.files;
      if (data.files[0]?.sheets[0]) {
        selectedSheet = { file: data.files[0].path, sheet: data.files[0].sheets[0] };
      }
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      inspecting = false;
    }
  }

  async function handleRunQuery() {
    running = true;
    errorMsg = '';
    try {
      result = await runShaleQuery(serverUrl, query, authTokens());
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      running = false;
    }
  }

  function generateExtract(filePath: string, sheet: SheetPreview) {
    const headerRow =
      sheet.preview.find((r) => r.filter((c) => c.trim() !== '').length >= 2) ||
      sheet.preview[0] ||
      ['col1'];
    const cols = headerRow
      .map((h, i) => {
        const clean = h
          .trim()
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, '_')
          .replace(/^_|_$/g, '');
        return `  ${clean || `col_${i}`}: STRING?`;
      })
      .join(',\n');

    const uri = connectorKind === 'local' ? filePath : sourcePattern;
    query = `FROM source("${uri}") AS s\nMODE STRICT\nEXTRACT {\n${cols}\n}\nLIMIT 100\nWITH PROVENANCE`;
  }

  function exportData(fmt: 'json' | 'csv') {
    if (!result || result.rows.length === 0) return;
    const cols = result.columns.map((c) => c.name);
    const content =
      fmt === 'json'
        ? JSON.stringify(result.rows, null, 2)
        : [
            cols.join(','),
            ...result.rows.map((r) =>
              cols.map((c) => JSON.stringify(r[c] ?? '')).join(',')
            )
          ].join('\n');
    const blob = new Blob([content], { type: fmt === 'json' ? 'application/json' : 'text/csv' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `shale-export.${fmt}`;
    a.click();
  }

  function onEditorKeydown(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      e.preventDefault();
      handleRunQuery();
    }
  }
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <span class="dot" class:online={connected}></span>
      <strong>ShaleDB</strong>
      <span class="tag">Studio</span>
    </div>

    <div class="top-controls">
      <input class="url-input" bind:value={serverUrl} onchange={refreshStatus} />
      <button class="btn ghost" onclick={refreshStatus}>
        {connected ? 'Connected' : 'Reconnect'}
      </button>
      <button class="btn ghost" onclick={() => (showAuthModal = !showAuthModal)}>
        Cloud Tokens {gdriveToken || dropboxToken ? '●' : ''}
      </button>
    </div>
  </header>

  {#if showAuthModal}
    <div class="auth-bar">
      <label>
        <span>Google Drive OAuth Token</span>
        <input type="password" placeholder="ya29...." bind:value={gdriveToken} />
      </label>
      <label>
        <span>Dropbox Access Token</span>
        <input type="password" placeholder="sl...." bind:value={dropboxToken} />
      </label>
      <button class="btn primary" onclick={() => (showAuthModal = false)}>Save</button>
    </div>
  {/if}

  <div class="workspace">
    <aside class="sidebar">
      <div class="section-title">Connect Source</div>
      <div class="kind-pills">
        {#each ['local', 'gdrive', 'dropbox', 'postgres', 'http'] as k}
          <button
            class="pill"
            class:active={connectorKind === k}
            onclick={() => selectKind(k as typeof connectorKind)}
          >
            {k}
          </button>
        {/each}
      </div>

      <div class="inspect-box">
        <input bind:value={sourcePattern} placeholder="Path, glob, or cloud URI..." />
        <button class="btn primary" disabled={inspecting} onclick={handleInspect}>
          {inspecting ? '...' : 'Inspect'}
        </button>
      </div>

      {#if connectors}
        <div class="cap-row">
          <span>OCR: {connectors.ocr}</span>
          <span>GDrive: {connectors.gdrive || gdriveToken ? 'ready' : 'token needed'}</span>
          <span>Dropbox: {connectors.dropbox || dropboxToken ? 'ready' : 'token needed'}</span>
        </div>
      {/if}

      <div class="section-title">Discovered Sources ({inspectedFiles.length})</div>
      <div class="file-list">
        {#each inspectedFiles as file}
          <div class="file-card">
            <div class="file-head">
              <span class="fname" title={file.path}>{file.path.split('/').pop()}</span>
              <span class="badge">{file.format}</span>
            </div>
            {#each file.sheets as sheet}
              <div
                class="sheet-row"
                class:selected={selectedSheet?.sheet.template_id === sheet.template_id && selectedSheet?.file === file.path}
              >
                <button
                  class="sheet-btn"
                  onclick={() => (selectedSheet = { file: file.path, sheet })}
                >
                  <span>{sheet.name}</span>
                  <span class="muted">{sheet.rows}×{sheet.cols}</span>
                </button>
                <button
                  class="tiny-btn"
                  title="Generate starter EXTRACT query"
                  onclick={() => generateExtract(file.path, sheet)}
                >
                  EXTRACT
                </button>
              </div>
            {/each}
          </div>
        {/each}
        {#if inspectedFiles.length === 0}
          <div class="empty-hint">
            Enter a folder glob or cloud URI above and click <strong>Inspect</strong> to browse raw sheets & templates.
          </div>
        {/if}
      </div>
    </aside>

    <main class="main">
      <div class="editor-panel">
        <div class="preset-bar">
          <span class="muted">Presets:</span>
          {#each PRESETS as p}
            <button class="pill" onclick={() => (query = p.query)}>{p.label}</button>
          {/each}
          <div class="spacer"></div>
          <button class="btn primary" disabled={running} onclick={handleRunQuery}>
            {running ? 'Running...' : 'Run Query (⌘↵)'}
          </button>
        </div>
        <textarea
          class="sql-editor"
          bind:value={query}
          onkeydown={onEditorKeydown}
          spellcheck="false"
        ></textarea>
      </div>

      {#if errorMsg}
        <div class="error-banner">{errorMsg}</div>
      {/if}

      {#if selectedSheet}
        <details class="raw-preview">
          <summary>
            Raw Sheet Preview: <strong>{selectedSheet.file.split('/').pop()}</strong> [{selectedSheet.sheet.name}]
            <span class="muted">template={selectedSheet.sheet.template_id}</span>
          </summary>
          <div class="table-wrap mini">
            <table>
              <tbody>
                {#each selectedSheet.sheet.preview as row, rIdx}
                  <tr>
                    <td class="row-num">{rIdx + 1}</td>
                    {#each row as cell}
                      <td>{cell}</td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </details>
      {/if}

      <div class="results-panel">
        <div class="results-bar">
          {#if result}
            <div class="stats">
              <span class="stat ok">{result.stats.elapsed_ms} ms</span>
              <span class="stat">{result.rows.length} rows</span>
              <span class="stat">{result.stats.files_scanned} files</span>
              <span class="stat">{result.stats.cache_hits} cache hits</span>
              {#if result.verifications.some((v) => v.checks_passed > 0)}
                <span class="stat proof">
                  ✓ {result.verifications.reduce((a, v) => a + v.checks_passed, 0)} TotalCheck proofs passed
                </span>
              {/if}
            </div>
            <div class="exports">
              <button class="btn ghost" onclick={() => exportData('csv')}>CSV</button>
              <button class="btn ghost" onclick={() => exportData('json')}>JSON</button>
            </div>
          {:else}
            <span class="muted">Run a ShaleQL query to inspect structured, verified output.</span>
          {/if}
        </div>

        {#if result && result.rows.length > 0}
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  {#each result.columns as col}
                    <th>
                      <span>{col.name}</span>
                      <small>{col.type}</small>
                    </th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each result.rows as row}
                  <tr>
                    {#each result.columns as col}
                      <td class:prov={col.name === '_provenance'}>
                        {row[col.name] ?? ''}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if result}
          <div class="empty-hint">Query succeeded with 0 rows.</div>
        {/if}
      </div>
    </main>
  </div>
</div>

<style>
  .shell { display: flex; flex-direction: column; height: 100vh; }
  .topbar {
    display: flex; align-items: center; justify-content: space-between;
    padding: 10px 16px; border-bottom: 1px solid var(--border); background: var(--panel);
  }
  .brand { display: flex; align-items: center; gap: 8px; font-size: 15px; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--danger); }
  .dot.online { background: var(--accent); box-shadow: 0 0 8px var(--accent); }
  .tag { font-size: 11px; padding: 2px 6px; border-radius: 4px; background: var(--accent-dim); color: var(--accent); }
  .top-controls { display: flex; gap: 8px; align-items: center; }
  .url-input {
    background: var(--bg); border: 1px solid var(--border); border-radius: 6px;
    padding: 5px 10px; font-family: var(--mono); font-size: 12px; width: 190px;
  }
  .auth-bar {
    display: flex; gap: 12px; align-items: flex-end; padding: 10px 16px;
    background: var(--panel-alt); border-bottom: 1px solid var(--border);
  }
  .auth-bar label { display: flex; flex-direction: column; gap: 4px; flex: 1; font-size: 11px; color: var(--muted); }
  .auth-bar input {
    background: var(--bg); border: 1px solid var(--border); border-radius: 6px; padding: 6px 10px; font-family: var(--mono);
  }
  .workspace { display: grid; grid-template-columns: 320px 1fr; flex: 1; min-height: 0; }
  .sidebar {
    border-right: 1px solid var(--border); background: var(--panel);
    padding: 12px; display: flex; flex-direction: column; gap: 10px; overflow-y: auto;
  }
  .section-title { font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); font-weight: 600; }
  .kind-pills { display: flex; flex-wrap: wrap; gap: 5px; }
  .pill {
    background: var(--bg); border: 1px solid var(--border); border-radius: 99px;
    padding: 3px 9px; font-size: 11px; cursor: pointer; color: var(--muted);
  }
  .pill.active, .pill:hover { border-color: var(--accent); color: var(--text); }
  .inspect-box { display: flex; gap: 6px; }
  .inspect-box input {
    flex: 1; min-width: 0; background: var(--bg); border: 1px solid var(--border);
    border-radius: 6px; padding: 6px 8px; font-family: var(--mono); font-size: 12px;
  }
  .cap-row { display: flex; flex-wrap: wrap; gap: 8px; font-size: 11px; color: var(--muted); }
  .file-list { display: flex; flex-direction: column; gap: 8px; }
  .file-card { background: var(--bg); border: 1px solid var(--border); border-radius: 8px; padding: 8px; }
  .file-head { display: flex; justify-content: space-between; align-items: center; margin-bottom: 6px; }
  .fname { font-family: var(--mono); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .badge { font-size: 10px; padding: 1px 6px; border-radius: 4px; background: var(--panel-alt); color: var(--accent); }
  .sheet-row { display: flex; align-items: center; justify-content: space-between; gap: 4px; padding: 3px 4px; border-radius: 4px; }
  .sheet-row.selected { background: var(--accent-dim); }
  .sheet-btn {
    flex: 1; background: none; border: none; text-align: left; cursor: pointer;
    display: flex; justify-content: space-between; font-size: 12px; padding: 2px;
  }
  .tiny-btn {
    background: var(--panel-alt); border: 1px solid var(--border); border-radius: 4px;
    font-size: 10px; padding: 2px 6px; cursor: pointer; color: var(--accent);
  }
  .main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .editor-panel { border-bottom: 1px solid var(--border); background: var(--panel); padding: 10px 14px; display: flex; flex-direction: column; gap: 8px; }
  .preset-bar { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .spacer { flex: 1; }
  .sql-editor {
    width: 100%; height: 170px; background: var(--bg); border: 1px solid var(--border);
    border-radius: 8px; padding: 10px; font-family: var(--mono); font-size: 12.5px; line-height: 1.45; resize: vertical;
  }
  .btn { border-radius: 6px; padding: 6px 12px; font-size: 12px; font-weight: 600; cursor: pointer; border: 1px solid var(--border); }
  .btn.primary { background: var(--accent); color: #07130d; border-color: var(--accent); }
  .btn.ghost { background: var(--bg); color: var(--text); }
  .btn:disabled { opacity: 0.5; cursor: wait; }
  .error-banner { padding: 8px 14px; background: rgba(248, 113, 113, 0.12); border-bottom: 1px solid var(--danger); color: var(--danger); font-family: var(--mono); font-size: 12px; }
  .raw-preview { border-bottom: 1px solid var(--border); background: var(--panel-alt); padding: 8px 14px; }
  .raw-preview summary { cursor: pointer; font-size: 12px; }
  .results-panel { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .results-bar {
    display: flex; justify-content: space-between; align-items: center; padding: 8px 14px;
    border-bottom: 1px solid var(--border); background: var(--panel);
  }
  .stats { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .stat { font-size: 12px; padding: 2px 8px; border-radius: 4px; background: var(--bg); border: 1px solid var(--border); }
  .stat.ok { color: var(--accent); border-color: rgba(62, 207, 142, 0.4); }
  .stat.proof { color: var(--accent); background: var(--accent-dim); border-color: transparent; }
  .exports { display: flex; gap: 6px; }
  .table-wrap { flex: 1; overflow: auto; }
  .table-wrap.mini { max-height: 180px; margin-top: 8px; border: 1px solid var(--border); border-radius: 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th, td { padding: 7px 10px; border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); text-align: left; white-space: nowrap; }
  th { position: sticky; top: 0; background: var(--panel-alt); font-weight: 600; }
  th small { display: block; font-weight: 400; color: var(--muted); font-size: 10px; }
  td.prov { font-family: var(--mono); font-size: 11px; color: var(--accent); }
  .row-num { color: var(--muted); font-family: var(--mono); width: 32px; }
  .muted { color: var(--muted); }
  .empty-hint { padding: 16px; color: var(--muted); font-size: 12px; }
</style>
