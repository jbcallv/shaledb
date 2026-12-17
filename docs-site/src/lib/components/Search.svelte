<script lang="ts">
  import { goto } from '$app/navigation';
  import { getSearchIndex } from '$lib/docs';
  import { search, type SearchHit } from '$lib/search';

  let { onnavigate }: { onnavigate?: () => void } = $props();

  const index = getSearchIndex();
  let query = $state('');
  let open = $state(false);
  let active = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();
  let rootEl: HTMLDivElement | undefined = $state();

  const hits: SearchHit[] = $derived(search(index, query));
  const listId = 'docs-search-results';

  $effect(() => {
    query;
    active = 0;
  });

  function choose(hit: SearchHit | undefined) {
    if (!hit) return;
    goto(hit.href);
    query = '';
    open = false;
    inputEl?.blur();
    onnavigate?.();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      open = true;
      active = hits.length ? (active + 1) % hits.length : 0;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = hits.length ? (active - 1 + hits.length) % hits.length : 0;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      choose(hits[active]);
    } else if (e.key === 'Escape') {
      if (query) query = '';
      else inputEl?.blur();
      open = false;
    }
  }

  function onWindowKey(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    const typing = target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);
    if (((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') || (e.key === '/' && !typing)) {
      e.preventDefault();
      inputEl?.focus();
      open = true;
    }
  }

  function onWindowPointer(e: PointerEvent) {
    if (rootEl && !rootEl.contains(e.target as Node)) open = false;
  }

  $effect(() => {
    if (!open || !hits.length) return;
    document.getElementById(`${listId}-${active}`)?.scrollIntoView({ block: 'nearest' });
  });
</script>

<svelte:window onkeydown={onWindowKey} onpointerdown={onWindowPointer} />

<div class="search" bind:this={rootEl}>
  <label class="box">
    <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="5" /><path d="M11 11l3.5 3.5" /></svg>
    <span class="sr">Search docs</span>
    <input
      bind:this={inputEl}
      bind:value={query}
      onkeydown={onKey}
      onfocus={() => (open = true)}
      oninput={() => (open = true)}
      type="search"
      placeholder="Search docs"
      autocomplete="off"
      spellcheck="false"
      role="combobox"
      aria-expanded={open && query.trim().length > 0}
      aria-controls={listId}
      aria-autocomplete="list"
      aria-activedescendant={open && hits.length ? `${listId}-${active}` : undefined}
    />
  </label>

  {#if open && query.trim()}
    <div class="panel">
      {#if hits.length}
        <ul id={listId} role="listbox" aria-label="Search results">
          {#each hits as hit, i (hit.href)}
            <li
              id={`${listId}-${i}`}
              role="option"
              aria-selected={i === active}
              class:active={i === active}
              onpointermove={() => (active = i)}
            >
              <a href={hit.href} onclick={(e) => { e.preventDefault(); choose(hit); }} tabindex="-1">
                <span class="where">{hit.entry.page}{#if hit.entry.heading}<span class="sep">›</span>{/if}</span>
                <span class="title">{@html hit.title}</span>
                {#if hit.snippet}<span class="snippet" class:code={hit.code}>{@html hit.snippet}</span>{/if}
              </a>
            </li>
          {/each}
        </ul>
        <p class="foot"><span>↑↓ to move</span><span>Enter to open</span><span>Esc to close</span></p>
      {:else}
        <p class="none">No results for “{query.trim()}”. Try a type like <code>CURRENCY</code> or a connector like <code>s3://</code>.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .search { position: relative; flex: 1 1 280px; max-width: 440px; margin: 0 auto; }
  .box { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 12px; border: 1px solid var(--border-strong); border-radius: 10px; background: var(--surface); transition: border-color 0.15s; }
  .box:focus-within { border-color: #4a4f57; }
  .box svg { width: 15px; height: 15px; flex: none; fill: none; stroke: var(--dim); stroke-width: 1.6; stroke-linecap: round; }
  input { flex: 1; min-width: 0; border: 0; background: none; font: 400 15px var(--sans); color: var(--text); outline: none; }
  input::placeholder { color: var(--dim); }
  input::-webkit-search-cancel-button { filter: invert(0.6); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }

  .panel {
    position: absolute; top: calc(100% + 8px); left: 0; right: 0; z-index: 50;
    width: max(100%, min(560px, calc(100vw - 32px)));
    background: #0E1013; border: 1px solid var(--border-strong); border-radius: 12px;
    box-shadow: 0 24px 48px -12px rgba(0, 0, 0, 0.6);
    overflow: hidden; animation: drop 0.14s ease-out;
  }
  @keyframes drop { from { opacity: 0; transform: translateY(-4px); } }
  @media (prefers-reduced-motion: reduce) { .panel { animation: none; } }

  ul { list-style: none; margin: 0; padding: 6px; max-height: min(460px, 60vh); overflow-y: auto; }
  li a { display: flex; flex-direction: column; gap: 3px; padding: 10px 12px; border-radius: 8px; color: var(--text); text-decoration: none; }
  li.active a { background: #16191E; }
  .where { font-size: 12.5px; color: var(--dim); }
  .sep { margin: 0 6px; }
  .title { font-size: 15px; font-weight: 500; line-height: 1.35; }
  .snippet { font-size: 13.5px; line-height: 1.5; color: var(--muted); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .snippet.code { font-family: var(--mono); font-size: 12.5px; -webkit-line-clamp: 1; line-clamp: 1; }
  .panel :global(mark) { background: rgba(240, 163, 94, 0.16); color: var(--accent); border-radius: 2px; padding: 0 1px; }

  .foot { margin: 0; padding: 9px 16px; border-top: 1px solid var(--border); display: flex; gap: 16px; font-size: 12px; color: var(--dim); }
  .none { margin: 0; padding: 18px 16px; font-size: 14px; line-height: 1.6; color: var(--muted); }
  .none code { font-family: var(--mono); font-size: 13px; color: var(--text); background: #16191E; padding: 1px 5px; border-radius: 4px; }

  @media (max-width: 860px) {
    .search { order: 3; flex-basis: 100%; max-width: none; }
    .panel { width: 100%; }
    .foot { display: none; }
  }
</style>
