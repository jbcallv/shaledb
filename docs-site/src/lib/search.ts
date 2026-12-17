import type { SearchEntry } from './docs';

export interface SearchHit {
  entry: SearchEntry;
  href: string;
  /** Escaped HTML with <mark> around matched terms. */
  title: string;
  snippet: string;
  /** The snippet came from a code block. */
  code: boolean;
  score: number;
}

const escapeHtml = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

export function pageHref(slug: string, anchor = ''): string {
  const base = slug === 'introduction' ? '/' : `/docs/${slug}`;
  return anchor ? `${base}#${anchor}` : base;
}

function highlight(text: string, terms: string[]): string {
  if (!terms.length) return escapeHtml(text);
  const re = new RegExp(`(${terms.map(escapeRe).join('|')})`, 'gi');
  return text
    .split(re)
    .map((part, i) => (i % 2 ? `<mark>${escapeHtml(part)}</mark>` : escapeHtml(part)))
    .join('');
}

function snippetAround(text: string, terms: string[], width = 150): string {
  const lower = text.toLowerCase();
  let at = -1;
  for (const t of terms) {
    const i = lower.indexOf(t);
    if (i !== -1 && (at === -1 || i < at)) at = i;
  }
  if (at === -1) at = 0;
  let start = Math.max(0, at - Math.floor(width / 3));
  if (start > 0) {
    const space = text.indexOf(' ', start);
    if (space !== -1 && space < at) start = space + 1;
  }
  let end = Math.min(text.length, start + width);
  if (end < text.length) {
    const space = text.lastIndexOf(' ', end);
    if (space > at) end = space;
  }
  const cut = text.slice(start, end);
  return (start > 0 ? '… ' : '') + highlight(cut, terms) + (end < text.length ? ' …' : '');
}

/**
 * Every term must appear somewhere in the section (page title, heading or body).
 * Title and heading matches rank above body matches; whole-word and prefix matches rank higher.
 */
export function search(index: SearchEntry[], query: string, limit = 8): SearchHit[] {
  const terms = query
    .toLowerCase()
    .split(/\s+/)
    .map((t) => t.trim())
    .filter(Boolean);
  if (!terms.length) return [];

  const hits: SearchHit[] = [];
  for (const entry of index) {
    const page = entry.page.toLowerCase();
    const heading = entry.heading.toLowerCase();
    const text = entry.text.toLowerCase();
    const code = entry.code.toLowerCase();
    let score = 0;
    let ok = true;
    let proseHits = 0;
    for (const t of terms) {
      const word = new RegExp(`(^|[^a-z0-9])${escapeRe(t)}`);
      const inPage = page.includes(t);
      const inHeading = heading.includes(t);
      const inText = text.includes(t);
      const inCode = code.includes(t);
      if (!inPage && !inHeading && !inText && !inCode) { ok = false; break; }
      if (inHeading) score += word.test(heading) ? 30 : 18;
      if (inPage) score += word.test(page) ? (entry.heading ? 10 : 40) : 6;
      if (inText) { proseHits++; score += Math.min(12, (text.split(t).length - 1) * 3) + (word.test(text) ? 2 : 0); }
      else if (inCode) score += 2;
    }
    if (!ok) continue;
    if (!entry.heading) score += 5; // the page itself
    const useProse = proseHits > 0 || !code || !terms.some((t) => code.includes(t));
    hits.push({
      entry,
      href: pageHref(entry.slug, entry.anchor),
      title: highlight(entry.heading || entry.page, terms),
      snippet: useProse ? snippetAround(entry.text, terms) : snippetAround(entry.code, terms, 110),
      code: !useProse,
      score
    });
  }
  hits.sort((a, b) => b.score - a.score);
  return hits.slice(0, limit);
}
