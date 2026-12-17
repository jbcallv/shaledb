<script lang="ts">
  import { onMount } from 'svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Pixel from '$lib/components/Pixel.svelte';
  import { api, money, type Billing } from '$lib/api';

  const BOOK = 'https://eximotech.zohobookings.com/4939300000000042045';
  let b = $state<Billing | null>(null);
  let opening = $state('');
  let error = $state('');

  onMount(async () => {
    try {
      b = await api.billing();
    } catch (e) {
      error = (e as Error).message;
    }
  });

  // Stripe hosts checkout and the customer portal (card changes, cancel, receipts).
  async function go(which: 'checkout' | 'portal') {
    opening = which;
    error = '';
    try {
      const { url } = which === 'checkout' ? await api.checkout() : await api.portal();
      location.href = url;
    } catch (e) {
      error = (e as Error).message;
      opening = '';
    }
  }
  const features = ['Hosted Shale, nothing to install', 'One-click Drive, Dropbox, S3 & GCS', 'Quarantine inbox & one-click re-run', 'Scheduled syncs into Postgres', 'Audit-ready cell provenance'];
  const date = (iso: string) => new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
</script>

<PageHeader title="Billing" sub="Your plan, usage and invoices." />

<div class="body">
  {#if b}
    <div class="left">
      <section class="card plan">
        <div class="info">
          {#if b.plan === 'none'}
            <span class="pill off">No plan</span>
            <h2>Shale Cloud</h2>
            <p class="price">$99 <span>/ month</span></p>
            <p class="dim small">Start your workspace. Cancel anytime from this page.</p>
            <div class="acts"><button class="btn" onclick={() => go('checkout')} disabled={!!opening}>{opening ? 'Opening checkout…' : 'Start Shale Cloud'}</button></div>
          {:else}
            <span class="pill warning">Current plan</span>
            <h2>{b.plan === 'enterprise' ? 'Enterprise' : 'Shale Cloud'}</h2>
            <p class="price">{money(b.price_cents).replace('.00', '')} <span>/ {b.interval}</span></p>
            <p class="dim small">
              {#if b.renews_at}{b.cancel_at_period_end ? 'Ends' : 'Renews'} on {date(b.renews_at)}{/if}
              {#if b.card} · {b.card.brand} ending {b.card.last4}{/if}
            </p>
            <div class="acts">
              <button class="btn btn-ghost" onclick={() => go('portal')} disabled={!!opening}>{opening ? 'Opening…' : 'Manage payment'}</button>
              <button class="btn btn-ghost subtle" onclick={() => go('portal')} disabled={!!opening}>{b.cancel_at_period_end ? 'Resume plan' : 'Cancel plan'}</button>
            </div>
          {/if}
          {#if error}<p class="error-box">{error}</p>{/if}
        </div>
        <ul>{#each features as f}<li><span aria-hidden="true"></span>{f}</li>{/each}</ul>
      </section>

      <section class="stack">
        <h2 class="eyebrow">Invoices</h2>
        <div class="card table-wrap">
          <table class="t">
            <thead><tr><th scope="col">Date</th><th scope="col">Description</th><th scope="col" class="r">Amount</th><th scope="col">Status</th><th scope="col" class="r">Receipt</th></tr></thead>
            <tbody>
              {#each b.invoices as inv}
                <tr><td>{date(inv.date)}</td><td class="dim">Shale Cloud · monthly</td><td class="r mono">{money(inv.amount_cents)}</td><td><span class="pill {inv.status === 'paid' ? 'ok' : inv.status === 'open' ? 'warning' : 'off'}">{inv.status}</span></td><td class="r"><a href={inv.pdf_url} target="_blank" rel="noopener noreferrer">PDF</a></td></tr>
              {:else}
                <tr><td colspan="5" class="empty">No invoices yet.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    </div>

    <div class="right">
      <section class="card usage">
        <h2 class="eyebrow">Usage this month</h2>
        <div class="u"><span class="dim">Files processed</span><Pixel value={b.usage.files_processed.toLocaleString('en-US')} height={24} cell={4} /></div>
        <div class="u"><span class="dim">Queries run</span><Pixel value={b.usage.queries_run.toLocaleString('en-US')} on="#ECEDEE" off="rgba(236,237,238,.06)" height={24} cell={4} /></div>
        <div class="u"><span class="dim">Connected folders</span><Pixel value={String(b.usage.sources)} on="#ECEDEE" off="rgba(236,237,238,.06)" height={24} cell={4} /></div>
        <div class="u"><span class="dim">Members</span><Pixel value={String(b.usage.members)} on="#ECEDEE" off="rgba(236,237,238,.06)" height={24} cell={4} /></div>
        <p class="dim xs">No per-query or per-page fees.</p>
      </section>
      <section class="card ent">
        <h2>Need SSO, on-prem or a bigger team?</h2>
        <p class="muted small">Enterprise adds single sign-on, your own cloud and dedicated support.</p>
        <a href={BOOK} target="_blank" rel="noopener noreferrer" class="small strong">Book a call →</a>
      </section>
    </div>
  {:else if error}
    <p class="error-box">{error}</p>
  {:else}
    <p class="dim">Loading…</p>
  {/if}
</div>

<style>
  .body { padding: 32px 40px 56px; display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start; }
  .left { flex: 999 1 480px; min-width: 0; display: flex; flex-direction: column; gap: 20px; }
  .right { flex: 1 1 280px; max-width: 360px; display: flex; flex-direction: column; gap: 20px; }
  .plan { border-color: rgba(240, 163, 94, 0.35); padding: 26px; display: flex; flex-direction: column; gap: 24px; }
  .info { display: flex; flex-direction: column; gap: 10px; min-width: 240px; align-items: flex-start; }
  .info h2 { font-size: 26px; font-weight: 500; letter-spacing: -0.025em; }
  .price { font-size: 38px; font-weight: 500; letter-spacing: -0.035em; }
  .price span { font-size: 15px; font-weight: 500; color: var(--dim); letter-spacing: 0; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 6px; }
  .subtle { color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 22px 0 0; border-top: 1px solid var(--border); display: grid; grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr)); gap: 12px 24px; }
  li { display: flex; align-items: baseline; gap: 10px; font-size: 14px; color: var(--body); }
  li span { flex: none; width: 6px; height: 6px; background: var(--accent); transform: translateY(-2px); }
  .stack { display: flex; flex-direction: column; gap: 12px; }
  .t { min-width: 520px; }
  .usage { padding: 18px 20px; display: flex; flex-direction: column; }
  .u { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 12px 0; border-bottom: 1px solid var(--border); font-size: 13px; }
  .usage .eyebrow { margin-bottom: 4px; }
  .usage .xs { padding-top: 12px; }
  .ent { padding: 20px; display: flex; flex-direction: column; gap: 10px; }
  .ent h2 { font-size: 16px; }
  .small { font-size: 13px; }
  .xs { font-size: 12px; }
  .strong { font-weight: 600; }
  @media (max-width: 700px) { .body { padding: 16px; } .right { max-width: none; } }
</style>
