<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Pixel from '$lib/components/Pixel.svelte';
  import { api, ago, type Destination, type QuarantineItem, type SyncSummary } from '$lib/api';
  import { session } from '$lib/session.svelte';

  let summary = $state<SyncSummary | null>(null);
  let quarantine = $state<QuarantineItem[]>([]);
  let destinations = $state<Destination[]>([]);
  let busy = $state<Record<string, boolean>>({});
  let notes = $state<Record<string, string>>({});
  let runningAll = $state(false);
  let pageError = $state('');

  async function refresh() {
    pageError = '';
    try {
      [summary, quarantine, destinations] = await Promise.all([api.syncSummary(), api.quarantine(), api.destinations()]);
      session.quarantined = summary.quarantined;
    } catch (e) {
      pageError = (e as Error).message;
    }
  }
  onMount(refresh);

  async function rerun(q: QuarantineItem) {
    busy[q.id] = true;
    pageError = '';
    try {
      const r = await api.rerun(q.id);
      if (r.ok) await refresh();
      else notes[q.id] = r.reason ?? 'Still failing';
    } catch (e) {
      notes[q.id] = (e as Error).message;
    } finally {
      busy[q.id] = false;
    }
  }
  async function runAll() {
    runningAll = true;
    pageError = '';
    try {
      await api.runAll();
      await refresh();
    } catch (e) {
      pageError = (e as Error).message;
    } finally {
      runningAll = false;
    }
  }
  async function runDest(d: Destination) {
    busy[d.id] = true;
    pageError = '';
    try {
      await api.runDestination(d.id);
      destinations = await api.destinations();
    } catch (e) {
      pageError = (e as Error).message;
    } finally {
      busy[d.id] = false;
    }
  }
  async function removeDest(d: Destination) {
    if (!confirm(`Stop syncing to ${d.label}? Data already written stays in your database.`)) return;
    pageError = '';
    try {
      await api.deleteDestination(d.id);
      destinations = await api.destinations();
    } catch (e) {
      pageError = (e as Error).message;
    }
  }

  function parseReason(reason: string): { badge: string; detail: string } {
    const cell = reason.match(/^(R\d+:C\d+)\s+(.+)$/i);
    if (cell) return { badge: cell[1], detail: cell[2] };
    const colon = reason.match(/^([A-Za-z][A-Za-z0-9_ ]{2,20}):\s+(.+)$/);
    if (colon) return { badge: colon[1], detail: colon[2] };
    return { badge: 'Check failed', detail: reason };
  }

  const sched = { manual: 'Manual', hourly: 'Every hour', daily: 'Daily' };
</script>

