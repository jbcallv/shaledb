import { getAllDocs } from '$lib/docs';

export const prerender = true;

export function GET() {
  const docs = getAllDocs();
  const lines = [
    '# ShaleDB Documentation',
    '',
    '> Official documentation for ShaleDB — the zero-ETL Rust query and verification engine for messy Excel spreadsheets, PDFs, Word docs, CSV/JSON files, PostgreSQL, and cloud storage.',
    '',
    '- Main site: https://shaledb.com/',
    '- Full docs for LLMs: https://docs.shaledb.com/llms-full.txt',
    '- GitHub: https://github.com/jbcallv/shaledb',
    '',
    '## Guides',
    ''
  ];

  for (const d of docs) {
    const url = d.slug === 'introduction' ? 'https://docs.shaledb.com/' : `https://docs.shaledb.com/docs/${d.slug}`;
    lines.push(`- [${d.title}](${url}): ${d.description}`);
  }

  return new Response(lines.join('\n') + '\n', {
    headers: { 'Content-Type': 'text/plain; charset=utf-8' }
  });
}
