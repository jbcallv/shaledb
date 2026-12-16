<script lang="ts">
  let { data } = $props();
</script>

<svelte:head>
  <title>{data.doc.title} · ShaleDB Docs</title>
  <meta name="description" content={data.doc.description} />
</svelte:head>

<article class="prose">
  {@html data.doc.html}
</article>

<div class="pager">
  {#if data.prev}
    <a href={data.prev.slug === 'introduction' ? '/' : `/docs/${data.prev.slug}`}>
      ← {data.prev.title}
    </a>
  {:else}
    <span></span>
  {/if}
  {#if data.next}
    <a href={`/docs/${data.next.slug}`}>
      {data.next.title} →
    </a>
  {/if}
</div>

<style>
  .pager {
    margin-top: 40px; padding-top: 18px; border-top: 1px solid var(--border);
    display: flex; justify-content: space-between; font-size: 14px; font-weight: 500;
  }
</style>
