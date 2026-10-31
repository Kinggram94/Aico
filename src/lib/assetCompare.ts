export function hasComparableLineage(tags: string[]): boolean {
  return tags.some(
    (tag) => /^lineage:.+$/.test(tag) || /^lineage-attachment:.+$/.test(tag),
  );
}
