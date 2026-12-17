<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/stores';
  import { goto } from '$app/navigation';
  import Logo from '$lib/components/Logo.svelte';
  import { api, MOCK } from '$lib/api';
  import { session } from '$lib/session.svelte';

  let { children } = $props();
  let ready = $state(false);
  let menuOpen = $state(false);
  let starting = $state(false);

  onMount(async () => {
    try {
      session.me = await api.me();
      ready = true;
      api.syncSummary().then((s) => (session.quarantined = s.quarantined)).catch(() => {});
    } catch {
      goto('/login');
    }
  });

  const nav = [
    { href: '/', label: 'Query', icon: 'M4 17l6-5-6-5M12 19h8' },
    { href: '/connections', label: 'Connections', icon: 'M9 7V3M15 7V3M6 7h12v4a6 6 0 0 1-12 0zM12 17v4' },
    { href: '/syncs', label: 'Syncs', icon: 'M20 11a8 8 0 0 0-14.5-4.5L4 8M4 13a8 8 0 0 0 14.5 4.5L20 16M4 4v4h4M20 20v-4h-4' },
    { href: '/billing', label: 'Billing', icon: 'M3 5h18v14H3zM3 10h18' }
  ];
  const active = (href: string) => (href === '/' ? $page.url.pathname === '/' : $page.url.pathname.startsWith(href));
  // Hosted features need a paid workspace; Billing stays reachable so they can subscribe.
  const paywalled = $derived(ready && session.me?.workspace.plan === 'none' && !$page.url.pathname.startsWith('/billing'));

  async function startCloud() {
    starting = true;
    try {
      const { url } = await api.checkout();
      location.href = url;
    } finally {
      starting = false;
    }
  }
  async function signOut() {
    await api.logout().catch(() => {});
    goto('/login');
  }
</script>

