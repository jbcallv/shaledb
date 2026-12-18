<script lang="ts">
  import SubPage from '$lib/landing/SubPage.svelte';

  const compareFaq = {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: [
      {
        '@type': 'Question',
        name: 'How does ShaleDB compare to DuckDB for querying Excel files?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'DuckDB excels at clean, uniform tables (Parquet, CSV, uniform Excel tables), whereas ShaleDB is built for heterogeneous folders where every vendor changes headers, banner rows, merged cells, and subtotal rows. ShaleDB also enforces TotalCheck math verification, quarantines broken files, and attaches cell-level provenance.'
        }
      },
      {
        '@type': 'Question',
        name: 'How does ShaleDB compare to custom Python openpyxl or pdfplumber scripts?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Python ETL scripts break whenever a vendor shifts columns or adds a header row, and require a new parser per template. ShaleDB synthesizes layout plans per file format automatically in Rust, caches extracted Arrow IPC and ZSTD Parquet shards, and answers repeat queries in milliseconds.'
        }
      },
      {
        '@type': 'Question',
        name: 'Does ShaleDB use LLMs to parse spreadsheets or PDFs?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'No. ShaleDB runs deterministic layout inference and fixed-point verification locally in Rust at $0 LLM API cost, so data never leaves your environment and numbers are never guessed by a language model.'
        }
      }
    ]
  };
</script>

<SubPage
  title="ShaleDB vs. Python ETL, DuckDB, and LLM Extraction"
  eyebrow="Comparison"
  description="How ShaleDB compares against custom Python openpyxl/pdfplumber scripts, DuckDB/Polars, and LLM document parsing for querying messy multi-layout files."
  path="/compare"
  schemas={[compareFaq]}
>
  <p>Teams trying to query hundreds of inconsistent vendor spreadsheets, PDFs, or monthly close packs usually try one of three approaches: hand-coded Python parsers, analytical engines built for uniform tables, or sending raw documents to an LLM. ShaleDB solves the zero-ETL gap before data ever reaches your warehouse.</p>

  <table>
    <thead>
      <tr>
        <th>Capability</th>
        <th>ShaleDB</th>
        <th>Python (<code>openpyxl</code> / <code>pdfplumber</code>)</th>
        <th>DuckDB / Polars</th>
        <th>LLM Document Extraction</th>
      </tr>
    </thead>
    <tbody>
      <tr>
        <td><strong>Inconsistent layouts per file</strong></td>
        <td>Automatic layout synthesis per file</td>
        <td>Manual parser per vendor template</td>
        <td>Assumes uniform column headers</td>
        <td>Works, but prompt tuning drifts</td>
      </tr>
      <tr>
        <td><strong>Math verification (<code>TotalCheck</code>)</strong></td>
        <td>Built-in conservation checks (<code>&lt; $0.005</code>)</td>
        <td>Must write custom checks</td>
        <td>None at ingest</td>
        <td>Models frequently mis-add totals</td>
      </tr>
      <tr>
        <td><strong>Broken file handling</strong></td>
        <td><code>STRICT</code>, <code>QUARANTINE</code>, <code>SEMANTIC</code> modes</td>
        <td>Silent wrong data or script crash</td>
        <td>Fails query or skips schema</td>
        <td>Silent hallucinations</td>
      </tr>
      <tr>
        <td><strong>Cell-level audit trail</strong></td>
        <td>Built-in <code>_provenance</code> (file, sheet, cell)</td>
        <td>Manual bookkeeping</td>
        <td>Filename only</td>
        <td>Unreliable / approximate</td>
      </tr>
      <tr>
        <td><strong>Per-page API cost</strong></td>
        <td><strong>$0</strong> (100% deterministic Rust)</td>
        <td>$0 compute only</td>
        <td>$0 compute only</td>
        <td>Token / per-page API fees</td>
      </tr>
      <tr>
        <td><strong>Data privacy</strong></td>
        <td>Runs locally, in your VPC, or Cloud</td>
        <td>Local / self-hosted</td>
        <td>Local / self-hosted</td>
        <td>Usually requires external API DPA</td>
      </tr>
    </tbody>
  </table>

  <h2>Measured benchmarks</h2>
  <p>Because ShaleDB combines a stat-first <code>redb</code> catalog, declarative layout IR caching, parallel cold ingest via <code>rayon</code>, and DataFusion 56 over ZSTD-compressed Parquet, repeat queries avoid re-parsing unchanged files:</p>
  <ul>
    <li><strong>1,000-workbook public benchmark:</strong> <code>258.5 ms</code> cold read and index across 1,000 workbooks; <code>42.0 ms</code> on every repeat query; <strong>10 out of 10</strong> intentionally corrupted workbooks caught and held before reaching outputs.</li>
    <li><strong>5,000-row messy <code>.xlsx</code> (Criterion):</strong> <code>677 µs</code> warm query.</li>
    <li><strong>200 separate <code>.xlsx</code> files (5,000 rows, Criterion):</strong> <code>1.89 ms</code> warm query.</li>
    <li><strong>710 real EUSES corporate <code>.xls</code> files (<code>MODE SEMANTIC</code>):</strong> <code>784 ms</code> cold, <code>9 ms</code> warm.</li>
    <li><strong>626 SROIE receipt scans (<code>4961×7016</code> JPEG <code>dHash</code>):</strong> <code>1.69 s</code> cold, <code>8 ms</code> warm.</li>
  </ul>

  <h2>When should you still use DuckDB or Postgres?</h2>
  <p>ShaleDB does not try to replace your production database or warehouse. Keep PostgreSQL or DuckDB for normalized operational tables and BI dashboards; use ShaleDB at the messy file edge so you never have to write or maintain fragile ETL scripts to populate them (<code>INTO postgres(..., mode = "sync")</code>).</p>

  <div class="cta-row">
    <a href="https://docs.shaledb.com/docs/installation" class="btn btn-p">Install CLI (<code>pip install shaledb</code>)</a>
    <a href="/use-cases" class="btn btn-s">See real-world queries</a>
  </div>
</SubPage>
