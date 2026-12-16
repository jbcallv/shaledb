import { getAllDocs } from '$lib/docs';

export const prerender = true;

export function GET() {
  const urls = getAllDocs().map((d) =>
    d.slug === 'introduction' ? 'https://docs.shaledb.com/' : `https://docs.shaledb.com/docs/${d.slug}`
  );
  const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls.map((u) => `  <url><loc>${u}</loc></url>`).join('\n')}
</urlset>
`;
  return new Response(body, { headers: { 'Content-Type': 'application/xml' } });
}