{#if !ready}
  <div class="loading" aria-live="polite"><Logo size={28} wordmark={false} /><span>Loading workspace…</span></div>
{:else}
  <div class="app">
    <aside class="side" class:open={menuOpen}>
      <div class="side-top">
        <a href="/" aria-label="ShaleDB Cloud home"><Logo size={24} /></a>
        <button class="menu" aria-label="Menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
          <svg viewBox="0 0 24 24" aria-hidden="true">{#if menuOpen}<path d="M6 6l12 12M18 6L6 18" />{:else}<path d="M4 7h16M4 12h16M4 17h16" />{/if}</svg>
        </button>
      </div>
      <div class="side-body">
        <div class="ws">
          <span>{session.me?.workspace.name}</span>
          <span class="plan">{session.me?.workspace.plan === 'none' ? 'Free' : session.me?.workspace.plan === 'enterprise' ? 'Enterprise' : 'Cloud'}</span>
        </div>
        <nav aria-label="Main">
          {#each nav as n}
            <a href={n.href} class="nav" class:on={active(n.href)} aria-current={active(n.href) ? 'page' : undefined} onclick={() => (menuOpen = false)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d={n.icon} /></svg>
              <span class="grow">{n.label}</span>
              {#if n.href === '/syncs' && session.quarantined > 0}<span class="count" aria-label="{session.quarantined} quarantined">{session.quarantined}</span>{/if}
            </a>
          {/each}
        </nav>
        <div class="side-foot">
          <a href="https://docs.shaledb.com" class="nav" target="_blank" rel="noopener noreferrer"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3h7l5 5v13H7zM14 3v5h5M10 13h6M10 17h4" /></svg><span class="grow">Docs</span><svg class="ext" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 16L16 8M10 8h6v6" /></svg></a>
          <div class="user">
            <span class="avatar" aria-hidden="true"><span></span></span>
            <span class="email">{session.me?.user.email}</span>
            <button class="out" onclick={signOut} aria-label="Sign out" title="Sign out"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10" /></svg></button>
          </div>
          {#if MOCK}<p class="mock">Mock data · set PUBLIC_MOCK=0 to use the API</p>{/if}
        </div>
      </div>
    </aside>

    <main class="main">
      {#if paywalled}
        <div class="gate">
          <div class="card gate-card">
            <Logo size={36} wordmark={false} />
            <h1>Start Shale Cloud</h1>
            <p>Connect Drive, Dropbox, S3 and GCS, run checked queries in the browser, and sync clean data into Postgres on a schedule.</p>
            <p class="price"><strong>$99</strong> / month · cancel anytime</p>
            <button class="btn btn-lg" onclick={startCloud} disabled={starting}>{starting ? 'Opening checkout…' : 'Start Shale Cloud'}</button>
            <a href="https://docs.shaledb.com/docs/installation" class="dim small">Or run the open-source engine locally for free</a>
          </div>
        </div>
      {:else}
        {#key $page.url.pathname}<div class="page-in">{@render children()}</div>{/key}
      {/if}
    </main>
  </div>
{/if}

<style>
  .loading { min-height: 100vh; display: flex; align-items: center; justify-content: center; gap: 12px; color: var(--dim); font-size: 14px; }
  .app { min-height: 100vh; display: flex; }
  .side { flex: 0 0 240px; border-right: 1px solid var(--line); background: var(--side); padding: 18px 14px; display: flex; flex-direction: column; gap: 18px; position: sticky; top: 0; height: 100vh; }
  .side-top { display: flex; align-items: center; justify-content: space-between; padding: 0 6px; }
  .side-body { flex: 1; display: flex; flex-direction: column; gap: 18px; min-height: 0; }
  .menu { display: none; width: 44px; height: 44px; border-radius: 10px; border: 1px solid var(--border-strong); background: var(--raised); cursor: pointer; align-items: center; justify-content: center; }
  .menu svg, .nav svg, .out svg { width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  .menu svg { stroke: var(--text); width: 20px; height: 20px; }
  .ws { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 48px; padding: 0 12px; border-radius: 10px; border: 1px solid var(--border); background: var(--surface); font-size: 14px; font-weight: 500; }
  .plan { font-size: 11px; font-weight: 600; color: var(--accent); background: var(--warn-soft); border-radius: 999px; padding: 2px 8px; }
  nav { display: flex; flex-direction: column; gap: 2px; }
  .nav { display: flex; align-items: center; gap: 10px; padding: 0 12px; min-height: 40px; border-radius: 8px; color: var(--muted); font-size: 15px; transition: background-color 0.15s ease, color 0.15s ease, box-shadow 0.15s ease; }
  .nav:hover { background: var(--raised); color: var(--text); }
  .nav.on { background: #14171b; color: var(--text); font-weight: 500; box-shadow: inset 2px 0 0 var(--accent); }
  .nav.on svg { color: var(--accent); }
  .grow { flex: 1; }
  .count { min-width: 20px; text-align: center; font: 500 12px var(--mono); color: #f87171; background: rgba(248, 113, 113, 0.14); border-radius: 10px; padding: 1px 6px; }
  .side-foot { margin-top: auto; display: flex; flex-direction: column; gap: 2px; }
  .user { display: flex; align-items: center; gap: 10px; padding: 10px 4px 0 12px; border-top: 1px solid var(--line); margin-top: 8px; }
  .avatar { width: 30px; height: 30px; flex-shrink: 0; border-radius: 50%; background: radial-gradient(circle at 50% 50%, rgba(240, 163, 94, 0.18), #14171b 70%); border: 1px solid #2a2e35; display: inline-flex; align-items: center; justify-content: center; }
  .avatar span { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 8px rgba(240, 163, 94, 0.6); }
  .nav .ext { width: 14px; height: 14px; color: var(--dim); }
  .page-in { display: flex; flex-direction: column; flex: 1; animation: rise 0.3s ease-out both; }
  .email { flex: 1; min-width: 0; font-size: 13px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .out { width: 36px; height: 36px; border-radius: 8px; border: 0; background: transparent; color: var(--dim); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; }
  .out:hover { background: var(--raised); color: var(--text); }
  .mock { margin-top: 10px; font-size: 11px; color: var(--dim); padding: 0 12px; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; }

  .gate { flex: 1; display: flex; align-items: center; justify-content: center; padding: 40px 20px; }
  .gate-card { max-width: 460px; padding: 36px; display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; border-color: rgba(240, 163, 94, 0.45); }
  .gate-card h1 { font-size: 30px; font-weight: 500; letter-spacing: -0.03em; }
  .gate-card p { color: var(--muted); font-size: 14px; }
  .price strong { font-size: 24px; font-weight: 500; color: var(--text); }
  .small { font-size: 13px; }

  @media (max-width: 860px) {
    .app { flex-direction: column; }
    .side { position: static; height: auto; flex: none; border-right: 0; border-bottom: 1px solid var(--line); padding: 12px 14px; }
    .menu { display: inline-flex; }
    .side-body { display: none; }
    .side.open .side-body { display: flex; }
  }
</style>
