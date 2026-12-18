import { getAllDocs } from '$lib/docs';

export const prerender = true;

export function GET() {
  const entries = getAllDocs().map((d) => ({
    loc: d.slug === 'introduction' ? 'https://docs.shaledb.com/' : `https://docs.shaledb.com/docs/${d.slug}`,
    priority: d.slug === 'introduction' ? '1.0' : '0.85'
  }));
  const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries
  .map(
    (e) =>
      `  <url>\n    <loc>${e.loc}</loc>\n    <lastmod>2026-12-17</lastmod>\n    <changefreq>weekly</changefreq>\n    <priority>${e.priority}</priority>\n  </url>`
  )
  .join('\n')}
</urlset>
`;
  return new Response(body, { headers: { 'Content-Type': 'application/xml' } });
}
