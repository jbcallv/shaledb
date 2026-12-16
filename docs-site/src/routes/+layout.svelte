<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import { page } from '$app/stores';
  import { getGroupedNav } from '$lib/docs';

  let { children } = $props();
  const nav = getGroupedNav();
  let theme = $state<'light' | 'dark'>('dark');
  let menuOpen = $state(false);

  onMount(() => {
    const cur = document.documentElement.dataset.theme;
    theme = cur === 'light' ? 'light' : 'dark';
  });

  function toggleTheme() {
    theme = theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = theme;
    localStorage.setItem('shale-theme', theme);
  }

  function isActive(slug: string): boolean {
    const path = $page.url.pathname;
    return path === `/docs/${slug}` || (path === '/' && slug === 'introduction');
  }
</script>

<div class="layout">
  <header class="header">
    <div class="header-left">
      <button class="menu-btn" onclick={() => (menuOpen = !menuOpen)} aria-label="Toggle menu">☰</button>
      <a href="/" class="brand">
        <span class="dot"></span>
        <strong>ShaleDB</strong>
        <span class="badge">Docs</span>
      </a>
    </div>
    <div class="header-right">
      <a class="nav-link" href="https://github.com/jbcallv/shaledb" target="_blank" rel="noreferrer">GitHub</a>
      <button class="theme-btn" onclick={toggleTheme}>
        {theme === 'dark' ? '☀ Light' : '☾ Dark'}
      </button>
    </div>
  </header>

  <div class="body-wrap">
    <aside class="sidebar" class:open={menuOpen}>
      {#each nav as group}
        <div class="nav-group">
          <div class="group-title">{group.section}</div>
          {#each group.items as item}
            <a
              href={item.slug === 'introduction' ? '/' : `/docs/${item.slug}`}
              class="side-link"
              class:active={isActive(item.slug)}
              onclick={() => (menuOpen = false)}
            >
              {item.title}
            </a>
          {/each}
        </div>
      {/each}
    </aside>

    <main class="content">
      {@render children()}
    </main>
  </div>
</div>

<style>
  .layout { min-height: 100vh; display: flex; flex-direction: column; }
  .header {
    position: sticky; top: 0; z-index: 20;
    display: flex; justify-content: space-between; align-items: center;
    padding: 12px 20px; border-bottom: 1px solid var(--border); background: var(--bg);
  }
  .header-left, .header-right { display: flex; align-items: center; gap: 14px; }
  .brand { display: flex; align-items: center; gap: 8px; color: var(--text); font-size: 15px; text-decoration: none; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--accent); }
  .badge { font-size: 11px; padding: 1px 6px; border-radius: 4px; background: var(--accent-soft); color: var(--accent); font-weight: 600; }
  .nav-link { font-size: 13px; color: var(--muted); }
  .theme-btn, .menu-btn {
    background: var(--surface); border: 1px solid var(--border); color: var(--text);
    border-radius: 6px; padding: 5px 10px; font-size: 12px; cursor: pointer; font-weight: 500;
  }
  .menu-btn { display: none; }
  .body-wrap { display: flex; flex: 1; max-width: 1200px; width: 100%; margin: 0 auto; }
  .sidebar {
    width: 240px; flex-shrink: 0; padding: 24px 16px;
    border-right: 1px solid var(--border);
  }
  .nav-group { margin-bottom: 20px; }
  .group-title { font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); font-weight: 600; margin-bottom: 8px; padding-left: 8px; }
  .side-link {
    display: block; padding: 6px 8px; border-radius: 6px; font-size: 13.5px;
    color: var(--muted); margin-bottom: 2px; text-decoration: none;
  }
  .side-link:hover { color: var(--text); background: var(--surface); text-decoration: none; }
  .side-link.active { color: var(--accent); background: var(--accent-soft); font-weight: 600; }
  .content { flex: 1; min-width: 0; padding: 32px 40px 64px; max-width: 840px; }

  @media (max-width: 768px) {
    .menu-btn { display: inline-block; }
    .sidebar {
      display: none; position: fixed; top: 53px; left: 0; bottom: 0; z-index: 19;
      background: var(--bg); width: 240px; overflow-y: auto;
    }
    .sidebar.open { display: block; }
    .content { padding: 24px 18px 48px; }
  }
</style>
