<script lang="ts">
  import { onMount } from 'svelte';
  import { checkHealth, runShaleQuery, type QueryResponse } from '$lib/api';

  interface InvoiceRow {
    bill_to: string;
    start_date: string;
    end_date: string;
    details: string;
    rate: number;
    hours: number;
    amount: number;
    _provenance?: string;
  }

  interface TimesheetRow {
    consultant_name: string;
    week_ending: string;
    mon: number;
    tue: number;
    wed: number;
    thu: number;
    fri: number;
    weekly_total: number;
  }

  interface RiseRow {
    company_name: string;
    class_participants: number;
    total_public_cost: number;
    total_rise_cost: number;
    total_rise_savings: number;
  }

  let serverUrl = $state('http://127.0.0.1:8080');
  let online = $state(false);
  let loading = $state(false);
  let errorMsg = $state('');

  let invoices = $state<InvoiceRow[]>([]);
  let timesheets = $state<TimesheetRow[]>([]);
  let riseRows = $state<RiseRow[]>([]);
  let resumeHits = $state<number>(0);
  let totalQueryMs = $state(0);
  let totalProofs = $state(0);

  const totalBilled = $derived(invoices.reduce((s, r) => s + Number(r.amount || 0), 0));
  const totalInvoicedHours = $derived(invoices.reduce((s, r) => s + Number(r.hours || 0), 0));
  const totalLoggedHours = $derived(timesheets.reduce((s, r) => s + Number(r.weekly_total || 0), 0));
  const avgRate = $derived(totalInvoicedHours > 0 ? totalBilled / totalInvoicedHours : 0);
  const maxInvoice = $derived(Math.max(1, ...invoices.map((r) => Number(r.amount || 0))));
  const maxWeekly = $derived(Math.max(1, ...timesheets.map((r) => Number(r.weekly_total || 0))));
  const maxSavings = $derived(Math.max(1, ...riseRows.map((r) => Number(r.total_rise_savings || 0))));

  const dailyTotals = $derived([
    { day: 'Mon', hrs: timesheets.reduce((s, r) => s + Number(r.mon || 0), 0) },
    { day: 'Tue', hrs: timesheets.reduce((s, r) => s + Number(r.tue || 0), 0) },
    { day: 'Wed', hrs: timesheets.reduce((s, r) => s + Number(r.wed || 0), 0) },
    { day: 'Thu', hrs: timesheets.reduce((s, r) => s + Number(r.thu || 0), 0) },
    { day: 'Fri', hrs: timesheets.reduce((s, r) => s + Number(r.fri || 0), 0) }
  ]);
  const maxDaily = $derived(Math.max(1, ...dailyTotals.map((d) => d.hrs)));

  function money(v: number): string {
    return new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 }).format(v);
  }

  async function loadDashboard() {
    loading = true;
    errorMsg = '';
    online = await checkHealth(serverUrl);
    if (!online) {
      errorMsg = `ShaleDB server not reachable at ${serverUrl}. Start it with: ./target/release/shale serve --addr 127.0.0.1:8080`;
      loading = false;
      return;
    }

    try {
      const qInvoices = `FROM source("./test_data/invoice*.xlsx") AS inv MODE STRICT WHERE inv.details IS NOT NULL AND inv.amount > 0 EXTRACT { bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, rate: FLOAT?, hours: FLOAT?, amount: CURRENCY } ORDER BY inv.start_date ASC WITH PROVENANCE`;
      const qTimesheets = `FROM source("./test_data/timesheet_*.xlsx") AS ts MODE STRICT WHERE ts.mon IS NOT NULL EXTRACT { consultant_name: STRING, week_ending: DATE, mon: FLOAT?, tue: FLOAT?, wed: FLOAT?, thu: FLOAT?, fri: FLOAT?, weekly_total: FLOAT } ORDER BY ts.week_ending ASC`;
      const qRise = `FROM source("./test_data/external/euses/financial/processed/02rise.xls") AS e MODE STRICT EXTRACT { company_name: STRING, class_participants: INT, total_public_cost: CURRENCY, total_rise_cost: CURRENCY, total_rise_savings: CURRENCY } ORDER BY total_rise_savings DESC LIMIT 7`;
      const qCross = `WITH inv AS (FROM source("./test_data/invoice*.xlsx") MODE STRICT WHERE details IS NOT NULL EXTRACT { bill_to: STRING, amount: CURRENCY }), doc AS (FROM source("./test_data/resume.pdf") EXTRACT { page: INT, line: INT, text: STRING }) FROM inv JOIN doc ON CONTAINS(LOWER(doc.text), LOWER(inv.bill_to)) AGGREGATE COUNT(*) AS matches BY inv.bill_to`;

      const [rInv, rTs, rCross] = await Promise.all([
        runShaleQuery(serverUrl, qInvoices, {}),
        runShaleQuery(serverUrl, qTimesheets, {}),
        runShaleQuery(serverUrl, qCross, {})
      ]);

      let rRise: QueryResponse | null = null;
      try {
        rRise = await runShaleQuery(serverUrl, qRise, {});
      } catch {
        rRise = null;
      }

      invoices = rInv.rows as unknown as InvoiceRow[];
      timesheets = rTs.rows as unknown as TimesheetRow[];
      riseRows = (rRise?.rows as unknown as RiseRow[]) ?? [];
      resumeHits = Number((rCross.rows[0] as Record<string, unknown> | undefined)?.matches ?? 0);

      const allRes = [rInv, rTs, rCross, ...(rRise ? [rRise] : [])];
      totalQueryMs = allRes.reduce((s, r) => s + r.stats.elapsed_ms, 0);
      totalProofs = allRes.reduce(
        (s, r) => s + r.verifications.reduce((a, v) => a + v.checks_passed, 0),
        0
      );
    } catch (e) {
      errorMsg = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  onMount(loadDashboard);
</script>

<div class="dash">
  <header class="dash-head">
    <div>
      <h1>Consulting & Financial Analytics</h1>
      <p>Live metrics queried directly from raw Excel invoices, timesheets, PDFs, and EUSES workbooks via ShaleQL</p>
    </div>
    <div class="head-actions">
      <span class="pill ok">Engine Latency: {totalQueryMs} ms total</span>
      {#if totalProofs > 0}
        <span class="pill proof">✓ {totalProofs} Accounting Proofs Verified</span>
      {/if}
      <button class="btn" disabled={loading} onclick={loadDashboard}>
        {loading ? 'Refreshing...' : 'Refresh'}
      </button>
    </div>
  </header>

  {#if errorMsg}
    <div class="err">{errorMsg}</div>
  {/if}

  <section class="kpis">
    <div class="kpi">
      <div class="kpi-label">Total Billed Revenue</div>
      <div class="kpi-val accent">{money(totalBilled)}</div>
      <div class="kpi-sub">{invoices.length} verified invoice periods · {invoices[0]?.bill_to ?? '—'}</div>
    </div>
    <div class="kpi">
      <div class="kpi-label">Invoiced vs Logged Hours</div>
      <div class="kpi-val">{totalInvoicedHours.toFixed(0)} <span class="unit">inv</span> / {totalLoggedHours.toFixed(1)} <span class="unit">logged</span></div>
      <div class="kpi-sub">{timesheets.length} weekly timesheets · {timesheets[0]?.consultant_name ?? '—'}</div>
    </div>
    <div class="kpi">
      <div class="kpi-label">Effective Hourly Rate</div>
      <div class="kpi-val">{money(avgRate)}<span class="unit">/hr</span></div>
      <div class="kpi-sub">Cross-checked against invoice line items</div>
    </div>
    <div class="kpi">
      <div class="kpi-label">Cross-Document Client Link</div>
      <div class="kpi-val">{resumeHits > 0 ? 'Verified' : '—'}</div>
      <div class="kpi-sub">{resumeHits} matched invoice × resume.pdf records</div>
    </div>
  </section>

  <section class="charts">
    <div class="card">
      <h2>Revenue by Billing Period</h2>
      <div class="bars">
        {#each invoices as inv}
          <div class="bar-row">
            <div class="bar-label">{inv.start_date} → {inv.end_date}</div>
            <div class="bar-track">
              <div class="bar-fill" style="width: {(Number(inv.amount) / maxInvoice) * 100}%"></div>
            </div>
            <div class="bar-num">{money(Number(inv.amount))}</div>
          </div>
        {/each}
      </div>
    </div>

    <div class="card">
      <h2>Weekly Logged Hours & Daily Distribution</h2>
      <div class="bars">
        {#each timesheets as ts}
          <div class="bar-row">
            <div class="bar-label">Week {ts.week_ending}</div>
            <div class="bar-track">
              <div class="bar-fill blue" style="width: {(Number(ts.weekly_total) / maxWeekly) * 100}%"></div>
            </div>
            <div class="bar-num">{Number(ts.weekly_total).toFixed(1)} hrs</div>
          </div>
        {/each}
      </div>
      <div class="weekday-grid">
        {#each dailyTotals as d}
          <div class="day-col">
            <div class="day-bar-wrap">
              <div class="day-bar" style="height: {(d.hrs / maxDaily) * 100}%"></div>
            </div>
            <div class="day-hrs">{d.hrs.toFixed(1)}h</div>
            <div class="day-name">{d.day}</div>
          </div>
        {/each}
      </div>
    </div>
  </section>

  <section class="bottom-grid">
    <div class="card">
      <h2>Verified Invoice Ledger (Source-Linked)</h2>
      <table>
        <thead>
          <tr>
            <th>Client</th>
            <th>Period</th>
            <th>Details</th>
            <th>Hours</th>
            <th>Amount</th>
            <th>Provenance</th>
          </tr>
        </thead>
        <tbody>
          {#each invoices as inv}
            <tr>
              <td>{inv.bill_to}</td>
              <td>{inv.start_date} → {inv.end_date}</td>
              <td>{inv.details}</td>
              <td>{inv.hours}</td>
              <td class="num">{money(Number(inv.amount))}</td>
              <td class="prov">{inv._provenance ?? ''}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if riseRows.length > 0}
      <div class="card">
        <h2>Top Organizations by RISE Program Savings (EUSES)</h2>
        <div class="bars">
          {#each riseRows as row}
            <div class="bar-row">
              <div class="bar-label" title={row.company_name}>{row.company_name}</div>
              <div class="bar-track">
                <div class="bar-fill" style="width: {(Number(row.total_rise_savings) / maxSavings) * 100}%"></div>
              </div>
              <div class="bar-num">{money(Number(row.total_rise_savings))}</div>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </section>
</div>

<style>
  .dash { max-width: 1280px; margin: 0 auto; padding: 20px; display: flex; flex-direction: column; gap: 18px; }
  .dash-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; flex-wrap: wrap; }
  .dash-head h1 { margin: 0; font-size: 20px; }
  .dash-head p { margin: 4px 0 0; color: var(--muted); font-size: 13px; }
  .head-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .pill { font-size: 12px; padding: 4px 10px; border-radius: 99px; background: var(--panel); border: 1px solid var(--border); }
  .pill.ok { color: var(--accent); border-color: rgba(62, 207, 142, 0.35); }
  .pill.proof { color: var(--accent); background: var(--accent-dim); border-color: transparent; }
  .btn { background: var(--accent); color: #07130d; border: none; border-radius: 6px; padding: 6px 14px; font-weight: 600; cursor: pointer; }
  .err { padding: 10px 14px; background: rgba(248, 113, 113, 0.12); border: 1px solid var(--danger); border-radius: 8px; color: var(--danger); font-family: var(--mono); }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px; }
  .kpi { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 14px 16px; }
  .kpi-label { font-size: 11px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
  .kpi-val { font-size: 26px; font-weight: 700; margin: 6px 0 4px; }
  .kpi-val.accent { color: var(--accent); }
  .unit { font-size: 13px; font-weight: 500; color: var(--muted); }
  .kpi-sub { font-size: 12px; color: var(--muted); }
  .charts { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .bottom-grid { display: grid; grid-template-columns: 1.4fr 1fr; gap: 14px; }
  @media (max-width: 960px) { .charts, .bottom-grid { grid-template-columns: 1fr; } }
  .card { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px; overflow-x: auto; }
  .card h2 { margin: 0 0 14px; font-size: 14px; color: var(--text); }
  .bars { display: flex; flex-direction: column; gap: 10px; }
  .bar-row { display: grid; grid-template-columns: 170px 1fr 82px; align-items: center; gap: 10px; font-size: 12px; }
  .bar-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .bar-track { height: 10px; background: var(--bg); border-radius: 99px; overflow: hidden; border: 1px solid var(--border); }
  .bar-fill { height: 100%; background: var(--accent); border-radius: 99px; }
  .bar-fill.blue { background: #60a5fa; }
  .bar-num { text-align: right; font-family: var(--mono); font-weight: 600; }
  .weekday-grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; margin-top: 18px; padding-top: 14px; border-top: 1px solid var(--border); }
  .day-col { display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .day-bar-wrap { width: 22px; height: 56px; background: var(--bg); border: 1px solid var(--border); border-radius: 4px; display: flex; align-items: flex-end; overflow: hidden; }
  .day-bar { width: 100%; background: #60a5fa; }
  .day-hrs { font-family: var(--mono); font-size: 11px; }
  .day-name { font-size: 11px; color: var(--muted); }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th, td { padding: 8px 10px; border-bottom: 1px solid var(--border); text-align: left; }
  th { color: var(--muted); font-weight: 600; font-size: 11px; text-transform: uppercase; }
  td.num { font-family: var(--mono); font-weight: 600; color: var(--accent); }
  td.prov { font-family: var(--mono); font-size: 11px; color: var(--muted); }
</style>
