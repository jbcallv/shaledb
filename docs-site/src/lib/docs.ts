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

const marked = new Marked({
  gfm: true,
  breaks: false,
  renderer: {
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

const ALL_DOCS: DocPage[] = Object.entries(rawModules)
  .map(([path, raw]) => {
    const { meta, body } = parseFrontmatter(raw);
    const fallbackSlug = path.split('/').pop()?.replace(/^\d+-/, '').replace(/\.md$/, '') || 'doc';
    return {
      title: meta.title || fallbackSlug,
      slug: meta.slug || fallbackSlug,
      section: meta.section || 'Docs',
      order: Number(meta.order || 99),
      description: meta.description || '',
      html: marked.parse(body) as string
    };
  })
  .sort((a, b) => a.order - b.order);

export function getAllDocs(): DocPage[] {
  return ALL_DOCS;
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
