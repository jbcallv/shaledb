<script lang="ts">
  import type { Snippet } from 'svelte';
  import Logo from './Logo.svelte';

  let {
    title,
    description,
    eyebrow,
    path,
    schemas = [],
    children
  }: {
    title: string;
    description: string;
    eyebrow: string;
    path: string;
    schemas?: Record<string, unknown>[];
    children: Snippet;
  } = $props();

  const canonical = $derived(`https://shaledb.com${path}`);
  const breadcrumb = $derived({
    '@context': 'https://schema.org',
    '@type': 'BreadcrumbList',
    itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'ShaleDB', item: 'https://shaledb.com/' },
      { '@type': 'ListItem', position: 2, name: title, item: canonical }
    ]
  });
  const webPage = $derived({
    '@context': 'https://schema.org',
    '@type': 'WebPage',
    name: `${title} · ShaleDB`,
    description,
    url: canonical,
    isPartOf: { '@type': 'WebSite', name: 'ShaleDB', url: 'https://shaledb.com/' }
  });
  const jsonLdTag = $derived(
    `<script type="application/ld+json">${JSON.stringify([webPage, breadcrumb, ...schemas]).replace(/</g, '\\u003c')}<` +
      '/script>'
  );
</script>

<svelte:head>
  <title>{title} · ShaleDB</title>
  <meta name="description" content={description} />
  <meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1" />
  <meta name="theme-color" content="#08090B" />
  <link rel="canonical" href={canonical} />
  <meta property="og:title" content={`${title} · ShaleDB`} />
  <meta property="og:description" content={description} />
  <meta property="og:url" content={canonical} />
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content="ShaleDB" />
  <meta property="og:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content={`${title} · ShaleDB`} />
  <meta name="twitter:description" content={description} />
  <meta name="twitter:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <link rel="alternate" type="text/plain" title="LLMs Index" href="https://shaledb.com/llms.txt" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous" />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@300;400;500;600&display=swap" rel="stylesheet" />
  {@html jsonLdTag}
</svelte:head>

<div class="site">
  <header class="top">
    <nav class="wrap nav" aria-label="Main">
      <a href="/" class="brand" aria-label="ShaleDB home"><Logo /> <span>shale<em>db</em></span></a>
      <div class="links">
        <a href="/use-cases" class:active={path === '/use-cases'}>Use cases</a>
        <a href="/compare" class:active={path === '/compare'}>Compare</a>
        <a href="/security" class:active={path === '/security'}>Security</a>
        <a href="/faq" class:active={path === '/faq'}>FAQ</a>
        <a href="https://docs.shaledb.com">Docs</a>
        <a href="https://dashboard.shaledb.com" class="cta">Launch Cloud</a>
      </div>
    </nav>
  </header>

  <main class="wrap doc">
    <p class="eyebrow">{eyebrow}</p>
    <h1>{title}</h1>
    <p class="lead">{description}</p>
    <div class="prose">{@render children()}</div>
  </main>

  <footer class="foot">
    <div class="wrap foot-in">
      <div class="brand small"><Logo size={22} /> <span>shale<em>db</em></span> <small>© 2026</small></div>
      <nav class="flinks" aria-label="Footer">
        <a href="/">Home</a>
        <a href="/use-cases">Use cases</a>
        <a href="/compare">Compare</a>
        <a href="/security">Security</a>
        <a href="/faq">FAQ</a>
        <a href="https://docs.shaledb.com">Docs</a>
        <a href="https://dashboard.shaledb.com">Dashboard</a>
        <a href="/privacy">Privacy</a>
        <a href="/terms">Terms</a>
        <a href="mailto:sales@eximotech.com">sales@eximotech.com</a>
      </nav>
    </div>
  </footer>
</div>

