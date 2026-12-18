import { getAllDocsWithMarkdown } from '$lib/docs';

export const prerender = true;

export function GET() {
  const docs = getAllDocsWithMarkdown();
  const parts = [
    '# ShaleDB — Complete Documentation Corpus',
    '',
    'Source: https://docs.shaledb.com/',
    ''
  ];

  for (const d of docs) {
    const url = d.slug === 'introduction' ? 'https://docs.shaledb.com/' : `https://docs.shaledb.com/docs/${d.slug}`;
    parts.push(`---`);
    parts.push(`URL: ${url}`);
    parts.push(`Section: ${d.section}`);
    parts.push(`Summary: ${d.description}`);
    parts.push('');
    parts.push(d.body.trim());
    parts.push('');
  }

  return new Response(parts.join('\n'), {
    headers: { 'Content-Type': 'text/plain; charset=utf-8' }
  });
}
