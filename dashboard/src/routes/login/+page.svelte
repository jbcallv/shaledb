<script lang="ts">
  import Logo from '$lib/components/Logo.svelte';
  import { api, redirectTo, MOCK } from '$lib/api';
  import { page } from '$app/stores';

  let email = $state('');
  let sending = $state(false);
  let sent = $state(false);
  let error = $state('');
  // The backend redirects here with ?error=... when an OAuth or magic-link sign-in fails.
  const urlError = $derived($page.url.searchParams.get('error'));

  async function sendLink(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    sending = true;
    try {
      await api.sendMagicLink(email.trim());
      sent = true;
    } catch (err) {
      error = (err as Error).message;
    } finally {
      sending = false;
    }
  }
</script>

<svelte:head><title>Sign in · ShaleDB Cloud</title></svelte:head>

<div class="wrap">
  <svg class="strata" preserveAspectRatio="none" viewBox="0 0 1440 900" aria-hidden="true"><g fill="none" stroke="#16191D"><path d="M0 620 C 300 590, 520 660, 820 620 S 1240 570, 1440 610" /><path d="M0 680 C 320 650, 540 720, 840 676 S 1250 630, 1440 670" /><path d="M0 750 C 340 715, 560 790, 860 740 S 1260 700, 1440 740" /><path d="M0 830 C 360 790, 580 870, 880 816 S 1270 780, 1440 820" /></g></svg>

  <div class="inner">
    <a href="https://shaledb.com" class="brand" aria-label="ShaleDB"><Logo size={32} /></a>

    <div class="card box">
      {#if sent}
        <div class="head">
          <h1>Check your email</h1>
          <p>We sent a sign-in link to <strong>{email}</strong>. It expires in 15 minutes.</p>
        </div>
        <button class="btn btn-ghost btn-lg" onclick={() => (sent = false)}>Use a different email</button>
        {#if MOCK}<a class="btn btn-lg" href="/">Continue (mock mode)</a>{/if}
      {:else}
        <div class="head">
          <h1>Sign in to ShaleDB Cloud</h1>
          <p>New here? Signing in creates your workspace.</p>
        </div>
        {#if urlError}<p class="error-box">{urlError}</p>{/if}
        <button class="btn btn-ghost btn-lg sso" onclick={() => redirectTo('/auth/google/start')}>
          <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path fill="#EA4335" d="M12 10.2v3.9h5.4c-.2 1.3-1.5 3.8-5.4 3.8-3.3 0-6-2.7-6-6s2.7-6 6-6c1.9 0 3.1.8 3.8 1.5l2.6-2.5C16.8 3.3 14.6 2.4 12 2.4 6.7 2.4 2.4 6.7 2.4 12s4.3 9.6 9.6 9.6c5.5 0 9.2-3.9 9.2-9.4 0-.6-.1-1.1-.2-1.6H12z"/></svg>
          Continue with Google
        </button>
        <button class="btn btn-ghost btn-lg sso" onclick={() => redirectTo('/auth/github/start')}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M9 19c-4 1.5-4-2-6-2.5M15 21v-3.5a3 3 0 0 0-.9-2.3c3-.3 6-1.5 6-6.6a5 5 0 0 0-1.4-3.6 4.7 4.7 0 0 0-.1-3.5s-1.1-.3-3.6 1.4a12.4 12.4 0 0 0-6.4 0C6.1 1.2 5 1.5 5 1.5a4.7 4.7 0 0 0-.1 3.5A5 5 0 0 0 3.5 8.6c0 5 3 6.3 6 6.6a3 3 0 0 0-.9 2.3V21" /></svg>
          Continue with GitHub
        </button>
        <div class="or"><span></span>or<span></span></div>
        <form onsubmit={sendLink}>
          <label class="field">Work email
            <input class="input" type="email" required autocomplete="email" placeholder="you@company.com" bind:value={email} />
          </label>
          {#if error}<p class="error-box">{error}</p>{/if}
          <button class="btn btn-lg" type="submit" disabled={sending}>{sending ? 'Sending…' : 'Email me a sign-in link'}</button>
        </form>
      {/if}
    </div>

    <p class="foot">Running Shale locally? You don't need an account. <a href="https://docs.shaledb.com">Read the docs</a></p>
    <p class="foot small">By continuing you agree to the <a href="https://shaledb.com/terms">Terms</a> and <a href="https://shaledb.com/privacy">Privacy Policy</a>.</p>
  </div>
</div>

<style>
  .wrap { position: relative; min-height: 100vh; display: flex; align-items: center; justify-content: center; padding: 48px 20px; overflow: hidden; }
  .strata { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .inner { position: relative; width: 100%; max-width: 420px; display: flex; flex-direction: column; gap: 24px; }
  .brand { align-self: center; }
  .box { padding: 32px; display: flex; flex-direction: column; gap: 14px; border-radius: 20px; }
  .head { text-align: center; display: flex; flex-direction: column; gap: 6px; margin-bottom: 8px; }
  h1 { font-family: var(--display); font-size: 26px; letter-spacing: -0.03em; }
  .head p { font-size: 14px; color: var(--muted); }
  .sso { width: 100%; }
  .or { display: flex; align-items: center; gap: 12px; margin: 4px 0; color: var(--dim); font-size: 12px; }
  .or span { flex: 1; height: 1px; background: var(--border); }
  form { display: flex; flex-direction: column; gap: 14px; }
  .foot { text-align: center; font-size: 13px; color: var(--dim); }
  .foot.small { font-size: 12px; }
  .foot a { color: var(--muted); }
  @media (max-width: 480px) { .box { padding: 24px 20px; } }
</style>
