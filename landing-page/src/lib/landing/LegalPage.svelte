<script lang="ts">
  import type { Snippet } from 'svelte';
  import Logo from './Logo.svelte';

  let { title, description, updated, path = '', children }: { title: string; description: string; updated: string; path?: string; children: Snippet } = $props();
</script>

<svelte:head>
  <title>{title} · ShaleDB</title>
  <meta name="description" content={description} />
  {#if path}
    <link rel="canonical" href={`https://shaledb.com${path}`} />
  {/if}
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous" />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@400;500;600&display=swap" rel="stylesheet" />
</svelte:head>

<div class="site">
  <header class="top">
    <nav class="wrap nav" aria-label="Main">
      <a href="/" class="brand" aria-label="ShaleDB home"><Logo /> <span>shale<em>db</em></span></a>
      <div class="links">
        <a href="https://docs.shaledb.com">Docs</a>
        <a href="https://dashboard.shaledb.com">Dashboard</a>
        <a href="https://github.com/jbcallv/shaledb">GitHub</a>
      </div>
    </nav>
  </header>

  <main class="wrap doc">
    <p class="eyebrow">Legal · Updated {updated}</p>
    <h1>{title}</h1>
    <div class="prose">{@render children()}</div>
  </main>

  <footer class="foot">
    <div class="wrap foot-in">
      <div class="brand small"><Logo size={22} /> <span>shale<em>db</em></span> <small>© 2026</small></div>
      <div class="flinks">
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
      </div>
    </div>
  </footer>
</div>

<style>
  .site { min-height: 100vh; display: flex; flex-direction: column; background: #08090b; color: #ecedee; font-family: 'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif; font-size: 16px; line-height: 1.65; -webkit-font-smoothing: antialiased; }
  .site a { color: inherit; text-decoration: none; }
  .wrap { width: 100%; max-width: 1200px; margin: 0 auto; padding: 0 24px; }
  .top { border-bottom: 1px solid #1a1d22; background: rgba(10, 11, 13, 0.9); }
  .nav { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding-top: 14px; padding-bottom: 14px; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .brand span { font-family: 'IBM Plex Sans', sans-serif; font-weight: 700; font-size: 21px; letter-spacing: -0.03em; }
  .brand em { font-style: normal; color: #80868e; font-weight: 600; }
  .links { display: flex; gap: 24px; font-size: 14px; color: #b4b9bf; }
  .links a:hover, .flinks a:hover { color: #fff; }
  .doc { flex: 1; max-width: 780px; padding-top: 56px; padding-bottom: 84px; }
  .eyebrow { margin: 0 0 10px; font-size: 12px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: #f0a35e; }
  h1 { margin: 0 0 28px; font-family: 'IBM Plex Sans', sans-serif; font-size: clamp(2rem, 4vw, 2.75rem); letter-spacing: -0.03em; line-height: 1.1; }
  .prose :global(h2) { margin: 32px 0 10px; font-family: 'IBM Plex Sans', sans-serif; font-size: 1.25rem; color: #fff; }
  .prose :global(p) { margin: 0 0 14px; color: #b4b9bf; }
  .prose :global(ul) { margin: 0 0 16px; padding-left: 20px; color: #b4b9bf; }
  .prose :global(li) { margin-bottom: 8px; }
  .prose :global(a) { color: #f0a35e; text-decoration: underline; text-underline-offset: 3px; }
  .prose :global(code) { font-size: 14px; color: #ecedee; background: #14171c; padding: 2px 6px; border-radius: 5px; }
  .foot { border-top: 1px solid #1a1d22; padding: 26px 0; }
  .foot-in { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px; }
  .brand.small span { font-size: 17px; }
  .brand small { color: #80868e; font-size: 13px; margin-left: 6px; }
  .flinks { display: flex; flex-wrap: wrap; gap: 20px; font-size: 14px; color: #80868e; }
</style>
