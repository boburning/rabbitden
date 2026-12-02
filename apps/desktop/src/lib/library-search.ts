export type AvailabilityFilter = 'all' | 'present' | 'missing';

export interface LibrarySearch {
  folder?: string;
  q?: string;
  availability?: AvailabilityFilter;
}

/** URL values only filter local records; they never grant filesystem access. */
export function validateLibrarySearch(raw: Record<string, unknown>): LibrarySearch {
  const search: LibrarySearch = {};
  if (typeof raw.folder === 'string' && raw.folder) search.folder = raw.folder;
  if (typeof raw.q === 'string' && raw.q) search.q = raw.q;
  if (raw.availability === 'present' || raw.availability === 'missing')
    search.availability = raw.availability;
  return search;
}
