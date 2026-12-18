import { Marked } from 'marked';
import hljs from 'highlight.js/lib/core';
import bash from 'highlight.js/lib/languages/bash';
import dockerfile from 'highlight.js/lib/languages/dockerfile';
import ini from 'highlight.js/lib/languages/ini';
import json from 'highlight.js/lib/languages/json';
import sql from 'highlight.js/lib/languages/sql';
import typescript from 'highlight.js/lib/languages/typescript';

hljs.registerLanguage('bash', bash);
hljs.registerLanguage('zsh', bash);
hljs.registerLanguage('sh', bash);
hljs.registerLanguage('sql', sql);
hljs.registerLanguage('typescript', typescript);
hljs.registerLanguage('ts', typescript);
hljs.registerLanguage('json', json);
hljs.registerLanguage('toml', ini);
hljs.registerLanguage('dockerfile', dockerfile);

export interface DocPage {
  title: string;
  slug: string;
  section: string;
  order: number;
  description: string;
  html: string;
}

/** One searchable chunk: a page intro or a single h2/h3 section, as plain text. */
export interface SearchEntry {
  slug: string;
  page: string;
  section: string;
  heading: string;
  anchor: string;
  /** Prose only. */
  text: string;
  /** Code blocks, searched but ranked lower. */
  code: string;
}

/** Markdown inline syntax to plain text (used for heading ids and the search index). */
export function plainText(md: string): string {
  return md
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`([^`]*)`/g, '$1')
    .replace(/\*\*([^*]+)\*\*|__([^_]+)__/g, '$1$2')
    .replace(/<[^>]+>/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

export function slugify(text: string): string {
  return plainText(text)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/** Gives every h2/h3 a stable id; duplicates get -2, -3. Same rule used by the renderer and the index. */
function makeIdTracker() {
  const seen = new Map<string, number>();
  return (text: string) => {
    const base = slugify(text) || 'section';
    const n = (seen.get(base) ?? 0) + 1;
    seen.set(base, n);
    return n === 1 ? base : `${base}-${n}`;
  };
}

let nextHeadingId: (text: string) => string = makeIdTracker();

const marked = new Marked({
  gfm: true,
  breaks: false,
  renderer: {
    heading({ tokens, depth, text }) {
      const inner = this.parser.parseInline(tokens);
      if (depth < 2 || depth > 3) return `<h${depth}>${inner}</h${depth}>\n`;
      const id = nextHeadingId(text);
      return `<h${depth} id="${id}"><a class="anchor" href="#${id}" aria-hidden="true" tabindex="-1">#</a>${inner}</h${depth}>\n`;
    },
    code({ text, lang }) {
      const language = lang && hljs.getLanguage(lang) ? lang : '';
      const highlighted = language
        ? hljs.highlight(text, { language }).value
        : escapeHtml(text);
      return `<div class="code-wrap"><pre><code class="hljs ${language ? `language-${language}` : ''}">${highlighted}</code></pre></div>`;
    }
  }
});

function escapeHtml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function parseFrontmatter(raw: string): { meta: Record<string, string>; body: string } {
  const normalized = raw.replace(/\r\n/g, '\n');
  if (!normalized.startsWith('---\n')) {
    return { meta: {}, body: normalized };
  }
  const end = normalized.indexOf('\n---\n', 4);
  if (end === -1) {
    return { meta: {}, body: normalized };
  }
  const fm = normalized.slice(4, end);
  const body = normalized.slice(end + 5);
  const meta: Record<string, string> = {};
  for (const line of fm.split('\n')) {
    const idx = line.indexOf(':');
    if (idx > 0) {
      meta[line.slice(0, idx).trim()] = line.slice(idx + 1).trim();
    }
  }
  return { meta, body };
}

const rawModules = import.meta.glob('../content/*.md', {
  query: '?raw',
  import: 'default',
  eager: true
}) as Record<string, string>;

const PARSED: (DocPage & { body: string })[] = Object.entries(rawModules)
  .map(([path, raw]) => {
    const { meta, body } = parseFrontmatter(raw);
    const fallbackSlug = path.split('/').pop()?.replace(/^\d+-/, '').replace(/\.md$/, '') || 'doc';
    return {
      title: meta.title || fallbackSlug,
      slug: meta.slug || fallbackSlug,
      section: meta.section || 'Docs',
      order: Number(meta.order || 99),
      description: meta.description || '',
      html: (nextHeadingId = makeIdTracker(), marked.parse(body) as string),
      body
    };
  })
  .sort((a, b) => a.order - b.order);

/** Splits each page's markdown into sections on h2/h3 (outside code fences). */
function buildIndex(): SearchEntry[] {
  const out: SearchEntry[] = [];
  for (const doc of PARSED) {
    const nextId = makeIdTracker();
    const blank = (heading = '', anchor = ''): SearchEntry => ({ slug: doc.slug, page: doc.title, section: doc.section, heading, anchor, text: '', code: '' });
    let current = blank();
    const lines: string[] = [];
    const codeLines: string[] = [];
    const flush = () => {
      current.text = plainText(lines.join(' '));
      current.code = codeLines.join(' ').replace(/[│├└─]+/g, ' ').replace(/\s+/g, ' ').trim();
      if (current.heading || current.text) out.push(current);
      lines.length = 0;
      codeLines.length = 0;
    };
    let fence = false;
    for (const line of doc.body.split('\n')) {
      if (line.startsWith('```')) { fence = !fence; continue; }
      if (fence) { codeLines.push(line); continue; }
      const m = line.match(/^(#{1,3})\s+(.*)$/);
      if (m && m[1].length === 1) continue;
      if (m) {
        flush();
        current = blank(plainText(m[2]), nextId(m[2]));
      } else if (/^\s*\|/.test(line)) {
        // table row: keep the cells, drop the pipes and the |---| divider
        if (!/^[\s|:-]+$/.test(line)) lines.push(line.split('|').map((c) => c.trim()).filter((c) => c && !/^[—–-]$/.test(c)).join(' · ') + '.');
      } else {
        lines.push(line.replace(/^\s*(?:[-*]|\d+\.)\s+/, ''));
      }
    }
    flush();
  }
  return out;
}

const ALL_DOCS: DocPage[] = PARSED.map(({ body: _body, ...doc }) => doc);
const SEARCH_INDEX: SearchEntry[] = buildIndex();

export function getSearchIndex(): SearchEntry[] {
  return SEARCH_INDEX;
}

export function getAllDocs(): DocPage[] {
  return ALL_DOCS;
}

export function getAllDocsWithMarkdown(): (DocPage & { body: string })[] {
  return PARSED;
}

export function getDocBySlug(slug: string): DocPage | undefined {
  return ALL_DOCS.find((d) => d.slug === slug);
}

export function getGroupedNav(): { section: string; items: DocPage[] }[] {
  const groups = new Map<string, DocPage[]>();
  for (const doc of ALL_DOCS) {
    const arr = groups.get(doc.section) ?? [];
    arr.push(doc);
    groups.set(doc.section, arr);
  }
  return Array.from(groups.entries()).map(([section, items]) => ({ section, items }));
}
