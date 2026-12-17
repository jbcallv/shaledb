<script lang="ts">
  import '../app.css';
  import { page } from '$app/stores';
  import { getGroupedNav, getAllDocs } from '$lib/docs';
  import { goto } from '$app/navigation';

  let { children } = $props();
  const nav = getGroupedNav();
  const all = getAllDocs();
  let menuOpen = $state(false);
  let query = $state('');
  let searchEl: HTMLInputElement | undefined = $state();

  const hrefFor = (slug: string) => (slug === 'introduction' ? '/' : `/docs/${slug}`);
  const isActive = (slug: string) => {
    const path = $page.url.pathname.replace(/\/$/, '') || '/';
    return path === `/docs/${slug}` || (path === '/' && slug === 'introduction');
  };

  // Filters the sidebar by page title, section or description (all from the markdown frontmatter)
  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return nav;
    return nav
      .map((g) => ({
        section: g.section,
        items: g.items.filter((d) =>
          `${d.title} ${d.section} ${d.description}`.toLowerCase().includes(q)
        )
      }))
      .filter((g) => g.items.length);
  });

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      const first = filtered[0]?.items[0];
      if (first) {
        goto(hrefFor(first.slug));
        query = '';
        menuOpen = false;
        searchEl?.blur();
      }
    } else if (e.key === 'Escape') {
      query = '';
      searchEl?.blur();
    }
  }

  function onWindowKey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      menuOpen = true;
      searchEl?.focus();
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="layout">
  <header class="header">
    <nav class="bar" aria-label="Docs header">
      <div class="left">
        <button class="menu-btn" onclick={() => (menuOpen = !menuOpen)} aria-label="Toggle docs menu" aria-expanded={menuOpen}>
          <svg viewBox="0 0 24 24" aria-hidden="true">{#if menuOpen}<path d="M6 6l12 12M18 6L6 18" />{:else}<path d="M4 7h16M4 12h16M4 17h16" />{/if}</svg>
        </button>
        <a href="https://shaledb.com" class="brand" aria-label="ShaleDB home">
          <svg width="26" height="26" viewBox="0 0 32 32" aria-hidden="true"><path d="M7 6h21l-3.5 5.5H3.5z" fill="#F0A35E" /><path d="M10 13.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62" /><path d="M7 20.5h21L24.5 26H3.5z" fill="#F0A35E" opacity=".34" /></svg>
          <span class="word">shale<em>db</em></span>
        </a>
        <a href="/" class="badge">docs</a>
      </div>
      <label class="search">
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-3.5-3.5" /></svg>
        <span class="sr">Search docs</span>
        <input bind:this={searchEl} bind:value={query} onkeydown={onSearchKey} onfocus={() => (menuOpen = true)} type="search" placeholder="Search docs" />
        <kbd>⌘K</kbd>
      </label>
      <div class="right">
        <a href="https://shaledb.com" class="ext">shaledb.com</a>
        <a href="https://dashboard.shaledb.com" class="ext">Cloud</a>
        <a href="https://github.com/jbcallv/shaledb" class="ext">GitHub ↗</a>
      </div>
    </nav>
  </header>

  <div class="body-wrap">
    <aside class="sidebar" class:open={menuOpen}>
      <nav aria-label="Docs sections">
        {#each filtered as group}
          <div class="group">
            <p class="group-title">{group.section}</p>
            {#each group.items as item}
              <a href={hrefFor(item.slug)} class="side-link" class:active={isActive(item.slug)} aria-current={isActive(item.slug) ? 'page' : undefined} onclick={() => { menuOpen = false; query = ''; }}>
                {item.title}
              </a>
            {/each}
          </div>
        {:else}
          <p class="empty">No pages match “{query}”.</p>
        {/each}
      </nav>
    </aside>

    <main class="content">
      {@render children()}
      <footer class="doc-foot">
        <span>{all.length} guides · Built by EximoTech · Apache 2.0</span>
        <a href="https://github.com/jbcallv/shaledb/tree/main/docs-site/src/content">Edit on GitHub ↗</a>
      </footer>
    </main>
  </div>
</div>

<style>
  .layout { min-height: 100vh; display: flex; flex-direction: column; }
  .header { position: sticky; top: 0; z-index: 30; border-bottom: 1px solid #1a1d22; background: rgba(10, 11, 13, 0.85); backdrop-filter: blur(12px); }
  .bar { max-width: 1280px; margin: 0 auto; padding: 14px 24px; display: flex; align-items: center; justify-content: space-between; gap: 16px; }
  .left, .right { display: flex; align-items: center; gap: 12px; }
  .brand { display: flex; align-items: center; gap: 10px; color: var(--text); }
  .brand:hover { color: var(--text); }
  .word { font-family: var(--display); font-weight: 700; font-size: 20px; letter-spacing: -0.03em; }
  .word em { font-style: normal; color: var(--dim); font-weight: 600; }
  .badge { font-family: var(--mono); font-size: 12px; color: var(--dim); border: 1px solid var(--border-strong); border-radius: 6px; padding: 2px 8px; }
  .badge:hover { color: var(--accent); }

  .search { display: flex; align-items: center; gap: 10px; border: 1px solid #22262c; background: var(--raised); border-radius: 10px; padding: 0 14px; min-height: 44px; width: 340px; max-width: 100%; }
  .search:focus-within { border-color: rgba(240, 163, 94, 0.5); }
  .search svg { width: 16px; height: 16px; fill: none; stroke: var(--dim); stroke-width: 2; flex-shrink: 0; }
  .search input { flex: 1; min-width: 0; background: transparent; border: 0; color: var(--text); font: 14px var(--sans); outline: none; }
  .search input::placeholder { color: var(--dim); }
  kbd { font-family: var(--mono); font-size: 11px; color: var(--dim); border: 1px solid var(--border-strong); border-radius: 4px; padding: 1px 6px; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  .ext { font-size: 14px; color: #b4b9bf; }
  .ext:hover { color: var(--accent); }

  .menu-btn { display: none; width: 44px; height: 44px; border-radius: 10px; border: 1px solid var(--border-strong); background: var(--raised); cursor: pointer; align-items: center; justify-content: center; }
  .menu-btn svg { width: 20px; height: 20px; fill: none; stroke: var(--text); stroke-width: 1.8; stroke-linecap: round; }

  .body-wrap { flex: 1; width: 100%; max-width: 1280px; margin: 0 auto; padding: 40px 24px 96px; display: flex; gap: 56px; }
  .sidebar { flex: 0 0 230px; font-size: 14px; }
  .sidebar nav { position: sticky; top: 104px; display: flex; flex-direction: column; gap: 20px; max-height: calc(100vh - 128px); overflow-y: auto; }
  .group { display: flex; flex-direction: column; gap: 2px; }
  .group-title { margin: 0 0 8px; padding-left: 12px; font-family: var(--mono); font-size: 11px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--dim); }
  .side-link { display: block; padding: 8px 12px; border-radius: 8px; color: #b4b9bf; }
  .side-link:hover { color: var(--text); background: var(--raised); }
  .side-link.active { color: var(--accent); background: var(--accent-soft); }
  .empty { color: var(--dim); padding-left: 12px; margin: 0; }

  .content { flex: 1 1 560px; min-width: 0; max-width: 820px; }
  .doc-foot { margin-top: 64px; padding-top: 24px; border-top: 1px solid #1a1d22; display: flex; flex-wrap: wrap; justify-content: space-between; gap: 12px; font-size: 14px; color: var(--dim); }

  @media (max-width: 960px) { .ext:first-child { display: none; } }
  @media (max-width: 860px) {
    .menu-btn { display: inline-flex; }
    .bar { flex-wrap: wrap; }
    .search { order: 3; width: 100%; }
    .right { display: none; }
    .body-wrap { padding: 24px 20px 64px; display: block; }
    .sidebar { display: none; margin-bottom: 24px; padding-bottom: 20px; border-bottom: 1px solid #1a1d22; }
    .sidebar.open { display: block; }
    .sidebar nav { position: static; max-height: none; }
  }
</style>
