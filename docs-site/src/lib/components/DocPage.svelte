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
  .eyebrow { margin: 0 0 14px; font-family: var(--mono); font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--accent); }
  .pager { margin-top: 56px; display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .card { display: flex; flex-direction: column; gap: 4px; border: 1px solid var(--border); background: var(--surface); border-radius: 14px; padding: 18px 20px; color: var(--text); font-weight: 600; }
  .card:hover { border-color: rgba(240, 163, 94, 0.5); color: var(--text); }
  .card span { font-size: 12px; font-weight: 500; color: var(--dim); font-family: var(--mono); }
  .r { text-align: right; grid-column: 2; }
  @media (max-width: 560px) { .pager { grid-template-columns: 1fr; } .r { grid-column: auto; } }
</style>
