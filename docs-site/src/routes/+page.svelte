<script lang="ts">
  import DocPage from '$lib/components/DocPage.svelte';
  import { getAllDocs, getDocBySlug } from '$lib/docs';

  const docs = getAllDocs();
  const doc = getDocBySlug('introduction')!;
</script>

<DocPage {doc} prev={null} next={docs[1] ?? null} path="/" />
