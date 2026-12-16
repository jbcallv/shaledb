<script lang="ts">
  let { children } = $props();
</script>

{@render children()}

<style>
  :global(*) { box-sizing: border-box; }
  :global(html), :global(body) { margin: 0; padding: 0; background: #0a0b0d; }
</style>
