import { error } from '@sveltejs/kit';
import { getAllDocs, getDocBySlug } from '$lib/docs';

export const prerender = true;

export function entries() {
  return getAllDocs().map((d) => ({ slug: d.slug }));
}

export function load({ params }: { params: { slug: string } }) {
  const docs = getAllDocs();
  const idx = docs.findIndex((d) => d.slug === params.slug);
  const doc = getDocBySlug(params.slug);
  if (!doc || idx === -1) {
    throw error(404, `Doc '${params.slug}' not found`);
  }
  return {
    doc,
    prev: idx > 0 ? docs[idx - 1] : null,
    next: idx + 1 < docs.length ? docs[idx + 1] : null
  };
}
