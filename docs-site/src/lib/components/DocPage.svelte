<script lang="ts">
  import type { DocPage } from '$lib/docs';

  let { doc, prev, next, path }: { doc: DocPage; prev: DocPage | null; next: DocPage | null; path: string } = $props();
  const hrefFor = (slug: string) => (slug === 'introduction' ? '/' : `/docs/${slug}`);
  const canonical = $derived(`https://docs.shaledb.com${path}`);
  const pageTitle = $derived(doc.slug === 'introduction' ? 'ShaleDB docs' : `${doc.title} · ShaleDB docs`);
  const jsonLdTag = $derived(
    `<script type="application/ld+json">${JSON.stringify({
      '@context': 'https://schema.org',
      '@graph': [
        {
          '@type': 'TechArticle',
          headline: doc.title,
          description: doc.description,
          url: canonical,
          author: { '@type': 'Organization', name: 'ShaleDB', url: 'https://shaledb.com/' },
          publisher: { '@type': 'Organization', name: 'ShaleDB', url: 'https://shaledb.com/' },
          isPartOf: { '@type': 'WebSite', name: 'ShaleDB Docs', url: 'https://docs.shaledb.com/' }
        },
        {
          '@type': 'BreadcrumbList',
          itemListElement: [
            { '@type': 'ListItem', position: 1, name: 'ShaleDB', item: 'https://shaledb.com/' },
            { '@type': 'ListItem', position: 2, name: 'Docs', item: 'https://docs.shaledb.com/' },
            ...(doc.slug === 'introduction'
              ? []
              : [{ '@type': 'ListItem', position: 3, name: doc.title, item: canonical }])
          ]
        }
      ]
    }).replace(/</g, '\\u003c')}<` + '/script>'
  );
</script>

<svelte:head>
  <title>{pageTitle}</title>
  <meta name="description" content={doc.description} />
  <meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1" />
  <link rel="canonical" href={canonical} />
  <meta property="og:title" content={pageTitle} />
  <meta property="og:description" content={doc.description} />
  <meta property="og:url" content={canonical} />
  <meta property="og:type" content="article" />
  <meta property="og:site_name" content="ShaleDB Docs" />
  <meta property="og:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content={pageTitle} />
  <meta name="twitter:description" content={doc.description} />
  <meta name="twitter:image" content="https://shaledb.com/media/exec_walkthrough_poster.jpg" />
  <link rel="alternate" type="text/plain" title="LLMs Index" href="https://docs.shaledb.com/llms.txt" />
  {@html jsonLdTag}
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
