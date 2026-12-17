<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, sub, actions }: { title: string; sub?: string; actions?: Snippet } = $props();
</script>

<svelte:head><title>{title} · ShaleDB Cloud</title></svelte:head>
<header>
  <div>
    <h1>{title}</h1>
    {#if sub}<p>{sub}</p>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  header { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 16px 24px; padding: 32px 40px 26px; border-bottom: 1px solid var(--line); }
  h1 { font-size: 30px; font-weight: 500; letter-spacing: -0.03em; }
  p { max-width: 640px; margin-top: 8px; font-size: 15.5px; line-height: 1.5; font-weight: 300; color: var(--muted); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  @media (max-width: 700px) { header { padding: 22px 18px 18px; } h1 { font-size: 26px; } }
</style>
