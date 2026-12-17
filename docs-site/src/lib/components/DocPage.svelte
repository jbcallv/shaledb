<script lang="ts">
  import type { DocPage } from '$lib/docs';

  let { doc, prev, next, path }: { doc: DocPage; prev: DocPage | null; next: DocPage | null; path: string } = $props();
  const hrefFor = (slug: string) => (slug === 'introduction' ? '/' : `/docs/${slug}`);
</script>

<svelte:head>
  <title>{doc.slug === 'introduction' ? 'ShaleDB docs' : `${doc.title} · ShaleDB docs`}</title>
  <meta name="description" content={doc.description} />
  <link rel="canonical" href={`https://docs.shaledb.com${path}`} />
  <meta property="og:title" content={`${doc.title} · ShaleDB docs`} />
  <meta property="og:description" content={doc.description} />
</svelte:head>

<p class="eyebrow">{doc.section}</p>
<article class="prose">
  {@html doc.html}
</article>

<nav class="pager" aria-label="Previous and next page">
  {#if prev}
    <a href={hrefFor(prev.slug)} class="card"><span>Previous</span>← {prev.title}</a>
  {:else}<span></span>{/if}
  {#if next}
    <a href={hrefFor(next.slug)} class="card r"><span>Next</span>{next.title} →</a>
  {/if}
</nav>

<style>
  .eyebrow { margin: 0 0 10px; font: 500 11.5px var(--mono); letter-spacing: .14em; text-transform: uppercase; color: var(--dim); }
  .pager { margin-top: 56px; display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .card { display: flex; flex-direction: column; gap: 4px; border: 1px solid var(--border); background: var(--surface); border-radius: 8px; padding: 16px 18px; color: var(--text); font-weight: 500; text-decoration: none; transition: border-color 0.15s; }
  .card:hover { border-color: var(--border-strong); color: var(--text); }
  .card span { font-size: 13px; font-weight: 400; color: var(--dim); }
  .r { text-align: right; grid-column: 2; }
  @media (max-width: 560px) { .pager { grid-template-columns: 1fr; } .r { grid-column: auto; } }
</style>
