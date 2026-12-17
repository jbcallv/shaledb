<script lang="ts">
  import type { Source } from '$lib/api';

  interface Suggestion {
    label: string;
    insert: string;
    hint: string;
    kind: 'keyword' | 'mode' | 'type' | 'fn' | 'source' | 'col';
  }

  let {
    id = 'q',
    value = $bindable(''),
    placeholder = 'FROM source("...")\nMODE STRICT\nEXTRACT *\nLIMIT 100',
    sources = [],
    extraCols = [],
    onrun
  }: {
    id?: string;
    value: string;
    placeholder?: string;
    sources?: Source[];
    extraCols?: string[];
    onrun?: () => void;
  } = $props();

  let textarea: HTMLTextAreaElement | undefined = $state();
  let backdrop: HTMLPreElement | undefined = $state();
  let cursor = $state(0);
  let showMenu = $state(false);
  let activeIdx = $state(0);

  export function focus() {
    textarea?.focus();
  }

  const KW = new Set([
    'WITH', 'FROM', 'JOIN', 'ON', 'AS', 'MODE', 'WHERE', 'EXTRACT', 'AGGREGATE',
    'BY', 'HAVING', 'ORDER', 'ASC', 'DESC', 'LIMIT', 'PROVENANCE', 'INTO',
    'VALUES', 'AND', 'OR', 'NOT', 'IS', 'NULL', 'LIKE'
  ]);
  const MODES = new Set(['STRICT', 'SEMANTIC', 'EXPLORE', 'QUARANTINE']);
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

  function extractDeclaredColumns(src: string): string[] {
    const out = new Set<string>(extraCols.filter(Boolean));
    const m = src.match(/EXTRACT\s*\{([\s\S]*?)\}/i);
    if (m) {
      for (const part of m[1].split(',')) {
        const name = part.trim().match(/^([A-Za-z_][A-Za-z0-9_]*)\s*:/)?.[1];
        if (name) out.add(name);
      }
    }
    return [...out];
  }

  function validateSyntax(src: string): { ok: boolean; msg: string } {
    const t = src.trim();
    if (!t) return { ok: true, msg: 'Pick a source or example above, then write a ShaleQL query.' };
    if (/^\s*SELECT\b/i.test(t)) {
      return { ok: false, msg: 'In ShaleQL, start with FROM source("...") and end with EXTRACT { ... } instead of SELECT.' };
    }
    const stripped = t.replace(/--[^\n]*/g, '').replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/g, '""');
    // Unclosed quote check
    let inDq = false, inSq = false, escNext = false;
    for (const ch of t) {
      if (escNext) { escNext = false; continue; }
      if (ch === '\\') { escNext = true; continue; }
      if (ch === '"' && !inSq) inDq = !inDq;
      else if (ch === "'" && !inDq) inSq = !inSq;
    }
    if (inDq || inSq) return { ok: false, msg: 'Unclosed quote in query.' };

    let braces = 0, parens = 0;
    for (const ch of stripped) {
      if (ch === '{') braces++;
      else if (ch === '}') braces--;
      else if (ch === '(') parens++;
      else if (ch === ')') parens--;
      if (braces < 0 || parens < 0) return { ok: false, msg: 'Unexpected closing brace or parenthesis.' };
    }
    if (braces !== 0) return { ok: false, msg: 'Unclosed { ... } block inside EXTRACT.' };
    if (parens !== 0) return { ok: false, msg: 'Unclosed ( ... ) parenthesis.' };

    if (!/\bFROM\b/i.test(stripped)) {
      return { ok: false, msg: 'Missing FROM source("...") or FROM <cte_name> clause.' };
    }
    if (/source\(\s*""\s*\)/i.test(t)) {
      return { ok: false, msg: 'source("") is empty — click a source on the left or choose a connected folder.' };
    }
    const modeM = t.match(/\bMODE\s+([A-Za-z_]+)/i);
    if (modeM && !MODES.has(modeM[1].toUpperCase())) {
      return { ok: false, msg: `Unknown MODE "${modeM[1]}" — expected STRICT, SEMANTIC, or QUARANTINE.` };
    }
    if (/\bFROM\s+source\s*\(/i.test(stripped) && !/\bEXTRACT\b/i.test(stripped)) {
      return { ok: false, msg: 'Add EXTRACT * or EXTRACT { col: TYPE } to choose columns.' };
    }
    const exM = t.match(/EXTRACT\s*\{([\s\S]*?)\}/i);
    if (exM) {
      for (const rawField of exM[1].split(',').map((s) => s.trim()).filter(Boolean)) {
        const ty = rawField.match(/^[A-Za-z_][A-Za-z0-9_]*\s*:\s*([A-Za-z_]+)\??/)?.[1];
        if (!ty) return { ok: false, msg: `Field "${rawField}" should look like name: TYPE (e.g. amount: CURRENCY).` };
        if (!TYPES.has(ty.toUpperCase())) return { ok: false, msg: `Unknown type "${ty}" — use STRING, INT, FLOAT, CURRENCY, DATE, or BOOL.` };
      }
    }
    return { ok: true, msg: 'Syntax looks good — press Run or ⌘↵.' };
  }

  function computeContext(src: string, pos: number): { replaceStart: number; items: Suggestion[] } {
    const before = src.slice(0, pos);

    // 1. Inside source("...)
    const srcM = before.match(/source\(\s*"([^"\n]*)$/i);
    if (srcM) {
      const typed = srcM[1].toLowerCase();
      const replaceStart = pos - srcM[1].length;
      const items: Suggestion[] = sources
        .filter((s) => !typed || s.uri.toLowerCase().includes(typed) || s.name.toLowerCase().includes(typed))
        .map((s) => ({ label: s.uri, insert: `${s.uri}")`, hint: `${s.name} · ${s.file_count} files`, kind: 'source' }));
      return { replaceStart, items };
    }

    // 2. After MODE
    const modeM = before.match(/\bMODE\s+([A-Za-z]*)$/i);
    if (modeM) {
      const typed = modeM[1].toUpperCase();
      const replaceStart = pos - modeM[1].length;
      const defs: [string, string][] = [
        ['STRICT', 'Stop if any cell or TotalCheck fails'],
        ['SEMANTIC', 'Skip unmatched sheets & bad cells cleanly'],
        ['EXPLORE', 'Alias for SEMANTIC · skip unmatched layouts'],
        ['QUARANTINE', 'Keep valid files & isolate failures']
      ];
      return {
        replaceStart,
        items: defs.filter(([k]) => k.startsWith(typed)).map(([k, hint]) => ({ label: k, insert: k, hint, kind: 'mode' }))
      };
    }

    // 3. After `:` inside EXTRACT { ... }
    const lastOpen = before.lastIndexOf('{');
    const lastClose = before.lastIndexOf('}');
    if (lastOpen > lastClose) {
      const colonM = before.slice(lastOpen).match(/:\s*([A-Za-z]*)$/);
      if (colonM) {
        const typed = colonM[1].toUpperCase();
        const replaceStart = pos - colonM[1].length;
        const types: [string, string][] = [
          ['STRING', 'Text values'],
          ['CURRENCY', 'Money ($1,234.50, €99) + TotalChecks'],
          ['DATE', 'Dates normalized to YYYY-MM-DD'],
          ['FLOAT', 'Decimal numbers & percentages'],
          ['INT', 'Whole integers'],
          ['BOOL', 'True / false flags']
        ];
        return {
          replaceStart,
          items: types
            .filter(([t]) => t.startsWith(typed))
            .map(([t, hint]) => ({ label: t, insert: t, hint, kind: 'type' }))
        };
      }
    }

    // 4. General word prefix completion (clauses, functions, columns)
    const wordM = before.match(/([A-Za-z_][A-Za-z0-9_]*)$/);
    const word = wordM ? wordM[1] : '';
    const replaceStart = pos - word.length;
    const up = word.toUpperCase();

    const pool: Suggestion[] = [
      { label: 'FROM source("...")', insert: 'FROM source("")', hint: 'Read files, folders or globs', kind: 'keyword' },
      { label: 'MODE STRICT', insert: 'MODE STRICT', hint: 'Fail immediately on bad cells', kind: 'mode' },
      { label: 'MODE SEMANTIC', insert: 'MODE SEMANTIC', hint: 'Explore & skip unmatched layouts', kind: 'mode' },
      { label: 'MODE QUARANTINE', insert: 'MODE QUARANTINE', hint: 'Return good rows & isolate bad files', kind: 'mode' },
      { label: 'WHERE', insert: 'WHERE ', hint: 'Filter rows or SEMANTIC("...") topics', kind: 'keyword' },
      { label: 'EXTRACT *', insert: 'EXTRACT *', hint: 'Auto-infer columns & align layouts', kind: 'keyword' },
      { label: 'EXTRACT { ... }', insert: 'EXTRACT {  }', hint: 'Typed columns + header pinning', kind: 'keyword' },
      { label: 'WITH PROVENANCE', insert: 'WITH PROVENANCE', hint: 'Attach file & row origin per row', kind: 'keyword' },
      { label: 'AGGREGATE', insert: 'AGGREGATE SUM() BY ', hint: 'Group & summarize columns', kind: 'keyword' },
      { label: 'ORDER BY', insert: 'ORDER BY  DESC', hint: 'Sort output rows', kind: 'keyword' },
      { label: 'LIMIT', insert: 'LIMIT 100', hint: 'Cap returned rows', kind: 'keyword' },
      { label: 'INTO postgres(...)', insert: 'INTO postgres("", table = "", mode = "sync")', hint: 'Write verified rows to Postgres', kind: 'fn' },
      { label: 'SEMANTIC("...")', insert: 'SEMANTIC("")', hint: 'Fuzzy text meaning filter', kind: 'fn' },
      { label: 'CONTAINS(col, "...")', insert: 'CONTAINS(, "")', hint: 'Substring check', kind: 'fn' },
      { label: 'FUZZY_MATCH(a, b, 0.85)', insert: 'FUZZY_MATCH(, , 0.85)', hint: 'Join/filter fuzzy names', kind: 'fn' },
      { label: 'SUM(...)', insert: 'SUM()', hint: 'Sum numeric/currency column', kind: 'fn' },
      { label: 'COUNT(*)', insert: 'COUNT(*)', hint: 'Count rows', kind: 'fn' },
      ...extractDeclaredColumns(src).map((c) => ({ label: c, insert: c, hint: 'Extracted column', kind: 'col' as const }))
    ];

    if (!word) return { replaceStart, items: pool.slice(0, 8) };
    const items = pool.filter((s) => s.label.toUpperCase().startsWith(up) || s.label.toUpperCase().includes(up)).slice(0, 8);
    return { replaceStart, items };
  }

  const rendered = $derived(highlight(value));
  const lint = $derived(validateSyntax(value));
  const completion = $derived(computeContext(value, cursor));

  function syncScroll() {
    if (!textarea || !backdrop) return;
    backdrop.scrollTop = textarea.scrollTop;
    backdrop.scrollLeft = textarea.scrollLeft;
  }

  function updateCursor() {
    if (!textarea) return;
    cursor = textarea.selectionStart;
  }

  function applySuggestion(s: Suggestion) {
    if (!textarea) return;
    const { replaceStart } = completion;
    let ins = s.insert;
    // Avoid double `")` if user already has closing quote & paren right after cursor
    const after = value.slice(cursor);
    if (s.kind === 'source' && after.startsWith('")')) {
      ins = s.label;
    }
    value = value.slice(0, replaceStart) + ins + after;
    const nextPos = replaceStart + (ins.endsWith('("")') || ins.endsWith('("")') ? ins.length - 2 : ins.endsWith('""') ? ins.length - 1 : ins.length);
    showMenu = false;
    activeIdx = 0;
    queueMicrotask(() => {
      if (!textarea) return;
      textarea.focus();
      textarea.selectionStart = textarea.selectionEnd = nextPos;
      cursor = nextPos;
    });
  }

  function onInput() {
    updateCursor();
    activeIdx = 0;
    const before = value.slice(0, cursor);
    const shouldSuggest =
      /source\("[^"\n]*$/i.test(before)
      || /\bMODE\s+[A-Za-z]*$/i.test(before)
      || /:\s*[A-Za-z]*$/.test(before)
      || /[A-Za-z_]{2,}$/.test(before);
    showMenu = shouldSuggest && completion.items.length > 0;
  }

  function onKeyDown(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      e.preventDefault();
      showMenu = false;
      onrun?.();
      return;
    }
    if (e.ctrlKey && e.code === 'Space') {
      e.preventDefault();
      updateCursor();
      activeIdx = 0;
      showMenu = completion.items.length > 0;
      return;
    }
    if (showMenu && completion.items.length > 0) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        activeIdx = (activeIdx + 1) % completion.items.length;
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        activeIdx = (activeIdx - 1 + completion.items.length) % completion.items.length;
        return;
      }
      if (e.key === 'Enter' || e.key === 'Tab') {
        e.preventDefault();
        applySuggestion(completion.items[activeIdx] ?? completion.items[0]);
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        showMenu = false;
        return;
      }
    }
    if (e.key === 'Tab' && textarea) {
      e.preventDefault();
      const start = textarea.selectionStart;
      const end = textarea.selectionEnd;
      value = `${value.slice(0, start)}  ${value.slice(end)}`;
      queueMicrotask(() => {
        if (!textarea) return;
        textarea.selectionStart = textarea.selectionEnd = start + 2;
        cursor = start + 2;
      });
    }
  }