<PageHeader title="Syncs & quarantine" sub="Scheduled runs keep Postgres up to date. Any file that fails a check is held here instead of writing bad data.">
  {#snippet actions()}<button class="btn btn-ghost" onclick={runAll} disabled={runningAll}>{runningAll ? 'Running…' : 'Run all now'}</button>{/snippet}
</PageHeader>

<div class="body">
  {#if pageError}<p class="error-box">{pageError}</p>{/if}
  <div class="stats">
    <div class="stat s-amber"><span class="eyebrow">Files synced</span><div class="stat-b"><Pixel value={summary ? summary.files_synced.toLocaleString('en-US') : '-'} /><span class="small">across {summary?.source_count ?? 0} folders</span></div></div>
    <div class="stat {(summary?.quarantined ?? 0) > 0 ? 's-red' : 's-green'}"><span class="eyebrow">Quarantined</span><div class="stat-b"><Pixel value={summary ? String(summary.quarantined) : '-'} on={(summary?.quarantined ?? 0) > 0 ? '#F87171' : '#7FD1A0'} off={(summary?.quarantined ?? 0) > 0 ? 'rgba(248,113,113,.08)' : 'rgba(127,209,160,.08)'} /><span class="small">{(summary?.quarantined ?? 0) > 0 ? 'held from Postgres until fixed' : 'all clear'}</span></div></div>
    <div class="stat s-blue"><span class="eyebrow">Last run</span><div class="stat-b"><strong class="last">{ago(summary?.last_run_at ?? null)}</strong><span class="small">{summary?.next_run_at ? `next ${new Date(summary.next_run_at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}` : 'manual schedule'}</span></div></div>
  </div>

  <section>
    <div class="sec-head">
      <div>
        <h2 class="eyebrow">Quarantine</h2>
        <p class="dim small">When a query runs in <strong>Quarantine</strong> mode, good files still succeed while broken cells or mismatched totals are set aside here.</p>
      </div>
    </div>
    <div class="card table-wrap">
      <table class="t q-table">
        <colgroup><col style="width: 32%" /><col /><col style="width: 120px" /><col style="width: 130px" /></colgroup>
        <thead><tr><th scope="col">File</th><th scope="col">Why it was held</th><th scope="col">Seen</th><th scope="col" class="r">Action</th></tr></thead>
        <tbody>
          {#each quarantine as q}
            {@const parsed = parseReason(q.reason)}
            <tr>
              <td class="file-col">
                <span class="mono small fname" title={q.file}>{q.file}</span>
                <span class="mono dim xs sub-uri" title={q.source_uri}>{q.source_uri}</span>
              </td>
              <td class="reason-col">
                <div class="reason-line">
                  <span class="pill warning mono xs">{parsed.badge}</span>
                  <span class="small detail">{parsed.detail}</span>
                </div>
                {#if notes[q.id]}<span class="note xs">{notes[q.id]}</span>{/if}
              </td>
              <td class="dim small nowrap">{ago(q.seen_at)}</td>
              <td class="r nowrap"><button class="btn btn-ghost btn-sm" onclick={() => rerun(q)} disabled={busy[q.id]}>{busy[q.id] ? 'Checking…' : 'Re-check'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="4" class="empty">Nothing in quarantine. Every checked file passed.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <section>
    <div class="sec-head">
      <div>
        <h2 class="eyebrow">Destinations</h2>
        <p class="dim small">Saved queries that write verified rows to your Postgres tables on a schedule.</p>
      </div>
    </div>
    <div class="card table-wrap">
      <table class="t d-table">
        <thead><tr><th scope="col">Destination</th><th scope="col">Query</th><th scope="col">Mode</th><th scope="col">Last run</th><th scope="col">Schedule</th><th scope="col">Status</th><th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>
          {#each destinations as d}
            <tr>
              <td class="mono small">{d.label}</td>
              <td class="dim">{d.saved_query_name}</td>
              <td class="mono dim small">{d.mode}</td>
              <td class="dim small">{ago(d.last_run_at)}{#if d.last_result}{' · '}{d.last_result}{/if}</td>
              <td class="dim small">{sched[d.schedule]}</td>
              <td><span class="pill {d.status}">{d.status === 'ok' ? 'OK' : d.status === 'warning' ? 'Partial (quarantined)' : 'Failed'}</span></td>
              <td class="r nowrap"><button class="btn btn-ghost btn-sm" onclick={() => runDest(d)} disabled={busy[d.id]}>{busy[d.id] ? 'Running…' : 'Run'}</button> <button class="btn btn-ghost btn-sm subtle" onclick={() => removeDest(d)}>Remove</button></td>
            </tr>
          {:else}
            <tr><td colspan="7" class="empty">No destinations yet. Run a query and choose <strong>Send to Postgres</strong>.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
</div>

<style>
  .body { padding: 32px 40px 56px; display: flex; flex-direction: column; gap: 36px; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr)); gap: 14px; }
  .stat { min-height: 170px; padding: 22px; border-radius: 14px; display: flex; flex-direction: column; gap: 14px; font-size: 13px; color: var(--muted); }
  .stat-b { margin-top: auto; display: flex; flex-direction: column; align-items: flex-start; gap: 12px; }
  .stat .last { font-size: 32px; font-weight: 500; letter-spacing: -0.03em; color: #8fb8de; line-height: 40px; }
  .s-amber { background: #22170c; } .s-red { background: #221015; } .s-green { background: #0f2419; } .s-blue { background: #0e1a2e; }
  .warn { color: var(--accent); }
  section { display: flex; flex-direction: column; gap: 12px; }
  .sec-head p { margin-top: 4px; }
  .q-table { min-width: 720px; table-layout: fixed; }
  .q-table td { vertical-align: top; }
  .d-table { min-width: 820px; }
  .d-table td:first-child { overflow-wrap: anywhere; min-width: 200px; }
  .d-table td:not(:first-child) { white-space: nowrap; }
  .d-table td:nth-child(4) { white-space: normal; min-width: 160px; }
  .file-col { min-width: 0; }
  .fname, .sub-uri { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sub-uri { margin-top: 2px; }
  .reason-line { display: flex; align-items: flex-start; gap: 10px; min-width: 0; }
  .reason-line :global(.pill) { flex: none; margin-top: 1px; }
  .detail { min-width: 0; color: var(--body); line-height: 1.5; overflow-wrap: anywhere; }
  .small { font-size: 13px; }
  .xs { font-size: 12px; }
  .note { display: block; margin-top: 6px; color: var(--accent); }
  .subtle { color: var(--dim); border-color: transparent; }
  .nowrap { white-space: nowrap; }
  @media (max-width: 700px) { .body { padding: 16px; } }
</style>
