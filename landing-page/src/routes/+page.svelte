<script lang="ts">
  import Logo from '$lib/landing/Logo.svelte';
  import Pipeline from '$lib/landing/Pipeline.svelte';

  const SALES = 'mailto:sales@eximotech.com';
  const BOOK = 'https://eximotech.zohobookings.com/4939300000000042045';
  let menuOpen = $state(false);
  const GITHUB = 'https://github.com/jbcallv/shaledb';
  const DOCS = 'https://docs.shaledb.com';
  const DASHBOARD = 'https://dashboard.shaledb.com';
  const START = 'https://docs.shaledb.com/docs/installation';

  type Mode = 'strict' | 'semantic' | 'quarantine';
  let mode = $state<Mode>('strict');
  let copied = $state(false);
  type InstallKind = 'pip' | 'docker' | 'source';
  let installKind = $state<InstallKind>('pip');
  let demoVideo = $state<HTMLVideoElement | null>(null);
  let videoPlaying = $state(false);
  let hasStarted = $state(false);

  const modes: { id: Mode; label: string; text: string; file: string; badges: string[] }[] = [
    { id: 'strict', label: 'Strict', file: 'vendor_invoices.shql', badges: ['totals match', 'types verified', '_provenance tracked'],
      text: 'Stops on anything that doesn’t add up. Use it when the numbers go into your books.' },
    { id: 'semantic', label: 'Semantic', file: 'discover_lake.shql', badges: ['schema auto-inferred', 'skips mismatches', '$0 LLM cost'],
      text: 'Skims thousands of files you’ve never opened and skips the ones that don’t fit. No LLM calls, so it costs $0 to run.' },
    { id: 'quarantine', label: 'Quarantine', file: 'receipts_quarantine.shql', badges: ['strict per file', 'bad files isolated', 'run continues'],
      text: 'Sets bad files aside and keeps going, so one broken PDF never stops the run.' }
  ];
  const current = $derived(modes.find((m) => m.id === mode)!);

  const installs: { id: InstallKind; label: string; cmd: string }[] = [
    { id: 'pip', label: 'pip', cmd: 'pip install shaledb' },
    { id: 'docker', label: 'Docker', cmd: 'docker pull ghcr.io/jbcallv/shaledb' },
    { id: 'source', label: 'Source', cmd: 'cargo build --release --bin shale' }
  ];
  const installCmd = $derived(installs.find((x) => x.id === installKind)!.cmd);

  async function copy() {
    try { await navigator.clipboard.writeText(installCmd); } catch {}
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  function playDemo() {
    hasStarted = true;
    demoVideo?.play().catch(() => {});
  }
</script>

<svelte:head>
  <title>ShaleDB · Your files are already a database</title>
  <meta name="description" content="Zero-ETL Rust query and verification engine for spreadsheets, PDFs, receipts, and Postgres. Cell-level provenance and arithmetic checks with zero LLM calls." />
  <meta property="og:title" content="ShaleDB · Query the mess. Prove the numbers." />
  <meta property="og:description" content="Query spreadsheets, PDFs, and scanned receipts directly at rest with deterministic layout synthesis and cell provenance." />
  <meta name="theme-color" content="#0A0B0D" />
  <link rel="canonical" href="https://shaledb.com/" />
  <meta property="og:url" content="https://shaledb.com/" />
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content="ShaleDB" />
  <meta name="twitter:card" content="summary" />
  <meta name="twitter:title" content="ShaleDB · Query the mess. Prove the numbers." />
  <meta name="twitter:description" content="Turn spreadsheets, PDFs and scans into verified answers in milliseconds. Free for developers." />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous" />
  <link href="https://fonts.googleapis.com/css2?family=Inter+Tight:wght@500;600;700&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap" rel="stylesheet" />
</svelte:head>

<div class="site">
  <header class="top">
    <nav class="wrap nav" aria-label="Main">
      <a href="/" class="brand" aria-label="ShaleDB home"><Logo /> <span>shale<em>db</em></span></a>
      <div class="links">
        <a href="#how">How it works</a>
        <a href="#teams">Use cases</a>
        <a href="#pricing">Pricing</a>
        <a href={DOCS}>Docs</a>
        <a href={DASHBOARD}>Dashboard</a>
        <a href={GITHUB}>GitHub</a>
      </div>
      <div class="nav-r">
        <a href={DASHBOARD} class="btn btn-sm">Launch Cloud</a>
        <button type="button" class="burger" aria-label="Menu" aria-expanded={menuOpen} aria-controls="mnav" onclick={() => (menuOpen = !menuOpen)}>
          <svg viewBox="0 0 24 24" aria-hidden="true">{#if menuOpen}<path d="M6 6l12 12M18 6L6 18" />{:else}<path d="M4 7h16M4 12h16M4 17h16" />{/if}</svg>
        </button>
      </div>
    </nav>
    {#if menuOpen}
      <div id="mnav" class="mnav">
        {#each [['#how', 'How it works'], ['#teams', 'Use cases'], ['#pricing', 'Pricing'], [DOCS, 'Docs'], [DASHBOARD, 'Dashboard'], [GITHUB, 'GitHub']] as [href, label]}
          <a {href} onclick={() => (menuOpen = false)}>{label}</a>
        {/each}
      </div>
    {/if}
  </header>

  <main>
    <!-- HERO -->
    <section class="hero">
      <svg class="strata" preserveAspectRatio="none" viewBox="0 0 1440 900" aria-hidden="true">
        <g fill="none" stroke="#1A1D22"><path d="M0 120 C 300 90, 520 160, 820 120 S 1240 70, 1440 110" /><path d="M0 180 C 320 150, 540 220, 840 176 S 1250 130, 1440 170" /><path d="M0 250 C 340 215, 560 290, 860 240 S 1260 200, 1440 240" /><path d="M0 330 C 360 290, 580 370, 880 316 S 1270 280, 1440 320" /><path d="M0 420 C 380 375, 600 460, 900 404 S 1280 370, 1440 410" /></g>
      </svg>
      <div class="wrap hero-in">
        <a href={GITHUB} class="pill"><span>v0.1.2 · Apache-2.0</span><i class="more">Rust engine · local &amp; cloud</i> <b aria-hidden="true">→</b></a>
        <h1>Query the mess.<br /><span class="acc">Prove the numbers.</span></h1>
        <p class="lede">Point ShaleDB at folders of vendor spreadsheets, PDFs, scanned receipts, and Postgres tables. Query them directly at rest in milliseconds, verify line-item totals in fixed-point math, and trace every number back to its exact cell.</p>
        <div class="ctas">
          <a href={START} class="btn">Get started free <span aria-hidden="true">→</span></a>
          <a href={BOOK} target="_blank" rel="noopener noreferrer" class="btn btn-ghost">Book a 15-min data audit</a>
        </div>
      </div>
      <div class="wrap demo"><Pipeline /></div>
    </section>

    <!-- FORMATS -->
    <section class="formats wrap">
      <p class="eyebrow muted">Works with what you already have</p>
      <ul class="chips">
        <li>Excel &amp; Google Sheets exports</li><li>PDF invoices &amp; statements</li><li>Word &amp; PowerPoint</li><li>CSV &amp; JSON</li><li>Scanned receipts &amp; photos</li><li>PostgreSQL</li><li>Google Drive &amp; Dropbox</li><li>Amazon S3 &amp; GCS</li><li>OneDrive &amp; SharePoint (CLI / Enterprise)</li>
      </ul>
    </section>

    <!-- WHY -->
    <section class="sec wrap">
      <div class="head">
        <p class="eyebrow">Architecture</p>
        <h2>Direct queries over messy operational files, verified before delivery.</h2>
        <p class="sub">Teams usually spend weeks maintaining brittle per-vendor parsers, or pasting spreadsheets into chat tools and hoping the sums reconcile. Shale synthesizes the layout once and checks the arithmetic on every file.</p>
      </div>
      <div class="grid4 specs">
        <article class="spec">
          <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="3" /><path d="M3 9h18M9 3v18" /></svg>
          <h3>Template synthesis</h3>
          <p>Point Shale at a folder or Drive. It discovers column layouts once per template, even when every supplier formats sheets differently.</p>
        </article>
        <article class="spec">
          <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l8 3v6c0 4.5-3.4 8.2-8 9-4.6-.8-8-4.5-8-9V6z" /><path d="M8.5 12l2.5 2.5 4.5-5" /></svg>
          <h3>Fixed-point verification</h3>
          <p>Line items are reconciled against subtotals, tax lines, and grand totals in scaled integer math, with cell-level provenance on every row.</p>
        </article>
        <article class="spec">
          <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M13 2L4 14h7l-1 8 9-12h-7z" /></svg>
          <h3>Warm Arrow &amp; Parquet cache</h3>
          <p>First-read parsing populates a content-addressed index; repeat queries across hundreds of workbooks execute in single-digit milliseconds.</p>
        </article>
        <article class="spec">
          <svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
          <h3>Zero LLM runtime cost</h3>
          <p>Deterministic extraction means no per-page token bills, no non-deterministic hallucinations, and full self-hosted execution inside your VPC.</p>
        </article>
      </div>
    </section>

    <!-- HOW -->
    <section id="how" class="sec wrap">
      <div class="head">
        <p class="eyebrow">How it works</p>
        <h2>Three steps from raw directories to verified tables.</h2>
      </div>
      <ol class="steps">
        <li class="step"><span class="num">01</span><h3>Connect files where they sit</h3><p>Local paths, Google Drive, Dropbox, Amazon S3, GCS, HTTP links, or Postgres. Nothing gets copied until you sink output.</p></li>
        <li class="step hot"><span class="num">02</span><h3>Synthesize layout &amp; prove math</h3><p>Column headers, European decimals, and totals blocks are mapped automatically; mismatched files stop or route to quarantine.</p></li>
        <li class="step"><span class="num">03</span><h3>Query or sync downstream</h3><p>Inspect rows interactively or stream incremental syncs straight into Postgres, CSV, Parquet, dashboards, or MCP-enabled agents.</p></li>
      </ol>
    </section>

    <!-- DEMO VIDEO -->
    <section id="demo" class="sec wrap">
      <div class="head">
        <p class="eyebrow">See it work</p>
        <h2>Two minutes from messy partner files to a verified answer.</h2>
        <p class="sub">Three loss runs in three layouts, one query, the bad file set aside, and every number traced to the cell it came from.</p>
      </div>
      <div class="vid">
        <video
          bind:this={demoVideo}
          controls={hasStarted}
          preload="metadata"
          playsinline
          poster="/media/exec_walkthrough_poster.jpg"
          width="1920"
          height="1080"
          onplay={() => { hasStarted = true; videoPlaying = true; }}
          onpause={() => (videoPlaying = false)}
          onended={() => (videoPlaying = false)}
        >
          <source src="/media/exec_walkthrough_1080p.mp4" type="video/mp4" />
        </video>
        {#if !videoPlaying}
          <button type="button" class="vid-play" aria-label="Play walkthrough video" onclick={playDemo}>
            <span class="play-ring"><svg viewBox="0 0 24 24" aria-hidden="true"><polygon points="9,6 19,12 9,18" /></svg></span>
            <span>Watch walkthrough (1:48)</span>
          </button>
        {/if}
      </div>
    </section>

    <!-- USE CASES -->
    <section id="teams" class="sec wrap">
      <div class="head">
        <p class="eyebrow">Use cases</p>
        <h2>Built for teams buried in vendor files.</h2>
      </div>
      <div class="grid4">
        <article class="card"><h3>Finance &amp; controllers</h3><p>Consolidate invoices, bank exports, and close schedules across entities without writing custom scripts for each subsidiary.</p></article>
        <article class="card"><h3>Supply chain &amp; ops</h3><p>Query carrier rate sheets, timesheets, and purchase orders sent in inconsistent partner templates using one uniform schema.</p></article>
        <article class="card"><h3>Audit &amp; compliance</h3><p>Retain file, sheet, row, and column provenance on every extracted cell alongside deterministic arithmetic proof.</p></article>
        <article class="card"><h3>Agent pipelines</h3><p>Expose verified tabular queries over MCP or HTTP instead of stuffing raw PDF text into LLM context windows.</p></article>
      </div>
    </section>

    <!-- BENCH -->
    <section class="sec wrap bench">
      <div class="bench-l">
        <p class="eyebrow">Measured performance</p>
        <p class="big">677<span> µs</span></p>
        <p class="sub">warm query across a 5,000-row workbook. First-read synthesis and indexing run once per file state.</p>
      </div>
      <div class="tbl">
        <table>
          <thead><tr><th scope="col">Workload</th><th scope="col" class="r">Cold read</th><th scope="col" class="r">Warm query</th></tr></thead>
          <tbody>
            <tr><th scope="row">Single 5,000-row workbook</th><td class="r dim">n/a</td><td class="r acc">677 µs</td></tr>
            <tr><th scope="row">200 multi-sheet spreadsheets</th><td class="r dim">n/a</td><td class="r acc">1.89 ms</td></tr>
            <tr><th scope="row">710 corporate spreadsheets (EUSES)</th><td class="r">784 ms</td><td class="r acc">9 ms</td></tr>
            <tr><th scope="row">626 scanned store receipts (OCR)</th><td class="r">1.69 s</td><td class="r acc">8 ms</td></tr>
          </tbody>
        </table>
        <p class="note">Apple Silicon release build, single machine. <a href="https://github.com/jbcallv/shaledb#measured-performance" target="_blank" rel="noopener noreferrer">Reproduce from benchmarks/.</a></p>
      </div>
    </section>

    <!-- DEVELOPERS -->
    <section id="developers" class="sec wrap dev">
      <div class="dev-l">
        <p class="eyebrow">ShaleQL</p>
        <h2>Declarative queries over messy files.</h2>
        <p class="sub">Declare the output schema and strictness mode once. Run identical queries from the CLI, HTTP server, Python package, or MCP.</p>
        <div class="tabs" role="tablist" aria-label="Run mode">
          {#each modes as m}
            <button type="button" role="tab" aria-selected={mode === m.id} class:on={mode === m.id} onclick={() => (mode = m.id)}>{m.label}</button>
          {/each}
        </div>
        <p class="mode-text">{current.text}</p>
        <div class="install-wrap">
          <div class="itabs" role="tablist" aria-label="Install method">
            {#each installs as item}
              <button type="button" role="tab" aria-selected={installKind === item.id} class:on={installKind === item.id} onclick={() => { installKind = item.id; copied = false; }}>{item.label}</button>
            {/each}
          </div>
          <button type="button" class="install" onclick={copy}><span class="dim">$</span> <code>{installCmd}</code> <b>{copied ? 'Copied' : 'Copy'}</b></button>
        </div>
      </div>
      <div class="code">
        <div class="code-bar"><span>{current.file}</span><b>ShaleQL</b></div>
        {#if mode === 'strict'}
<pre><span class="k">FROM</span> source(<span class="s">"./invoices/**/*.xlsx"</span>)
<span class="k">MODE</span> STRICT
<span class="k">EXTRACT</span> {'{'}
  vendor: <span class="t">STRING</span>,
  date:   <span class="t">DATE</span>,
  amount: <span class="t">CURRENCY</span>
{'}'}
<span class="k">WITH PROVENANCE</span>
<span class="k">INTO</span> postgres(<span class="s">"postgres://fin-prod/reporting"</span>,
              table = <span class="s">"invoices"</span>,
              mode = <span class="s">"sync"</span>)
<span class="k">VALUES</span> (vendor, date, amount, _provenance)</pre>
        {:else if mode === 'semantic'}
<pre><span class="k">FROM</span> source(<span class="s">"./archive"</span>)
<span class="k">MODE</span> SEMANTIC
<span class="k">WHERE</span> SEMANTIC(<span class="s">"quarterly budget"</span>)
<span class="k">EXTRACT</span> *
<span class="k">LIMIT</span> 50

<span class="c">-- WHERE comes before EXTRACT; unmatched files are skipped</span></pre>
        {:else}
<pre><span class="k">FROM</span> source(<span class="s">"gdrive://Finance/Receipts"</span>)
<span class="k">MODE</span> QUARANTINE
<span class="k">EXTRACT</span> {'{'}
  merchant: <span class="t">STRING</span>,
  total:    <span class="t">CURRENCY</span>
{'}'}
<span class="k">INTO</span> parquet(<span class="s">"./out/receipts.parquet"</span>)</pre>
        {/if}
        <div class="code-foot">{#each current.badges as b}<span><b>✓</b> {b}</span>{/each}</div>
      </div>
    </section>

    <!-- PRICING -->
    <section id="pricing" class="sec wrap">
      <div class="head center">
        <p class="eyebrow">Pricing</p>
        <h2>Free to build with. Pay when you want us to run it.</h2>
      </div>
      <div class="plans">
        <article class="plan">
          <h3>Developer</h3>
          <p class="price">Free <span>forever</span></p>
          <p class="pdesc">The full open-source engine on your own machine.</p>
          <ul>
            <li>Every file type and database</li>
            <li>Totals checking and source tracking</li>
            <li>Command line, HTTP API and MCP server</li>
            <li>Community support on GitHub</li>
          </ul>
          <a href={START} class="btn btn-ghost">Get started</a>
        </article>
        <article class="plan hot">
          <p class="badge">Hosted</p>
          <h3>Shale Cloud</h3>
          <p class="price"><small>From</small> $99 <span>/ mo</span></p>
          <p class="pdesc">We host and run Shale for you. Nothing to install.</p>
          <ul>
            <li>Everything in Developer</li>
            <li>Google Drive, Dropbox, Amazon S3 &amp; GCS sync</li>
            <li>Quarantine inbox &amp; one-click file re-run</li>
            <li>Scheduled Postgres syncs &amp; cell-level provenance</li>
          </ul>
          <a href={DASHBOARD} class="btn">Start Shale Cloud</a>
        </article>
        <article class="plan">
          <h3>Enterprise</h3>
          <p class="price">Custom</p>
          <p class="pdesc">For regulated teams and large document volumes.</p>
          <ul>
            <li>Deploy in your cloud or on-prem</li>
            <li>Single sign-on and audit logs</li>
            <li>OneDrive, SharePoint &amp; custom connectors</li>
            <li>Dedicated support and SLA</li>
          </ul>
          <a href={BOOK} target="_blank" rel="noopener noreferrer" class="btn btn-ghost">Book a call</a>
        </article>
      </div>
    </section>

    <!-- CTA -->
    <section class="sec wrap">
      <div class="final">
        <svg class="strata" preserveAspectRatio="none" viewBox="0 0 1200 400" aria-hidden="true"><g fill="none" stroke="#1A1D22"><path d="M0 300 C 300 270, 600 330, 900 290 S 1150 260, 1200 280" /><path d="M0 340 C 320 310, 620 370, 920 330 S 1160 300, 1200 320" /><path d="M0 380 C 340 350, 640 410, 940 370 S 1170 340, 1200 360" /></g></svg>
        <Logo size={56} />
        <h2>Your files are already a database.</h2>
        <p class="sub">Query messy folders in place, verify the math, and sync clean rows to Postgres or Parquet.</p>
        <div class="ctas">
          <a href={START} class="btn">Get started free</a>
          <a href={SALES} class="btn btn-ghost">sales@eximotech.com</a>
        </div>
      </div>
    </section>
  </main>

  <footer class="foot">
    <div class="wrap foot-in">
      <div class="brand small"><Logo size={22} /> <span>shale<em>db</em></span> <small>by EximoTech · Apache-2.0 · © 2026</small></div>
      <div class="flinks"><a href={DOCS}>Docs</a><a href={DASHBOARD}>Dashboard</a><a href="#pricing">Pricing</a><a href={GITHUB}>GitHub</a><a href="/privacy">Privacy</a><a href="/terms">Terms</a><a href={SALES}>sales@eximotech.com</a></div>
    </div>
  </footer>
</div>

<style>
  :global(html) { scroll-behavior: smooth; background: #0a0b0d; }
  .site { background: #0a0b0d; color: #ecedee; font-family: Inter, system-ui, sans-serif; font-size: 16px; line-height: 1.55; overflow-x: clip; -webkit-font-smoothing: antialiased; }
  .site a { color: inherit; text-decoration: none; }
  .wrap { max-width: 1200px; margin: 0 auto; padding: 0 24px; }
  h1, h2, h3 { font-family: 'Inter Tight', Inter, sans-serif; margin: 0; letter-spacing: -0.03em; }
  p { margin: 0; }
  .acc { color: #f0a35e; }
  .dim, .muted { color: #80868e; }

  .top { position: sticky; top: 0; z-index: 10; border-bottom: 1px solid #1a1d22; background: rgba(10, 11, 13, 0.8); backdrop-filter: blur(12px); }
  .nav { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding-top: 14px; padding-bottom: 14px; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .brand span { font-family: 'Inter Tight', Inter, sans-serif; font-weight: 700; font-size: 21px; letter-spacing: -0.03em; }
  .brand em { font-style: normal; color: #80868e; font-weight: 600; }
  .links { display: flex; gap: 28px; font-size: 14px; }
  .links a { color: #b4b9bf; }
  .links a:hover, .flinks a:hover { color: #f0a35e; }

  .btn { display: inline-flex; align-items: center; gap: 8px; min-height: 48px; padding: 0 22px; border-radius: 10px; background: #f0a35e; color: #1a1206 !important; font-weight: 600; font-size: 15px; transition: background 0.15s, transform 0.15s; }
  .btn:hover { background: #f6b97f; transform: translateY(-1px); }
  .btn-sm { min-height: 44px; padding: 0 16px; font-size: 14px; }
  .btn-ghost { background: transparent; border: 1px solid #2a2e35; color: #ecedee !important; }
  .btn-ghost:hover { background: #111317; border-color: #3a3f47; }

  .hero { position: relative; padding: 40px 0 40px; background: radial-gradient(ellipse 80% 55% at 50% -10%, rgba(240, 163, 94, 0.11), rgba(240, 163, 94, 0.03) 48%, transparent 74%); }
  .strata { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0.6; pointer-events: none; }
  .hero-in { position: relative; text-align: center; display: flex; flex-direction: column; align-items: center; gap: 20px; }
  .pill { display: inline-flex; align-items: center; gap: 10px; border: 1px solid #2a2e35; background: #111317; border-radius: 999px; padding: 6px 14px 6px 6px; font-size: 13px; color: #b4b9bf; }
  .pill span { background: rgba(240, 163, 94, 0.14); color: #f0a35e; border-radius: 999px; padding: 3px 10px; font-weight: 600; }
  .pill b { color: #f0a35e; }
  .pill i { font-style: normal; }
  .pill span { white-space: nowrap; }
  h1 { font-size: clamp(44px, 6.6vw, 84px); line-height: 0.98; letter-spacing: -0.045em; font-weight: 700; }
  .lede { max-width: 760px; font-size: clamp(17px, 1.6vw, 20px); color: #a3a9b0; }
  .ctas { display: flex; flex-wrap: wrap; justify-content: center; gap: 12px; }
  .demo { position: relative; margin-top: 36px; }

  .formats { padding-top: 56px; display: flex; flex-direction: column; align-items: center; gap: 22px; }
  .eyebrow { font-family: 'JetBrains Mono', monospace; font-size: 12px; letter-spacing: 0.14em; text-transform: uppercase; color: #f0a35e; }
  .eyebrow.muted { color: #80868e; }
  .chips { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; }
  .chips li { border: 1px solid #22262c; border-radius: 999px; padding: 8px 16px; font-size: 14px; color: #c5c9ce; }

  .sec { padding-top: 120px; }
  .head { display: flex; flex-direction: column; gap: 16px; max-width: 780px; margin-bottom: 48px; }
  .head.center { margin-left: auto; margin-right: auto; text-align: center; align-items: center; }
  h2 { font-size: clamp(32px, 4vw, 52px); line-height: 1.05; letter-spacing: -0.035em; font-weight: 700; }
  .sub { font-size: 18px; color: #a3a9b0; }

  .grid4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 16px; }
  .grid4.specs { gap: 28px 24px; }
  .vid { position: relative; border: 1px solid #1e2127; border-radius: 18px; overflow: hidden; background: #0b0e14; box-shadow: 0 40px 120px rgba(0,0,0,.45); }
  .vid video { display: block; width: 100%; height: auto; aspect-ratio: 16 / 9; background: #0b0e14; }
  .vid-play { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; background: rgba(10, 11, 13, 0.34); border: 0; color: #ecedee; font: 600 14px Inter, sans-serif; cursor: pointer; transition: background 0.18s; }
  .vid-play:hover { background: rgba(10, 11, 13, 0.22); }
  .play-ring { width: 68px; height: 68px; border-radius: 50%; display: inline-flex; align-items: center; justify-content: center; background: rgba(240, 163, 94, 0.94); color: #1a1206; box-shadow: 0 12px 36px rgba(240, 163, 94, 0.35); transition: transform 0.18s; }
  .vid-play:hover .play-ring { transform: scale(1.06); }
  .play-ring svg { width: 26px; height: 26px; fill: currentColor; display: block; }
  .spec { border-top: 1px solid #22262c; padding-top: 22px; display: flex; flex-direction: column; gap: 11px; }
  .spec h3 { font-size: 18px; letter-spacing: -0.02em; }
  .spec p { color: #a3a9b0; font-size: 14.5px; line-height: 1.6; }
  .card { background: #0e1013; border: 1px solid #1e2127; border-radius: 18px; padding: 28px; display: flex; flex-direction: column; gap: 12px; transition: border-color 0.2s; }
  .card:hover { border-color: #2e333b; }
  .card h3 { font-size: 19px; letter-spacing: -0.02em; }
  .card p { color: #a3a9b0; font-size: 15px; }
  .ic { width: 30px; height: 30px; fill: none; stroke: #f0a35e; stroke-width: 1.5; }

  .steps { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 28px; }
  .step { border-top: 1px solid #24282f; padding-top: 22px; display: flex; flex-direction: column; gap: 10px; }
  .step h3 { font-size: 19px; letter-spacing: -0.02em; }
  .step p { color: #a3a9b0; font-size: 15px; }
  .num { font-family: 'JetBrains Mono', monospace; font-size: 12px; color: #f0a35e; }
  .step.hot { border-top-color: rgba(240, 163, 94, 0.75); }

  .bench { display: flex; flex-wrap: wrap; gap: 48px; align-items: flex-end; }
  .bench-l { flex: 1 1 340px; display: flex; flex-direction: column; gap: 16px; }
  .big { font-family: 'Inter Tight', Inter, sans-serif; font-weight: 700; font-size: clamp(80px, 11vw, 150px); line-height: 0.9; letter-spacing: -0.05em; }
  .big span { color: #f0a35e; font-size: 0.42em; letter-spacing: -0.02em; }
  .tbl { flex: 1.6 1 520px; min-width: 0; }
  table { width: 100%; border-collapse: separate; border-spacing: 0; border: 1px solid #1e2127; border-radius: 18px; overflow: hidden; background: #0e1013; font-size: 15px; }
  th, td { padding: 18px 20px; text-align: left; border-bottom: 1px solid #1e2127; }
  thead th { font-size: 12px; font-weight: 500; color: #80868e; font-family: 'JetBrains Mono', monospace; }
  tbody th { font-weight: 500; color: #d5d8dc; }
  tbody tr:last-child th, tbody tr:last-child td { border-bottom: 0; }
  td { font-family: 'JetBrains Mono', monospace; color: #d5d8dc; }
  .r { text-align: right; }
  td.acc { color: #f0a35e; }
  .note { margin-top: 12px; font-size: 13px; color: #80868e; }
  .site .note a { color: #b4b9bf; text-decoration: underline; text-underline-offset: 3px; }
  .site .note a:hover { color: #f0a35e; }

  .dev { display: flex; flex-wrap: wrap; gap: 48px; align-items: flex-start; }
  .dev-l { flex: 1 1 380px; min-width: 0; display: flex; flex-direction: column; gap: 18px; }
  .tabs { display: flex; gap: 6px; background: #0e1013; border: 1px solid #1e2127; border-radius: 12px; padding: 5px; align-self: flex-start; }
  .tabs button { border: 0; cursor: pointer; border-radius: 8px; padding: 0 16px; min-height: 44px; font: 500 14px Inter, sans-serif; background: transparent; color: #b4b9bf; }
  .tabs button.on { background: #f0a35e; color: #1a1206; }
  .mode-text { color: #c5c9ce; font-size: 15px; padding: 16px 18px; background: #0e1013; border: 1px solid #1e2127; border-radius: 12px; min-height: 78px; box-sizing: border-box; }
  .install-wrap { display: flex; flex-direction: column; gap: 8px; align-self: flex-start; max-width: 100%; }
  .itabs { display: inline-flex; gap: 4px; align-self: flex-start; background: #0e1013; border: 1px solid #1e2127; border-radius: 9px; padding: 3px; }
  .itabs button { border: 0; cursor: pointer; border-radius: 6px; padding: 5px 11px; font: 500 12px Inter, sans-serif; background: transparent; color: #80868e; }
  .itabs button.on { background: #1a1d22; color: #ecedee; }
  .install { align-self: flex-start; display: inline-flex; align-items: center; gap: 12px; max-width: 100%; min-height: 48px; padding: 0 18px; background: #111317; color: #ecedee; border: 1px solid #2a2e35; border-radius: 10px; font: 13px 'JetBrains Mono', monospace; cursor: pointer; }
  .install code { font: inherit; overflow-x: auto; white-space: nowrap; }
  .install b { color: #f0a35e; font: 600 12px Inter, sans-serif; flex-shrink: 0; }
  .code { flex: 1.3 1 520px; min-width: 0; background: #0e1013; border: 1px solid #1e2127; border-radius: 18px; overflow: hidden; }
  .code-bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 13px 18px; border-bottom: 1px solid #1e2127; }
  .code-bar span { font: 12px 'JetBrains Mono', monospace; color: #d5d8dc; }
  .code-bar b { font: 500 11px 'JetBrains Mono', monospace; color: #80868e; text-transform: uppercase; letter-spacing: 0.08em; }
  pre { margin: 0; padding: 24px; min-height: 300px; box-sizing: border-box; font: 14px/1.75 'JetBrains Mono', monospace; color: #d5d8dc; overflow-x: auto; }
  .k { color: #f0a35e; } .s { color: #9fd4b5; } .t { color: #8fb8de; } .c { color: #6e747c; }
  .code-foot { display: flex; flex-wrap: wrap; gap: 18px; border-top: 1px solid #1e2127; padding: 14px 24px; font-size: 12px; color: #80868e; }
  .code-foot b { color: #7fd1a0; }

  .plans { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px; align-items: stretch; }
  .plan { position: relative; background: #0e1013; border: 1px solid #1e2127; border-radius: 20px; padding: 32px; display: flex; flex-direction: column; gap: 14px; }
  .plan.hot { border-color: rgba(240, 163, 94, 0.55); background: linear-gradient(#120f0c, #0e1013); }
  .plan h3 { font-size: 20px; }
  .price { font-family: 'Inter Tight', Inter, sans-serif; font-size: 40px; font-weight: 700; letter-spacing: -0.04em; }
  .price small { font-size: 16px; color: #a3a9b0; font-weight: 500; letter-spacing: 0; }
  .price span { font-size: 16px; color: #80868e; font-weight: 500; letter-spacing: 0; }
  .pdesc { color: #a3a9b0; font-size: 15px; }
  .plan ul { list-style: none; margin: 8px 0 12px; padding: 0; display: flex; flex-direction: column; gap: 10px; flex: 1; }
  .plan li { position: relative; padding-left: 26px; font-size: 15px; color: #d5d8dc; }
  .plan li::before { content: ''; position: absolute; left: 2px; top: 6px; width: 12px; height: 7px; border-left: 2px solid #f0a35e; border-bottom: 2px solid #f0a35e; transform: rotate(-45deg); }
  .plan .btn { justify-content: center; }
  .badge { position: absolute; top: 28px; right: 28px; font-size: 12px; font-weight: 600; color: #f0a35e; background: rgba(240, 163, 94, 0.12); padding: 4px 10px; border-radius: 999px; }

  .final { position: relative; overflow: hidden; border: 1px solid #1e2127; border-radius: 24px; background: radial-gradient(ellipse 70% 60% at 50% 100%, rgba(240, 163, 94, 0.08), transparent 72%), #0e1013; padding: clamp(48px, 8vw, 104px) 24px; text-align: center; display: flex; flex-direction: column; align-items: center; gap: 24px; }
  .final > :global(*) { position: relative; }
  .final .strata { position: absolute; }
  .final h2 { font-size: clamp(36px, 5vw, 64px); }
  .final .sub { max-width: 520px; }

  .foot { border-top: 1px solid #1a1d22; margin-top: 120px; padding: 40px 0; }
  .foot-in { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 20px; font-size: 14px; color: #80868e; }
  .brand.small span { font-size: 17px; }
  .brand small { margin-left: 6px; font-size: 14px; }
  .flinks { display: flex; flex-wrap: wrap; gap: 24px; }
  .flinks a { color: #a3a9b0; }

  .nav-r { display: flex; align-items: center; gap: 10px; }
  .burger { display: none; width: 44px; height: 44px; border-radius: 10px; border: 1px solid #2a2e35; background: #111317; cursor: pointer; align-items: center; justify-content: center; }
  .burger svg { width: 20px; height: 20px; fill: none; stroke: #ecedee; stroke-width: 1.8; stroke-linecap: round; }
  .mnav { display: flex; flex-direction: column; padding: 8px 24px 20px; border-top: 1px solid #1a1d22; }
  .site .mnav a { padding: 14px 0; border-bottom: 1px solid #1a1d22; color: #d5d8dc; font-size: 16px; }

  @media (max-width: 1100px) { .grid4 { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  @media (max-width: 960px) { .steps, .plans { grid-template-columns: 1fr; } .plans { max-width: 560px; margin: 0 auto; } }
  @media (max-width: 860px) { .links { display: none; } .burger { display: inline-flex; } }
  @media (min-width: 861px) { .mnav { display: none; } }
  @media (max-width: 600px) { .grid4 { grid-template-columns: 1fr; } }
  @media (max-width: 640px) {
    .hero { padding-top: 32px; }
    .demo { margin-top: 48px; }
    .sec { padding-top: 88px; }
    .card, .plan { padding: 24px; }
    th, td { padding: 14px 14px; font-size: 14px; }
    .install { font-size: 12px; }
    .pill .more { display: none; }
  }
</style>
