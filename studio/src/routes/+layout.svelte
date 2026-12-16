<script lang="ts">
  import '../app.css';
  import { page } from '$app/stores';
  let { children } = $props();
</script>

<div class="app-frame">
  <nav class="main-nav">
    <div class="nav-brand">
      <span class="logo-dot"></span>
      <strong>ShaleDB</strong>
      <span class="version">v0.4</span>
    </div>
    <div class="nav-links">
      <a href="/" class:active={$page.url.pathname === '/'}>Financial Dashboard</a>
      <a href="/studio" class:active={$page.url.pathname === '/studio'}>SQL Studio</a>
    </div>
  </nav>
  <div class="nav-body">
    {@render children()}
  </div>
</div>

<style>
  .app-frame { display: flex; flex-direction: column; height: 100vh; }
  .main-nav {
    display: flex; align-items: center; gap: 24px; padding: 8px 18px;
    background: #090c10; border-bottom: 1px solid var(--border);
  }
  .nav-brand { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .logo-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 8px var(--accent); }
  .version { font-size: 10px; color: var(--accent); background: var(--accent-dim); padding: 1px 6px; border-radius: 4px; }
  .nav-links { display: flex; gap: 6px; }
  .nav-links a {
    text-decoration: none; color: var(--muted); padding: 5px 12px; border-radius: 6px; font-size: 12px; font-weight: 500;
  }
  .nav-links a:hover { color: var(--text); background: var(--panel); }
  .nav-links a.active { color: var(--accent); background: var(--accent-dim); }
  .nav-body { flex: 1; min-height: 0; overflow: auto; }
</style>
