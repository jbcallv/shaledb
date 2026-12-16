<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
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
  const sched = { manual: 'Manual', hourly: 'Every hour', daily: 'Daily' };
</script>

<PageHeader title="Syncs & quarantine" sub="Files that fail a check are set aside here. Nothing bad reaches your database.">
  {#snippet actions()}<button class="btn btn-ghost" onclick={runAll} disabled={runningAll}>{runningAll ? 'Running…' : 'Run all now'}</button>{/snippet}
</PageHeader>

<div class="body">
  {#if pageError}<p class="error-box">{pageError}</p>{/if}
  <div class="stats">
    <div class="card stat"><span class="dim">Files synced</span><strong>{summary?.files_synced.toLocaleString() ?? '–'}</strong><span class="dim small">across {summary?.source_count ?? 0} folders</span></div>
    <div class="card stat"><span class="dim">Quarantined</span><strong class:warn={(summary?.quarantined ?? 0) > 0}>{summary?.quarantined ?? '–'}</strong><span class="dim small">{(summary?.quarantined ?? 0) > 0 ? 'need a look' : 'all clear'}</span></div>
    <div class="card stat"><span class="dim">Last run</span><strong>{ago(summary?.last_run_at ?? null)}</strong><span class="dim small">{summary?.next_run_at ? `next ${new Date(summary.next_run_at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}` : 'no schedule'}</span></div>
  </div>

  <section>
    <h2 class="eyebrow">Quarantine</h2>
    <div class="card table-wrap">
      <table class="t">
        <thead><tr><th scope="col">File</th><th scope="col">Source</th><th scope="col">Problem</th><th scope="col">Seen</th><th scope="col" class="r">Action</th></tr></thead>
        <tbody>
          {#each quarantine as q}
            <tr>
              <td class="mono small">{q.file}</td>
              <td class="mono dim xs">{q.source_uri}</td>
              <td class="mono xs problem">{q.reason}{#if notes[q.id]}<span class="note">{notes[q.id]}</span>{/if}</td>
              <td class="dim">{ago(q.seen_at)}</td>
              <td class="r"><button class="btn btn-ghost btn-sm" onclick={() => rerun(q)} disabled={busy[q.id]}>{busy[q.id] ? 'Running…' : 'Re-run'}</button></td>
            </tr>
          {:else}
            <tr><td colspan="5" class="empty">Nothing in quarantine. Every file passed its checks.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="dim xs">Fix the file at its source (or edit the query), then Re-run. Files that pass are synced right away.</p>
  </section>

  <section>
    <h2 class="eyebrow">Destinations</h2>
    <div class="card table-wrap">
      <table class="t">
        <thead><tr><th scope="col">Destination</th><th scope="col">Query</th><th scope="col">Mode</th><th scope="col">Last run</th><th scope="col">Schedule</th><th scope="col">Status</th><th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>
          {#each destinations as d}
            <tr>
              <td class="mono small">{d.label}</td>
              <td class="dim">{d.saved_query_name}</td>
              <td class="mono dim small">{d.mode}</td>
              <td class="dim">{ago(d.last_run_at)}{#if d.last_result}{' · '}{d.last_result}{/if}</td>
              <td class="dim">{sched[d.schedule]}</td>
              <td><span class="pill {d.status}">{d.status === 'ok' ? 'OK' : d.status === 'warning' ? 'Skipped files' : 'Failed'}</span></td>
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
  .body { padding: 24px 28px; display: flex; flex-direction: column; gap: 26px; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr)); gap: 14px; }
  .stat { padding: 18px; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .stat strong { font-family: var(--display); font-size: 30px; letter-spacing: -0.03em; }
  .warn { color: var(--accent); }
  section { display: flex; flex-direction: column; gap: 12px; }
  .t { min-width: 760px; }
  .small { font-size: 13px; }
  .xs { font-size: 12px; }
  .problem { color: var(--accent); }
  .note { display: block; margin-top: 4px; color: var(--muted); font-family: var(--sans); }
  .subtle { color: var(--dim); border-color: transparent; }
  .nowrap { white-space: nowrap; }
  @media (max-width: 700px) { .body { padding: 16px; } }
</style>
