<script lang="ts">
  let { size = 28, color = '#F0A35E' }: { size?: number; color?: string } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
  <path d="M7 6h21l-3.5 5.5H3.5z" fill={color} />
  <path d="M10 13.25h21l-3.5 5.5H6.5z" fill={color} opacity=".62" />
  <path d="M7 20.5h21L24.5 26H3.5z" fill={color} opacity=".34" />
</svg>
