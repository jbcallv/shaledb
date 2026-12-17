<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import ProviderIcon from '$lib/components/ProviderIcon.svelte';
  import { session } from '$lib/session.svelte';
  import { api, ago, redirectTo, providerName, type BrowseItem, type Connection, type Provider, type S3Setup, type Source } from '$lib/api';

  const cloudProviders: { id: Provider; blurb: string }[] = [
    { id: 'gdrive', blurb: 'Folders in My Drive or shared drives' },
    { id: 'dropbox', blurb: 'Any folder in your Dropbox' },
    { id: 's3', blurb: 'A bucket or prefix, via a read-only IAM role' },
    { id: 'gcs', blurb: 'A bucket or prefix, read-only' }
  ];
  const isLocal = $derived(session.me?.workspace.id === 'w_local');
  const providers = $derived(isLocal ? [{ id: 'local' as Provider, blurb: 'Folders or globs on this machine' }, ...cloudProviders] : cloudProviders);
  const localConn: Connection = { id: 'local', provider: 'local', status: 'connected', account_label: 'Local machine', created_at: '' };

  let connections = $state<Connection[]>([]);
  let sources = $state<Source[]>([]);
  let loading = $state(true);
  let pageError = $state('');

  // Folder picker drawer
  let picking = $state<Connection | null>(null);
  let crumbs = $state<{ id: string | undefined; name: string }[]>([]);
  let items = $state<BrowseItem[]>([]);
  let chosen = $state<BrowseItem | null>(null);
  let srcName = $state('');
  let subfolders = $state(true);
  let schedule = $state<Source['schedule']>('hourly');
  let adding = $state(false);
  let pickError = $state('');
  let manualInput = $state('');

  // S3 wizard
  let s3Dialog: HTMLDialogElement | undefined = $state();
  let s3 = $state<S3Setup | null>(null);
  let roleArn = $state('');
  let region = $state('us-east-1');
  let s3Error = $state('');
  let s3Saving = $state(false);
  let copied = $state('');

  async function refresh() {
    pageError = '';
    try {
      [connections, sources] = await Promise.all([api.connections(), api.sources()]);
    } catch (e) {
      pageError = (e as Error).message;
    } finally {
      loading = false;
    }
  }
  onMount(refresh);

  const connFor = (p: Provider) => (p === 'local' ? localConn : connections.find((c) => c.provider === p));
  const countFor = (c: Connection) => sources.filter((s) => s.connection_id === c.id).length;

  async function openManualTarget(e: SubmitEvent) {
    e.preventDefault();
    if (!picking) return;
    const raw = manualInput.trim();
    if (!raw) return;
    if (picking.provider === 'gcs') {
      const bucket = raw.replace(/^gs:\/\//, '').replace(/\/+$/, '');
      const item: BrowseItem = { id: bucket, name: bucket, uri: `gs://${bucket}/`, has_children: true };
      choose(item);
      await openFolder(item);
    } else if (picking.provider === 'local') {
      const name = raw.split('/').filter(Boolean).pop() ?? raw;
      choose({ id: raw, name, uri: raw, has_children: false });
    }
    manualInput = '';
  }

  async function connect(p: Provider) {
    pageError = '';
    if (p === 's3') {
      s3Error = '';
      try {
        s3 = await api.s3Setup();
        s3Dialog?.showModal();
      } catch (e) {
        pageError = (e as Error).message;
      }
      return;
    }
    // Google Drive, Dropbox and GCS go through the backend's OAuth flow and come back to this page.
    redirectTo(`/connections/${p}/start`, '/connections');
  }

  async function disconnect(c: Connection) {
    if (!confirm(`Disconnect ${providerName[c.provider]}? Its ${countFor(c)} folder(s) will stop syncing.`)) return;
    pageError = '';
    try {
      await api.deleteConnection(c.id);
      await refresh();
    } catch (e) {
      pageError = (e as Error).message;
    }
  }

  async function openPicker(c: Connection) {
    picking = c;
    chosen = null;
    pickError = '';
    manualInput = '';
    crumbs = [{ id: undefined, name: c.account_label }];
    try {
      items = await api.browse(c.id);
    } catch (e) {
      items = [];
      pickError = (e as Error).message;
    }
  }
  async function openFolder(it: BrowseItem) {
    crumbs = [...crumbs, { id: it.id, name: it.name }];
    chosen = null;
    pickError = '';
    try {
      items = await api.browse(picking!.id, it.id);
    } catch (e) {
      items = [];
      pickError = (e as Error).message;
    }
  }
  async function goCrumb(i: number) {
    crumbs = crumbs.slice(0, i + 1);
    chosen = null;
    pickError = '';
    try {
      items = await api.browse(picking!.id, crumbs[i].id);
    } catch (e) {
      items = [];
      pickError = (e as Error).message;
    }
  }
  function choose(it: BrowseItem) {
    chosen = it;
    srcName = it.name;
  }
  async function addSource() {
    if (!picking || !chosen) return;
    adding = true;
    pickError = '';
    try {
      await api.addSource({ connection_id: picking.id, uri: chosen.uri, name: srcName.trim() || chosen.name, include_subfolders: subfolders, schedule });
      picking = null;
      await refresh();
    } catch (e) {
      pickError = (e as Error).message;
    } finally {
      adding = false;
    }
  }
  async function removeSource(s: Source) {
    if (!confirm(`Remove "${s.name}"? Its cached data is deleted. Your files are not touched.`)) return;
    pageError = '';
    try {
      await api.deleteSource(s.id);
      await refresh();
    } catch (e) {
      pageError = (e as Error).message;
    }
  }

  async function saveS3(e: SubmitEvent) {
    e.preventDefault();
    s3Saving = true;
    s3Error = '';
    try {
      await api.connectS3(roleArn.trim(), region.trim());
      s3Dialog?.close();
      await refresh();
    } catch (err) {
      s3Error = (err as Error).message;
    } finally {
      s3Saving = false;
    }
  }
  async function copy(text: string, key: string) {
    await navigator.clipboard.writeText(text).catch(() => {});
    copied = key;
    setTimeout(() => (copied = ''), 1500);
  }
</script>

<PageHeader title="Connections" sub="Read-only access. Shale never writes to your storage." />

<div class="body">
  <div class="main">
    {#if pageError}<p class="error-box">{pageError}</p>{/if}
    <div class="cards">
      {#each providers as p}
        {@const c = connFor(p.id)}
        <article class="card pcard">
          <div class="top"><ProviderIcon provider={p.id} /><span class="pill {c ? (c.status === 'connected' ? 'ok' : 'error') : 'off'}">{c ? (c.status === 'connected' ? 'Connected' : 'Needs reconnect') : 'Not connected'}</span></div>
          <div><h2>{providerName[p.id]}</h2><p class="dim">{c ? `${c.account_label} · ${countFor(c)} folder${countFor(c) === 1 ? '' : 's'}` : p.blurb}</p></div>
          <div class="acts">
            {#if c && c.status === 'connected'}
              <button class="btn btn-ghost btn-sm" onclick={() => openPicker(c)}>{p.id === 's3' || p.id === 'gcs' ? 'Add prefix' : 'Add folder'}</button>
              {#if p.id !== 'local'}
                <button class="btn btn-ghost btn-sm subtle" onclick={() => disconnect(c)}>Disconnect</button>
              {/if}
            {:else}
              <button class="btn btn-sm" onclick={() => connect(p.id)}>{c ? 'Reconnect' : 'Connect'}</button>
            {/if}
          </div>
        </article>
      {/each}
    </div>

    <section class="list">
      <h2 class="eyebrow">Connected folders</h2>
      <div class="card table-wrap">
        <table class="t">
          <thead><tr><th scope="col">Name</th><th scope="col">Source</th><th scope="col" class="r">Files</th><th scope="col">Last sync</th><th scope="col">Status</th><th scope="col"><span class="sr">Actions</span></th></tr></thead>
          <tbody>
            {#each sources as s}
              <tr>
                <td><span class="name-cell"><ProviderIcon provider={s.provider} size={22} />{s.name}</span></td>
                <td class="mono dim small">{s.uri}</td>
                <td class="r mono">{s.file_count.toLocaleString()}</td>
                <td class="dim">{ago(s.last_sync_at)}</td>
                <td>
                  {#if s.quarantined_count}<a href="/syncs" class="pill warning">{s.quarantined_count} quarantined</a>
                  {:else}<span class="pill {s.status}">{s.status === 'ok' ? 'Healthy' : s.status}</span>{/if}
                </td>
                <td class="r"><button class="btn btn-ghost btn-sm subtle" onclick={() => removeSource(s)}>Remove</button></td>
              </tr>
            {:else}
              <tr><td colspan="6" class="empty">{loading ? 'Loading…' : 'Connect a provider, then add a folder to query it.'}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  </div>

  {#if picking}
    <aside class="drawer" aria-label="Choose a folder">
      <div class="dhead"><h2>Add a {providerName[picking.provider]} {picking.provider === 's3' || picking.provider === 'gcs' ? 'prefix' : 'folder'}</h2><button class="x" aria-label="Close" onclick={() => (picking = null)}>✕</button></div>
      <nav class="crumbs" aria-label="Folder path">
        {#each crumbs as cr, i}{#if i > 0}<span class="dim">/</span>{/if}<button onclick={() => goCrumb(i)} class:here={i === crumbs.length - 1}>{cr.name}</button>{/each}
      </nav>
      <div class="card tree">
        {#each items as it}
          <div class="trow" class:sel={chosen?.id === it.id}>
            <button class="pick" onclick={() => choose(it)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>{it.name}
            </button>
            {#if it.has_children}<button class="open" aria-label="Open {it.name}" onclick={() => openFolder(it)}>›</button>{/if}
          </div>
        {:else}
          <p class="empty">This folder is empty.</p>
        {/each}
      </div>
      {#if picking.provider === 'local' || (picking.provider === 'gcs' && items.length === 0 && crumbs.length === 1)}
        <form class="manual" onsubmit={openManualTarget}>
          <input
            class="input mono"
            placeholder={picking.provider === 'local' ? './test_data or /path/*.xlsx' : 'my-gcs-bucket'}
            bind:value={manualInput}
          />
          <button class="btn btn-ghost btn-sm" type="submit">{picking.provider === 'local' ? 'Select' : 'Open'}</button>
        </form>
      {/if}
      {#if chosen}
        <div class="use"><span class="dim small">Use in queries as</span><code class="mono">source("{chosen.uri}")</code></div>
        <label class="field">Name<input class="input" bind:value={srcName} /></label>
        <label class="check"><input type="checkbox" bind:checked={subfolders} />Include subfolders</label>
        <label class="field">Sync<select class="input" bind:value={schedule}><option value="hourly">Every hour</option><option value="daily">Daily</option><option value="manual">Only when I run it</option></select></label>
      {:else}
        <p class="dim small">Select a folder to add it.</p>
      {/if}
      {#if pickError}<p class="error-box">{pickError}</p>{/if}
      <button class="btn add" disabled={!chosen || adding} onclick={addSource}>{adding ? 'Adding…' : 'Add folder'}</button>
    </aside>
  {/if}
</div>

<dialog bind:this={s3Dialog} class="card dlg" aria-labelledby="s3-title">
  <form onsubmit={saveS3}>
    <h2 id="s3-title">Connect Amazon S3</h2>
    <p class="dim small">Shale reads your bucket through a read-only IAM role in your AWS account. No access keys are shared.</p>
    {#if s3}
      <ol class="steps">
        <li>
          <span>In AWS IAM, create a role for <strong>another AWS account</strong> with this trust policy:</span>
          <div class="copybox"><pre class="mono">{s3.trust_policy}</pre><button type="button" class="btn btn-ghost btn-sm" onclick={() => copy(s3!.trust_policy, 'trust')}>{copied === 'trust' ? 'Copied' : 'Copy'}</button></div>
        </li>
        <li>
          <span>Attach this permissions policy, with your bucket name filled in:</span>
          <div class="copybox"><pre class="mono">{s3.permissions_policy}</pre><button type="button" class="btn btn-ghost btn-sm" onclick={() => copy(s3!.permissions_policy, 'perm')}>{copied === 'perm' ? 'Copied' : 'Copy'}</button></div>
        </li>
        <li>
          <span>Paste the role ARN:</span>
          <div class="row2">
            <label class="field">Role ARN<input class="input mono" required placeholder="arn:aws:iam::123456789012:role/shale-read" bind:value={roleArn} /></label>
            <label class="field">Region<input class="input mono" required bind:value={region} /></label>
          </div>
        </li>
      </ol>
    {/if}
    {#if s3Error}<p class="error-box">{s3Error}</p>{/if}
    <div class="dlg-actions"><button type="button" class="btn btn-ghost" onclick={() => s3Dialog?.close()}>Cancel</button><button class="btn" disabled={s3Saving}>{s3Saving ? 'Checking access…' : 'Connect'}</button></div>
  </form>
</dialog>

<style>
  .body { flex: 1; display: flex; flex-wrap: wrap; }
  .main { flex: 999 1 520px; min-width: 0; padding: 32px 40px 56px; display: flex; flex-direction: column; gap: 24px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr)); gap: 14px; }
  .pcard { padding: 18px; display: flex; flex-direction: column; gap: 14px; }
  .top { display: flex; align-items: flex-start; justify-content: space-between; gap: 10px; }
  .pcard h2 { font-size: 16px; }
  .pcard p { font-size: 13px; margin-top: 2px; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; margin-top: auto; }
  .subtle { color: var(--dim); border-color: transparent; }
  .list { display: flex; flex-direction: column; gap: 12px; }
  .t { min-width: 680px; }
  .name-cell { display: inline-flex; align-items: center; gap: 10px; }
  .small { font-size: 12px; }
  .drawer { flex: 1 1 320px; max-width: 380px; border-left: 1px solid var(--line); background: var(--side); padding: 22px; display: flex; flex-direction: column; gap: 14px; }
  .dhead { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .dhead h2 { font-size: 16px; }
  .x { width: 36px; height: 36px; border-radius: 8px; border: 1px solid var(--border-strong); background: transparent; color: var(--muted); cursor: pointer; }
  .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 13px; }
  .crumbs button { background: none; border: 0; padding: 0; color: var(--accent); cursor: pointer; font: inherit; }
  .crumbs button.here { color: var(--muted); cursor: default; }
  .tree { padding: 6px; display: flex; flex-direction: column; gap: 2px; max-height: 320px; overflow-y: auto; }
  .trow { display: flex; align-items: center; border-radius: 8px; border: 1px solid transparent; }
  .trow.sel { border-color: rgba(240, 163, 94, 0.45); background: rgba(240, 163, 94, 0.07); }
  .pick { flex: 1; display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 10px; background: none; border: 0; color: var(--text); font: 14px var(--sans); cursor: pointer; text-align: left; }
  .pick svg { width: 16px; height: 16px; fill: none; stroke: var(--dim); stroke-width: 1.7; }
  .trow.sel .pick svg { stroke: var(--accent); }
  .open { width: 40px; height: 40px; background: none; border: 0; color: var(--muted); font-size: 18px; cursor: pointer; }
  .use { display: flex; flex-direction: column; gap: 6px; }
  .use code { font-size: 12px; color: #9fd4b5; background: var(--surface); border: 1px solid var(--border); border-radius: 8px; padding: 10px; word-break: break-all; }
  .check { display: flex; align-items: center; gap: 10px; font-size: 14px; color: var(--body); }
  .check input { width: 18px; height: 18px; accent-color: var(--accent); }
  .add { margin-top: auto; }
  .manual { display: flex; gap: 8px; }
  .manual input { flex: 1; min-width: 0; font-size: 12px; }
  .dlg { width: min(620px, calc(100vw - 32px)); padding: 0; color: var(--text); }
  .dlg::backdrop { background: rgba(0, 0, 0, 0.6); }
  .dlg form { padding: 24px; display: flex; flex-direction: column; gap: 14px; max-height: 85vh; overflow-y: auto; }
  .dlg h2 { font-family: var(--display); font-size: 20px; }
  .steps { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 14px; font-size: 14px; color: var(--body); }
  .steps li { display: flex; flex-direction: column; gap: 8px; }
  .copybox { position: relative; background: var(--bg); border: 1px solid var(--border); border-radius: 10px; }
  .copybox pre { margin: 0; padding: 12px 14px; font-size: 12px; line-height: 1.6; color: #d5d8dc; overflow-x: auto; }
  .copybox button { position: absolute; top: 8px; right: 8px; }
  .row2 { display: grid; grid-template-columns: 2fr 1fr; gap: 12px; }
  .dlg-actions { display: flex; justify-content: flex-end; gap: 8px; }
  @media (max-width: 860px) {
    .main { padding: 16px; }
    .drawer { max-width: none; border-left: 0; border-top: 1px solid var(--line); }
    .row2 { grid-template-columns: 1fr; }
  }
</style>