</script>

<div class="editor-shell">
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
      oninput={onInput}
      onclick={updateCursor}
      onkeyup={updateCursor}
      onscroll={syncScroll}
      onkeydown={onKeyDown}
      onblur={() => setTimeout(() => (showMenu = false), 140)}
    ></textarea>

    {#if showMenu && completion.items.length > 0}
      <div class="ac-menu" role="listbox" aria-label="ShaleQL suggestions">
        {#each completion.items as item, idx}
          <button
            type="button"
            role="option"
            aria-selected={idx === activeIdx}
            class="ac-item"
            class:active={idx === activeIdx}
            onmousedown={(e) => { e.preventDefault(); applySuggestion(item); }}
          >
            <span class="ac-left">
              <span class="ac-kind {item.kind}">{item.kind}</span>
              <span class="mono ac-lbl">{item.label}</span>
            </span>
            <span class="ac-hint">{item.hint}</span>
          </button>
        {/each}
        <div class="ac-foot"><span>Tab or Enter to insert · Esc to close</span><span>Ctrl+Space anytime</span></div>
      </div>
    {/if}
  </div>

  <div class="lint-bar" class:warn={!lint.ok}>
    <span>{lint.msg}</span>
    <span class="dim mono kbd-tip">Ctrl+Space suggestions</span>
  </div>
</div>

<style>
  .editor-shell { display: flex; flex-direction: column; }
  .shale-editor { position: relative; background: #0b0c0f; min-height: 200px; border-radius: 0 0 14px 14px; }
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
  .pre { position: absolute; inset: 0; pointer-events: none; overflow: hidden; color: #d5d8dc; }
  .pre code { font: inherit; }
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
  .ta::placeholder { color: var(--dim); -webkit-text-fill-color: var(--dim); }
  .ta::selection { background: rgba(240, 163, 94, 0.28); }
  .pre :global(.tok-cmt) { color: #6c737d; font-style: italic; }
  .pre :global(.tok-str) { color: #7fd1a0; }
  .pre :global(.tok-kw) { color: #f0a35e; font-weight: 600; }
  .pre :global(.tok-mode) { color: #ffd089; font-weight: 600; }
  .pre :global(.tok-type) { color: #79c0ff; }
  .pre :global(.tok-fn) { color: #c8a6ff; }
  .pre :global(.tok-num) { color: #e5c07b; }
  .pre :global(.tok-var) { color: #f6b97f; }

  .ac-menu {
    position: absolute;
    left: 14px;
    right: 14px;
    top: calc(100% - 4px);
    z-index: 30;
    background: #12151a;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
    overflow: hidden;
  }
  .ac-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border: 0;
    border-bottom: 1px solid var(--border);
    background: transparent;
    color: var(--text);
    cursor: pointer;
    text-align: left;
  }
  .ac-item:hover, .ac-item.active { background: rgba(240, 163, 94, 0.12); }
  .ac-left { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .ac-kind { font: 600 10px var(--mono); text-transform: uppercase; padding: 2px 6px; border-radius: 5px; background: var(--raised); color: var(--dim); }
  .ac-kind.keyword { color: #f0a35e; }
  .ac-kind.mode { color: #ffd089; }
  .ac-kind.type { color: #79c0ff; }
  .ac-kind.fn { color: #c8a6ff; }
  .ac-kind.source { color: #7fd1a0; }
  .ac-lbl { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ac-hint { font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ac-foot { display: flex; justify-content: space-between; padding: 6px 12px; font-size: 11px; color: var(--dim); background: var(--surface); }

  .lint-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 16px;
    border-top: 1px solid var(--border);
    background: var(--surface);
    font-size: 12px;
    color: var(--muted);
    border-radius: 0 0 14px 14px;
  }
  .lint-bar.warn { color: var(--accent); background: rgba(240, 163, 94, 0.06); }
  .kbd-tip { font-size: 11px; }
</style>
