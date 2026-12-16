<script lang="ts">
  let {
    id = 'q',
    value = $bindable(''),
    placeholder = 'FROM source("...")\nMODE STRICT\nEXTRACT *\nLIMIT 100',
    onrun
  }: {
    id?: string;
    value: string;
    placeholder?: string;
    onrun?: () => void;
  } = $props();

  let textarea: HTMLTextAreaElement | undefined = $state();
  let backdrop: HTMLPreElement | undefined = $state();

  export function focus() {
    textarea?.focus();
  }

  const KW = new Set([
    'WITH', 'FROM', 'JOIN', 'ON', 'AS', 'MODE', 'WHERE', 'EXTRACT', 'AGGREGATE',
    'BY', 'HAVING', 'ORDER', 'ASC', 'DESC', 'LIMIT', 'PROVENANCE', 'INTO',
    'VALUES', 'AND', 'OR', 'NOT', 'IS', 'NULL', 'LIKE'
  ]);
  const MODES = new Set(['STRICT', 'SEMANTIC', 'QUARANTINE']);
  const TYPES = new Set(['STRING', 'TEXT', 'INT', 'INTEGER', 'FLOAT', 'NUMBER', 'CURRENCY', 'MONEY', 'DATE', 'BOOL', 'BOOLEAN']);
  const FUNCS = new Set([
    'SOURCE', 'POSTGRES', 'PG', 'PARQUET', 'CSV', 'SEMANTIC', 'FUZZY_MATCH',
    'SIMILARITY', 'HAMMING_DIST', 'SUM', 'COUNT', 'AVG', 'MIN', 'MAX',
    'CONTAINS', 'LOWER', 'UPPER', 'TRIM', 'STRPOS'
  ]);

  const TOKEN_RE =
    /(--[^\n]*)|("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')|\b(\d+(?:\.\d+)?)\b|\b([A-Za-z_][A-Za-z0-9_]*)\b(\??)/g;

  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

  function highlight(src: string): string {
    if (!src) return '';
    let out = '';
    let last = 0;
    TOKEN_RE.lastIndex = 0;
    for (const m of src.matchAll(TOKEN_RE)) {
      const idx = m.index ?? 0;
      if (idx > last) out += esc(src.slice(last, idx));
      const [full, comment, str, num, word, opt] = m;
      if (comment) {
        out += `<span class="tok-cmt">${esc(comment)}</span>`;
      } else if (str) {
        out += `<span class="tok-str">${esc(str)}</span>`;
      } else if (num) {
        out += `<span class="tok-num">${esc(num)}</span>`;
      } else if (word) {
        const up = word.toUpperCase();
        if (word === '_provenance') {
          out += `<span class="tok-var">${esc(word)}</span>${esc(opt)}`;
        } else if (KW.has(up)) {
          out += `<span class="tok-kw">${esc(word)}</span>${esc(opt)}`;
        } else if (MODES.has(up)) {
          out += `<span class="tok-mode">${esc(word)}</span>${esc(opt)}`;
        } else if (TYPES.has(up)) {
          out += `<span class="tok-type">${esc(word + opt)}</span>`;
        } else if (FUNCS.has(up)) {
          out += `<span class="tok-fn">${esc(word)}</span>${esc(opt)}`;
        } else {
          out += esc(full);
        }
      }
      last = idx + full.length;
    }
    if (last < src.length) out += esc(src.slice(last));
    return src.endsWith('\n') ? `${out} ` : out;
  }

  const rendered = $derived(highlight(value));

  function syncScroll() {
    if (!textarea || !backdrop) return;
    backdrop.scrollTop = textarea.scrollTop;
    backdrop.scrollLeft = textarea.scrollLeft;
  }

  function onKeyDown(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      e.preventDefault();
      onrun?.();
      return;
    }
    if (e.key === 'Tab' && textarea) {
      e.preventDefault();
      const start = textarea.selectionStart;
      const end = textarea.selectionEnd;
      value = `${value.slice(0, start)}  ${value.slice(end)}`;
      queueMicrotask(() => {
        if (!textarea) return;
        textarea.selectionStart = textarea.selectionEnd = start + 2;
      });
    }
  }
</script>

<div class="shale-editor">
  <pre bind:this={backdrop} class="layer pre" aria-hidden="true"><code>{@html rendered}</code></pre>
  <textarea
    {id}
    bind:this={textarea}
    bind:value
    {placeholder}
    class="layer ta"
    spellcheck="false"
    autocapitalize="off"
    autocomplete="off"
    autocorrect="off"
    rows="7"
    onscroll={syncScroll}
    onkeydown={onKeyDown}
  ></textarea>
</div>

<style>
  .shale-editor {
    position: relative;
    background: var(--bg);
    min-height: 184px;
  }
  .layer {
    margin: 0;
    padding: 16px 18px;
    border: 0;
    font-family: var(--mono);
    font-size: 14px;
    line-height: 1.75;
    letter-spacing: 0;
    tab-size: 2;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    word-break: normal;
  }
  .pre {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    color: #d5d8dc;
  }
  .pre code {
    font: inherit;
  }
  .ta {
    position: relative;
    z-index: 1;
    display: block;
    width: 100%;
    min-height: 184px;
    resize: vertical;
    background: transparent;
    color: transparent;
    -webkit-text-fill-color: transparent;
    caret-color: var(--accent);
    outline: none;
    overflow: auto;
  }
  .ta::placeholder {
    color: var(--dim);
    -webkit-text-fill-color: var(--dim);
  }
  .ta::selection {
    background: rgba(240, 163, 94, 0.28);
  }
  .pre :global(.tok-cmt) { color: #6c737d; font-style: italic; }
  .pre :global(.tok-str) { color: #7fd1a0; }
  .pre :global(.tok-kw) { color: #f0a35e; font-weight: 600; }
  .pre :global(.tok-mode) { color: #ffd089; font-weight: 600; }
  .pre :global(.tok-type) { color: #79c0ff; }
  .pre :global(.tok-fn) { color: #c8a6ff; }
  .pre :global(.tok-num) { color: #e5c07b; }
  .pre :global(.tok-var) { color: #f6b97f; }
</style>
