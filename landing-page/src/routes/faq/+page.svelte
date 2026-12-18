<script lang="ts">
  import SubPage from '$lib/landing/SubPage.svelte';

  export const FAQS = [
    {
      q: 'What is ShaleDB?',
      a: 'ShaleDB is an open-source zero-ETL query and verification engine written in Rust. It lets you run SQL-like ShaleQL queries directly over messy folders of Excel workbooks (.xlsx, .xls), PDFs, Word documents, PowerPoint decks, CSV/JSON files, receipt images, and cloud storage without writing custom Python parsers.'
    },
    {
      q: 'How does ShaleDB query spreadsheets with different column names and layouts?',
      a: 'When you declare the target schema with EXTRACT { ... }, ShaleDB detects header rows, metadata anchors, date ranges, and matching column headers per file layout automatically and caches the synthesized extraction plan for repeat runs.'
    },
    {
      q: 'What are Strict, Semantic, and Quarantine modes?',
      a: 'MODE STRICT (the default) stops and writes nothing if any file fails type checks or TotalCheck subtotal verification. MODE QUARANTINE sets invalid files aside with exact cell reasons while returning valid rows. MODE SEMANTIC scans large heterogeneous folders and skips unrelated tabs or cover sheets that do not match your requested schema.'
    },
    {
      q: 'How does cell-level provenance work?',
      a: 'Adding WITH PROVENANCE to a ShaleQL query attaches source file URI, sheet name, and cell coordinates (such as mga_apex_bordereau.xlsx > Q4_Bordereau > C5) in a _provenance column for every extracted row.'
    },
    {
      q: 'Does ShaleDB send my spreadsheets or PDFs to an LLM?',
      a: 'No. ShaleDB uses deterministic layout synthesis and fixed-point arithmetic verification locally in Rust at $0 LLM cost. Nothing is sent to third-party AI providers.'
    },
    {
      q: 'What file formats and cloud connectors are supported?',
      a: 'ShaleDB supports .xlsx, .xls, .csv, .tsv, .json, .pdf, .docx, .pptx, image perceptual deduplication, and PostgreSQL sources/sinks, plus remote storage URIs for s3://, gs://, gdrive://, dropbox://, sharepoint://, and onedrive://.'
    },
    {
      q: 'How fast is ShaleDB on large folders?',
      a: 'In public benchmarks across 1,000 workbooks, the first query indexes every file in 258.5 ms and repeat queries execute in 42.0 ms via sharded Arrow IPC and ZSTD-compressed Parquet backed by DataFusion 56.'
    },
    {
      q: 'Can AI agents query ShaleDB via MCP?',
      a: 'Yes. Run `shale mcp` (or install `pip install shaledb` / registry entry `io.github.jbcallv/shaledb`) to expose `shale_query` over stdio MCP to Claude, Cursor, and Antigravity so agents receive verified SQL rows instead of raw spreadsheet text.'
    },
    {
      q: 'What is the difference between open-source ShaleDB and Shale Cloud?',
      a: 'The core Rust engine, CLI, Python package, Docker image, and MCP server are free and Apache-2.0 licensed to self-host anywhere. Shale Cloud ($99/mo) adds hosted OAuth connections, scheduled folder syncs, a quarantine review inbox, and scheduled PostgreSQL syncs at dashboard.shaledb.com.'
    }
  ];

  const faqSchema = {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: FAQS.map((item) => ({
      '@type': 'Question',
      name: item.q,
      acceptedAnswer: { '@type': 'Answer', text: item.a }
    }))
  };
</script>

<SubPage
  title="Frequently Asked Questions"
  eyebrow="FAQ"
  description="Answers on how ShaleDB queries messy spreadsheets and PDFs with SQL, verifies math totals, traces cell provenance, and deploys self-hosted or in Shale Cloud."
  path="/faq"
  schemas={[faqSchema]}
>
  <div class="faq-list">
    {#each FAQS as item}
      <details open>
        <summary>{item.q}</summary>
        <p>{item.a}</p>
      </details>
    {/each}
  </div>

  <div class="cta-row">
    <a href="https://docs.shaledb.com" class="btn btn-p">Read full documentation</a>
    <a href="/compare" class="btn btn-s">Compare vs Python &amp; DuckDB</a>
    <a href="https://dashboard.shaledb.com" class="btn btn-s">Try Shale Cloud</a>
  </div>
</SubPage>

<style>
  .faq-list { display: flex; flex-direction: column; gap: 12px; }
  details { border: 1px solid #1e2127; background: #0e1013; border-radius: 12px; padding: 18px 20px; }
  summary { cursor: pointer; font-weight: 500; font-size: 17px; color: #ecedee; list-style: none; display: flex; justify-content: space-between; gap: 12px; align-items: center; }
  summary::-webkit-details-marker { display: none; }
  summary::after { content: '+'; color: #f0a35e; font: 500 18px 'IBM Plex Mono', monospace; }
  details[open] summary::after { content: '-'; }
  details p { margin: 12px 0 0; color: #b4b9bf; }
</style>
