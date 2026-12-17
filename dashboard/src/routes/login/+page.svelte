<script lang="ts">
  import Logo from '$lib/components/Logo.svelte';
  import { api, redirectTo, MOCK } from '$lib/api';
  import { page } from '$app/stores';

  let email = $state('');
  let sending = $state(false);
  let sent = $state(false);
  let error = $state('');
  const rows = [
    ['Commercial Auto', '1,870,000', '1,208,500'],
    ['General Liability', '960,000', '528,000'],
    ['Cyber Liability', '840,000', '294,000'],
    ['Inland Marine', '410,000', '143,500']
  ];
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

<div class="page">
  <section class="form-side">
    <a href="https://shaledb.com" class="brand" aria-label="ShaleDB"><Logo size={26} /></a>

    <div class="form-wrap">
      {#if sent}
        <h1>Check your email</h1>
        <p class="lede">We sent a sign-in link to <strong>{email}</strong>. It expires in 15 minutes.</p>
        <button class="btn btn-ghost btn-lg" onclick={() => (sent = false)}>Use a different email</button>
        {#if MOCK}<a class="btn btn-lg" href="/">Continue (mock mode)</a>{/if}
      {:else}
        <h1>Sign in to ShaleDB Cloud</h1>
        <p class="lede">New here? Signing in creates your workspace.</p>
        {#if urlError}<p class="error-box">{urlError}</p>{/if}
        <div class="sso-row">
          <button class="btn btn-ghost btn-lg sso" onclick={() => redirectTo('/auth/google/start')}>
            <svg width="18" height="18" viewBox="0 0 48 48" aria-hidden="true"><path fill="#FFC107" d="M43.6 20.5H42V20H24v8h11.3C33.7 32.7 29.2 36 24 36c-6.6 0-12-5.4-12-12s5.4-12 12-12c3.1 0 5.8 1.2 7.9 3.1l5.7-5.7C34 6.1 29.3 4 24 4 12.9 4 4 12.9 4 24s8.9 20 20 20 20-8.9 20-20c0-1.3-.1-2.4-.4-3.5z"/><path fill="#FF3D00" d="M6.3 14.7l6.6 4.8C14.7 15.1 19 12 24 12c3.1 0 5.8 1.2 7.9 3.1l5.7-5.7C34 6.1 29.3 4 24 4 16.3 4 9.7 8.3 6.3 14.7z"/><path fill="#4CAF50" d="M24 44c5.2 0 9.9-2 13.4-5.2l-6.2-5.2C29.2 35.1 26.7 36 24 36c-5.2 0-9.6-3.3-11.3-8l-6.5 5C9.5 39.6 16.2 44 24 44z"/><path fill="#1976D2" d="M43.6 20.5H42V20H24v8h11.3c-.8 2.2-2.2 4.2-4.1 5.6l6.2 5.2C37 39.2 44 34 44 24c0-1.3-.1-2.4-.4-3.5z"/></svg>
            Continue with Google
          </button>
          <button class="btn btn-ghost btn-lg sso" onclick={() => redirectTo('/auth/github/start')}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M9 19c-4 1.5-4-2-6-2.5M15 21v-3.5a3 3 0 0 0-.9-2.3c3-.3 6-1.5 6-6.6a5 5 0 0 0-1.4-3.6 4.7 4.7 0 0 0-.1-3.5s-1.1-.3-3.6 1.4a12.4 12.4 0 0 0-6.4 0C6.1 1.2 5 1.5 5 1.5a4.7 4.7 0 0 0-.1 3.5A5 5 0 0 0 3.5 8.6c0 5 3 6.3 6 6.6a3 3 0 0 0-.9 2.3V21" /></svg>
            Continue with GitHub
          </button>
        </div>
        <div class="or"><span></span>or use your work email<span></span></div>
        <form onsubmit={sendLink}>
          <label class="field">Work email
            <input class="input" type="email" required autocomplete="email" placeholder="you@company.com" bind:value={email} />
          </label>
          {#if error}<p class="error-box">{error}</p>{/if}
          <button class="btn btn-lg" type="submit" disabled={sending}>{sending ? 'Sending…' : 'Email me a sign-in link'}</button>
        </form>
        <p class="foot">Running Shale locally? You don't need an account. <a href="https://docs.shaledb.com/docs/installation">Read the docs</a></p>
      {/if}
    </div>

    <p class="legal">By continuing you agree to the <a href="https://shaledb.com/terms">Terms</a> and <a href="https://shaledb.com/privacy">Privacy Policy</a>.</p>
  </section>

  <aside class="preview" aria-label="Example result">
    <div class="preview-in">
      <p class="eyebrow">Loss ratio by program</p>
      <p class="pitch">Every number checked against its file, and traced to the cell it came from.</p>
      <div class="card result">
        <div class="r-head"><span>loss_ratio_by_program</span><span class="ms">4 ms</span></div>
        <table class="t">
          <thead><tr><th scope="col">Program</th><th scope="col" class="r">Premium</th><th scope="col" class="r">Losses</th></tr></thead>
          <tbody>
            {#each rows as r, i}
              <tr style="animation-delay: {0.15 + i * 0.08}s"><td>{r[0]}</td><td class="r mono dim">{r[1]}</td><td class="r mono">{r[2]}</td></tr>
            {/each}
          </tbody>
        </table>
        <div class="held"><span class="dot"></span>mga_corrupt_upload.xlsx held: its rows don't add up to its total</div>
      </div>
    </div>
  </aside>
</div>

<style>
  .page { min-height: 100vh; display: flex; flex-wrap: wrap; background: var(--bg); }
  .form-side { flex: 1 1 520px; min-width: 0; display: flex; flex-direction: column; padding: 28px clamp(20px, 5vw, 64px); gap: 32px; }
  .brand { align-self: flex-start; }
  .form-wrap { width: 100%; max-width: 400px; margin: auto 0; align-self: center; display: flex; flex-direction: column; gap: 14px; }
  h1 { font-size: 34px; font-weight: 500; letter-spacing: -0.03em; line-height: 1.1; }
  .lede { margin-bottom: 10px; font-size: 16px; color: var(--muted); }
  .lede strong { color: var(--text); font-weight: 500; }
  .sso-row { display: flex; flex-direction: column; gap: 10px; }
  .sso { width: 100%; gap: 12px; }
  .or { display: flex; align-items: center; gap: 12px; margin: 6px 0; color: var(--dim); font-size: 13px; }
  .or span { flex: 1; height: 1px; background: var(--border); }
  form { display: flex; flex-direction: column; gap: 14px; }
  .foot { margin-top: 12px; padding-top: 18px; border-top: 1px solid var(--line); font-size: 14px; color: var(--dim); }
  .foot a, .legal a { color: var(--muted); }
  .legal { font-size: 13px; color: var(--dim); }

  .preview { flex: 1 1 460px; min-width: 0; display: flex; align-items: center; justify-content: center; padding: 48px clamp(20px, 5vw, 64px); background: #0b0c0f; background-image: radial-gradient(circle at center, #15181c 1px, transparent 1.3px); background-size: 20px 20px; border-left: 1px solid var(--line); }
  .preview-in { width: 100%; max-width: 480px; display: flex; flex-direction: column; gap: 14px; }
  .pitch { font-size: 24px; line-height: 1.3; font-weight: 500; letter-spacing: -0.02em; margin-bottom: 14px; }
  .result { overflow: hidden; }
  .r-head { display: flex; justify-content: space-between; padding: 12px 16px; border-bottom: 1px solid var(--border); font: 400 12.5px var(--mono); color: var(--dim); }
  .ms { color: var(--accent); }
  .result tbody tr { animation: rowIn 0.35s ease-out both; }
  @keyframes rowIn { from { opacity: 0; transform: translateY(4px); } }
  .held { display: flex; align-items: center; gap: 10px; padding: 12px 16px; border-top: 1px solid var(--border); background: rgba(248, 113, 113, 0.06); font-size: 13px; color: #f5b3b4; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: #f87171; flex: none; }
  @media (prefers-reduced-motion: reduce) { .result tbody tr { animation: none; } }
  @media (max-width: 900px) { .preview { display: none; } }
</style>
