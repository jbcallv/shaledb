<script lang="ts">
  import '../app.css';
  import { page } from '$app/stores';
  import { getGroupedNav, getAllDocs } from '$lib/docs';
  import Search from '$lib/components/Search.svelte';

  let { children } = $props();
  const nav = getGroupedNav();
  const all = getAllDocs();
  let menuOpen = $state(false);

  const hrefFor = (slug: string) => (slug === 'introduction' ? '/' : `/docs/${slug}`);
  const isActive = (slug: string) => {
    const path = $page.url.pathname.replace(/\/$/, '') || '/';
    return path === `/docs/${slug}` || (path === '/' && slug === 'introduction');
  };
</script>

<div class="layout">
  <header class="header">
    <nav class="bar" aria-label="Docs header">
      <button class="menu-btn" onclick={() => (menuOpen = !menuOpen)} aria-label="Toggle docs menu" aria-expanded={menuOpen}>
        <svg viewBox="0 0 24 24" aria-hidden="true">{#if menuOpen}<path d="M6 6l12 12M18 6L6 18" />{:else}<path d="M4 7h16M4 12h16M4 17h16" />{/if}</svg>
      </button>
      <a href="/" class="brand" aria-label="ShaleDB docs home">
        <svg width="27" height="20" viewBox="3.5 4 27.5 20" aria-hidden="true"><path d="M7 4h21l-3.5 5.5H3.5z" fill="#F0A35E" /><path d="M10 11.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62" /><path d="M7 18.5h21L24.5 24H3.5z" fill="#F0A35E" opacity=".34" /></svg>
        <span class="word">shale<span>db</span></span>
        <span class="label">Docs</span>
      </a>
      <Search onnavigate={() => (menuOpen = false)} />
      <div class="right">
        <a href="https://shaledb.com">shaledb.com</a>
        <a href="https://dashboard.shaledb.com">Cloud</a>
        <a href="https://github.com/jbcallv/shaledb">GitHub</a>
      </div>
    </nav>
  </header>

  <div class="body-wrap">
    <aside class="sidebar" class:open={menuOpen}>
      <nav aria-label="Docs sections">
        {#each nav as group}
          <div class="group">
            <p class="group-title">{group.section}</p>
            {#each group.items as item}
              <a href={hrefFor(item.slug)} class="side-link" class:active={isActive(item.slug)} aria-current={isActive(item.slug) ? 'page' : undefined} onclick={() => (menuOpen = false)}>
                {item.title}
              </a>
            {/each}
          </div>
        {/each}
      </nav>
    </aside>

    <main class="content">
      {@render children()}
      <footer class="doc-foot">
        <span>{all.length} guides</span>
        <a href="https://github.com/jbcallv/shaledb/tree/main/docs-site/src/content">Edit this page on GitHub</a>
      </footer>
    </main>
  </div>
</div>

<style>
  .layout { min-height: 100vh; display: flex; flex-direction: column; }
  .header { position: sticky; top: 0; z-index: 30; border-bottom: 1px solid var(--border); background: rgba(10, 11, 13, 0.88); backdrop-filter: blur(12px); }
  .bar { max-width: 1360px; margin: 0 auto; padding: 12px 32px; min-height: 64px; display: flex; align-items: center; gap: 12px 24px; flex-wrap: wrap; }
  .brand { display: flex; align-items: center; gap: 9px; color: var(--text); text-decoration: none; }
  .brand:hover { color: var(--text); }
  .word { font-size: 19px; font-weight: 600; letter-spacing: -0.01em; }
  .word span { color: var(--dim); }
  .label { margin-left: 4px; font-size: 15px; color: var(--dim); }
  .right { display: flex; gap: 22px; font-size: 15px; }
  .right a { color: var(--muted); }
  .right a:hover { color: var(--text); }

  .menu-btn { display: none; width: 40px; height: 40px; border-radius: 8px; border: 1px solid var(--border-strong); background: var(--surface); cursor: pointer; align-items: center; justify-content: center; }
  .menu-btn svg { width: 20px; height: 20px; fill: none; stroke: var(--text); stroke-width: 1.8; stroke-linecap: round; }

  .body-wrap { flex: 1; width: 100%; max-width: 1360px; margin: 0 auto; padding: 0 32px; display: flex; gap: 64px; }
  .sidebar { flex: 0 0 236px; padding: 40px 0; font-size: 15px; }
  .sidebar nav { position: sticky; top: 104px; display: flex; flex-direction: column; gap: 26px; max-height: calc(100vh - 128px); overflow-y: auto; }
  .group { display: flex; flex-direction: column; gap: 2px; }
  .group-title { margin: 0 0 8px 12px; font: 500 11px var(--mono); letter-spacing: .14em; text-transform: uppercase; color: var(--dim); }
  .side-link { display: block; padding: 7px 12px; border-radius: 8px; color: var(--muted); text-decoration: none; }
  .side-link:hover { color: var(--text); background: #111317; }
  .side-link.active { color: var(--text); background: #14171B; box-shadow: inset 2px 0 0 var(--accent); font-weight: 500; }

  .content { flex: 1 1 560px; min-width: 0; max-width: 760px; padding: 48px 0 72px; }
  .doc-foot { margin-top: 64px; padding-top: 24px; border-top: 1px solid var(--border); display: flex; flex-wrap: wrap; justify-content: space-between; gap: 12px; font-size: 14px; color: var(--dim); }

  @media (max-width: 1080px) { .right a:first-child { display: none; } }
  @media (max-width: 860px) {
    .bar { padding: 12px 16px; }
    .menu-btn { display: inline-flex; }
    .right { display: none; }
    .body-wrap { padding: 0 16px; display: block; }
    .sidebar { display: none; padding: 20px 0; border-bottom: 1px solid var(--border); }
    .sidebar.open { display: block; }
    .sidebar nav { position: static; max-height: none; }
    .content { padding-top: 32px; }
  }
</style>
