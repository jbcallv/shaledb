<script lang="ts">
  import { getAllDocs, getDocBySlug } from '$lib/docs';

  const docs = getAllDocs();
  const doc = getDocBySlug('introduction')!;
  const next = docs[1];
</script>

<svelte:head>
  <title>{doc.title} · ShaleDB Docs</title>
  <meta name="description" content={doc.description} />
</svelte:head>

<article class="prose">
  {@html doc.html}
</article>

{#if next}
  <div class="pager">
    <span></span>
    <a href={`/docs/${next.slug}`}>Next: {next.title} →</a>
  </div>
{/if}

<style>
  .pager {
    margin-top: 40px; padding-top: 18px; border-top: 1px solid var(--border);
    display: flex; justify-content: space-between; font-size: 14px; font-weight: 500;
  }
</style>
