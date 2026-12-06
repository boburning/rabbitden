import type { LibraryEntry, LibraryPageRequest } from '@rabbitden/contracts';

type AvailabilityFilter = 'all' | 'present' | 'missing';

export interface LibrarySearch {
  folder?: string;
  q?: string;
  availability?: AvailabilityFilter;
  cursor?: string;
  savedQuery?: string;
  savedAfter?: number;
}

interface LibraryPageHistory {
  scope: string;
  cursor: string;
  previous: readonly (string | null)[];
}

export interface LibraryGoalReturn {
  accountUlid: string;
  gameId: number;
  cursors: readonly (number | null)[];
  index: number;
}

declare module '@tanstack/react-router' {
  interface HistoryState {
    libraryPages?: LibraryPageHistory;
    savedLibraryPages?: { cursor: number; query?: string; previous: readonly (number | null)[] };
    savedLibraryGameOrigin?: number;
    libraryGoalReturn?: LibraryGoalReturn;
    librarySelectedCopy?: Pick<LibraryEntry, 'id' | 'sha256'>;
  }
}

/** URL values only filter local records; they never grant filesystem access. */
export function validateLibrarySearch(raw: Record<string, unknown>): LibrarySearch {
  const search: LibrarySearch = {};
  if (typeof raw.folder === 'string' && raw.folder) search.folder = raw.folder;
  if (typeof raw.q === 'string' && raw.q) search.q = raw.q;
  if (raw.availability === 'present' || raw.availability === 'missing')
    search.availability = raw.availability;
  if (typeof raw.cursor === 'string' && raw.cursor) search.cursor = raw.cursor;
  if (typeof raw.savedQuery === 'string' && raw.savedQuery) search.savedQuery = raw.savedQuery;
  if (
    typeof raw.savedAfter === 'number' &&
    Number.isInteger(raw.savedAfter) &&
    raw.savedAfter > 0 &&
    raw.savedAfter <= 0xffff_ffff
  ) {
    search.savedAfter = raw.savedAfter;
  }
  return search;
}

export function libraryPageRequest(search: LibrarySearch): LibraryPageRequest {
  return {
    rootId: search.folder ?? null,
    availability:
      search.availability === 'present' || search.availability === 'missing'
        ? search.availability
        : null,
    query: search.q?.trim() || null,
    pageSize: 50,
    cursor: search.cursor ?? null,
  };
}
