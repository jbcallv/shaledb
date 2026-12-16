<script lang="ts">
  import type { Provider } from '$lib/api';
  let { provider, size = 40 }: { provider: Provider; size?: number } = $props();
  const look: Record<Provider, [string, string]> = {
    gdrive: ['DR', '#1F9D55'],
    dropbox: ['DB', '#3B82F6'],
    s3: ['S3', '#C9971F'],
    gcs: ['GS', '#7C8591'],
    local: ['FS', '#6366F1']
  };
</script>

<span aria-hidden="true" style="width:{size}px;height:{size}px;background:{look[provider][1]};font-size:{size * 0.32}px;border-radius:{size / 4}px">{look[provider][0]}</span>

<style>
  span { display: inline-flex; flex-shrink: 0; align-items: center; justify-content: center; color: #fff; font-weight: 700; font-family: var(--sans); }
</style>