<style>
  .site { min-height: 100vh; display: flex; flex-direction: column; background: #08090b; color: #ecedee; font-family: 'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif; font-size: 16px; line-height: 1.65; -webkit-font-smoothing: antialiased; }
  .site a { color: inherit; text-decoration: none; }
  .wrap { width: 100%; max-width: 1200px; margin: 0 auto; padding: 0 24px; }
  .top { position: sticky; top: 0; z-index: 10; border-bottom: 1px solid #1a1d22; background: rgba(10, 11, 13, 0.9); backdrop-filter: blur(10px); }
  .nav { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding-top: 14px; padding-bottom: 14px; flex-wrap: wrap; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .brand span { font-weight: 700; font-size: 20px; letter-spacing: -0.02em; }
  .brand em { font-style: normal; color: #80868e; font-weight: 600; }
  .links { display: flex; align-items: center; gap: 22px; font-size: 14.5px; color: #a3a9b0; flex-wrap: wrap; }
  .links a:hover, .links a.active, .flinks a:hover { color: #fff; }
  .links a.cta { background: #f0a35e; color: #1a1206; padding: 7px 14px; border-radius: 8px; font-weight: 500; }
  .links a.cta:hover { background: #f6b97f; color: #1a1206; }
  .doc { flex: 1; max-width: 860px; padding-top: 60px; padding-bottom: 88px; }
  .eyebrow { margin: 0 0 10px; font: 500 12px 'IBM Plex Mono', monospace; letter-spacing: 0.14em; text-transform: uppercase; color: #f0a35e; }
  h1 { margin: 0 0 16px; font-size: clamp(2.1rem, 4.2vw, 3rem); font-weight: 500; letter-spacing: -0.035em; line-height: 1.08; }
  .lead { margin: 0 0 40px; font-size: 19px; line-height: 1.5; color: #a3a9b0; font-weight: 300; }
  .prose :global(h2) { margin: 40px 0 12px; font-size: 1.35rem; font-weight: 500; letter-spacing: -0.02em; color: #fff; }
  .prose :global(h3) { margin: 24px 0 8px; font-size: 1.08rem; font-weight: 500; color: #ecedee; }
  .prose :global(p) { margin: 0 0 14px; color: #b4b9bf; }
  .prose :global(ul) { margin: 0 0 18px; padding-left: 20px; color: #b4b9bf; }
  .prose :global(li) { margin-bottom: 8px; }
  .prose :global(a) { color: #f0a35e; text-decoration: underline; text-underline-offset: 3px; }
  .prose :global(code) { font-family: 'IBM Plex Mono', monospace; font-size: 13.5px; color: #ecedee; background: #14171c; padding: 2px 6px; border-radius: 5px; }
  .prose :global(pre) { margin: 16px 0 24px; padding: 18px 20px; border-radius: 12px; border: 1px solid #1e2127; background: #0e1013; overflow-x: auto; font: 400 13.5px/1.65 'IBM Plex Mono', monospace; color: #ecedee; }
  .prose :global(pre code) { background: none; padding: 0; font-size: inherit; }
  .prose :global(table) { width: 100%; border-collapse: collapse; margin: 20px 0 28px; border: 1px solid #1e2127; border-radius: 12px; overflow: hidden; font-size: 14.5px; }
  .prose :global(th), .prose :global(td) { padding: 12px 14px; border-bottom: 1px solid #1e2127; text-align: left; vertical-align: top; }
  .prose :global(th) { background: #0e1013; color: #ecedee; font-weight: 500; }
  .prose :global(td) { color: #b4b9bf; }
  .prose :global(.card-grid) { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 16px; margin: 20px 0 32px; }
  .prose :global(.card) { border: 1px solid #1e2127; background: #0e1013; border-radius: 12px; padding: 20px; }
  .prose :global(.card h3) { margin-top: 0; }
  .prose :global(.cta-row) { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 32px; }
  .prose :global(.btn) { display: inline-flex; align-items: center; gap: 8px; padding: 11px 18px; border-radius: 9px; font-weight: 500; text-decoration: none; font-size: 15px; }
  .prose :global(.btn-p) { background: #f0a35e; color: #1a1206; }
  .prose :global(.btn-s) { border: 1px solid #2a2e35; background: #0e1013; color: #ecedee; }
  .foot { border-top: 1px solid #1a1d22; padding: 28px 0; }
  .foot-in { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px; }
  .brand.small span { font-size: 17px; }
  .brand small { color: #80868e; font-size: 13px; margin-left: 6px; }
  .flinks { display: flex; flex-wrap: wrap; gap: 14px 20px; font-size: 14px; color: #80868e; }
</style>
