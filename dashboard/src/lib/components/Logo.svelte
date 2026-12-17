<script lang="ts">
  let { size = 24, wordmark = true }: { size?: number; wordmark?: boolean } = $props();
</script>

<span class="logo">
  <svg width={size} height={size * 0.73} viewBox="3.5 4 27.5 20" aria-hidden="true">
    <path d="M7 4h21l-3.5 5.5H3.5z" fill="#F0A35E" />
    <path d="M10 11.25h21l-3.5 5.5H6.5z" fill="#F0A35E" opacity=".62" />
    <path d="M7 18.5h21L24.5 24H3.5z" fill="#F0A35E" opacity=".34" />
  </svg>
  {#if wordmark}<span class="word" style="font-size:{size * 0.75}px">shale<em>db</em></span>{/if}
</span>

<style>
  .logo { display: inline-flex; align-items: center; gap: 9px; color: var(--text); }
  .word { font-family: var(--sans); font-weight: 600; letter-spacing: -0.01em; }
  em { font-style: normal; color: var(--dim); font-weight: 600; }
</style>
