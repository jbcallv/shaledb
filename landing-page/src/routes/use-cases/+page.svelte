<script lang="ts">
  import SubPage from '$lib/landing/SubPage.svelte';
</script>

<SubPage
  title="Use Cases: Query Messy Spreadsheets & PDFs With SQL"
  eyebrow="Use cases"
  description="Replace one-off Python parsers and manual spreadsheet consolidation across insurance loss runs, CRE rent rolls, M&A due diligence, freight audits, and AI agents."
  path="/use-cases"
>
  <p>ShaleDB queries folders of inconsistent Excel workbooks (<code>.xlsx</code>, <code>.xls</code>), PDFs, Word docs, CSV/JSON exports, and cloud storage (<code>s3://</code>, <code>gdrive://</code>, <code>dropbox://</code>, <code>sharepoint://</code>, <code>onedrive://</code>, <code>gs://</code>) directly in place using <strong>ShaleQL</strong>. Every query checks cross-row totals and attaches exact source cell coordinates (<code>_provenance</code>).</p>

  <div class="card-grid">
    <div class="card">
      <h3>Insurance loss runs &amp; bordereaux</h3>
      <p>Every carrier and MGA uses a different column layout and subtotal format. Query loss ratios across all partner files with cell provenance and hold any file whose totals fail verification.</p>
    </div>
    <div class="card">
      <h3>Commercial real estate underwriting</h3>
      <p>Consolidate broker rent rolls and T-12 operating statements without rebuilding macros or mapping templates per property.</p>
    </div>
    <div class="card">
      <h3>Private equity &amp; M&amp;A diligence</h3>
      <p>Scan heterogeneous seller workbooks and portfolio monthly packs in seconds, tracing consolidated EBITDA and working-capital figures back to source cells.</p>
    </div>
    <div class="card">
      <h3>Logistics, 3PL &amp; AP audits</h3>
      <p>Reconcile carrier rate sheets and multi-vendor invoice folders, flagging rows like non-numeric text or broken totals in quarantine instead of corrupting downstream Postgres tables.</p>
    </div>
  </div>

  <h2>Example: Multi-partner bordereau &amp; loss run query</h2>
  <p>Run one ShaleQL query over a Google Drive or local folder containing mismatched partner sheets and sync verified rows straight to PostgreSQL:</p>
  <pre><code>FROM source("gdrive://Finance/Partners/*.xlsx")
MODE QUARANTINE
EXTRACT &#123;
  program: STRING,
  premium: CURRENCY,
  losses:  CURRENCY
&#125;
WITH PROVENANCE
INTO postgres("postgres://fin-prod/reporting", table = "partner_losses", mode = "sync")</code></pre>

  <h2>Example: Invoice &amp; timesheet reconciliation</h2>
  <pre><code>WITH
  inv AS (
    FROM source("./invoices/invoice*.xlsx")
    MODE STRICT
    WHERE details IS NOT NULL AND amount &gt; 0
    EXTRACT &#123; bill_to: STRING, start_date: DATE, end_date: DATE, details: STRING?, amount: CURRENCY &#125;
  ),
  ts AS (
    FROM source("./timesheets/timesheet_*.xlsx")
    MODE STRICT
    WHERE mon IS NOT NULL
    EXTRACT &#123; consultant_name: STRING, week_ending: DATE, weekly_total: FLOAT &#125;
  )
FROM inv
JOIN ts ON inv.end_date = ts.week_ending
EXTRACT &#123; bill_to: STRING, consultant_name: STRING, amount: CURRENCY, weekly_total: FLOAT &#125;</code></pre>

  <h2>AI Agents via MCP (<code>shale mcp</code>)</h2>
  <p>Instead of pasting thousands of spreadsheet rows into an LLM context window where models hallucinate arithmetic, wire Claude, Cursor, or Antigravity to ShaleDB's official MCP server (<code>io.github.jbcallv/shaledb</code>). Agents execute deterministic SQL over local or cloud folders in milliseconds and receive checked values with exact source coordinates.</p>

  <div class="cta-row">
    <a href="https://docs.shaledb.com/docs/use-cases" class="btn btn-p">Read full query patterns</a>
    <a href="/compare" class="btn btn-s">Compare vs Python &amp; DuckDB</a>
    <a href="https://eximotech.zohobookings.com/4939300000000042045" class="btn btn-s">Book a 15-min data audit</a>
  </div>
</SubPage>
