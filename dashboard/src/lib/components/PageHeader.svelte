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
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 18px 28px; border-bottom: 1px solid var(--line); }
  h1 { font-family: var(--display); font-size: 22px; letter-spacing: -0.02em; }
  p { font-size: 13px; color: var(--dim); margin-top: 2px; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  @media (max-width: 700px) { header { padding: 16px 18px; } }
</style>
