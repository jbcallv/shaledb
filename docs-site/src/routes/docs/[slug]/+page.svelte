<script lang="ts">
  import DocPage from '$lib/components/DocPage.svelte';

  let { data } = $props();
</script>

<DocPage doc={data.doc} prev={data.prev} next={data.next} path={data.doc.slug === 'introduction' ? '/' : `/docs/${data.doc.slug}`} />
