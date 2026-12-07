import type { LibraryEntry, LibraryPageRequest } from '@rabbitden/contracts';
import { defaultParseSearch, type HistoryState } from '@tanstack/react-router';

type AvailabilityFilter = 'all' | 'present' | 'missing';

export interface LibrarySearch {
  folder?: string;
  q?: string;
  availability?: AvailabilityFilter;
  cursor?: string;
  savedQuery?: string;
  savedAfter?: number;
  manualShelf?: string | undefined;
  shelfListAfter?: string | undefined;
  shelfGamesAfter?: string | undefined;
  smartShelf?: string | undefined;
  smartShelfAfter?: string | undefined;
}

interface ShelfPageHistory {
  shelf: string;
  after: string;
  previous: readonly (string | undefined)[];
}

interface LibraryPageHistory {
  scope: string;
  cursor: string;
  previous: readonly (string | null)[];
}

export interface LibraryGoalReturn {
  accountUlid: string;
  query?: string;
  gameId: number;
  cursors: readonly (number | null)[];
  index: number;
}

export type LibrarySelectedCopy = Pick<LibraryEntry, 'id' | 'sha256'> & {
  snapshotId?: string;
  preparedLocation?: Pick<LibraryEntry, 'rootId' | 'relativePath'>;
};

declare module '@tanstack/react-router' {
  interface HistoryState {
    libraryPages?: LibraryPageHistory;
    savedLibraryPages?: { cursor: number; query?: string; previous: readonly (number | null)[] };
    savedLibraryGameOrigin?: number;
    libraryGoalReturn?: LibraryGoalReturn;
    manualShelfListPages?: ShelfPageHistory;
    manualShelfGamePages?: ShelfPageHistory;
    manualShelfGameOrigin?: number;
    smartShelfPages?: ShelfPageHistory;
    smartShelfGameOrigin?: number;
    librarySelectedCopy?: LibrarySelectedCopy;
  }
}

const shelfLinkFields = [
  'manualShelf',
  'shelfListAfter',
  'shelfGamesAfter',
  'smartShelf',
  'smartShelfAfter',
] as const;
const comparisonLinkFields = ['system', 'compare'] as const;
const maxShelfPosition = '9223372036854775807';

export function parseApplicationSearch(search: string): Record<string, unknown> {
  const parsed: Record<string, unknown> = defaultParseSearch(search);
  let raw: URLSearchParams | undefined;
  // Validate IDs from their original decimal text when the default parser has coerced a value.
  const fields =
    'compare' in parsed || parsed.view === 'comparison'
      ? [...shelfLinkFields, ...comparisonLinkFields]
      : shelfLinkFields;
  for (const field of fields) {
    if (typeof parsed[field] !== 'number') continue;
    const value = (raw ??= new URLSearchParams(search)).get(field);
    if (value !== null) parsed[field] = value;
  }
  return parsed;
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
  const shelf = raw.manualShelf;
  const manualShelf =
    shelf === 'all' || shelf === 'archived' || isShelfId(shelf) ? shelf : undefined;
  // TanStack merges these values into the parsed search, so clear rejected shelf fields explicitly.
  if ('manualShelf' in raw) search.manualShelf = manualShelf;
  if ('shelfListAfter' in raw) {
    search.shelfListAfter =
      manualShelf && isShelfId(raw.shelfListAfter) ? raw.shelfListAfter : undefined;
  }
  if ('shelfGamesAfter' in raw) {
    search.shelfGamesAfter =
      isShelfId(manualShelf) && isShelfPosition(raw.shelfGamesAfter)
        ? raw.shelfGamesAfter
        : undefined;
  }
  const smartShelf =
    raw.smartShelf === 'all' || isShelfId(raw.smartShelf) ? raw.smartShelf : undefined;
  if ('smartShelf' in raw) search.smartShelf = smartShelf;
  if ('smartShelfAfter' in raw) {
    const after = raw.smartShelfAfter;
    search.smartShelfAfter =
      (smartShelf === 'all' && isShelfId(after)) ||
      (isShelfId(smartShelf) &&
        typeof after === 'string' &&
        after.startsWith(smartShelf + ':') &&
        /^[a-f0-9]{32}:[a-f0-9]{32}:[1-9][0-9]{0,9}$/.test(after) &&
        Number(after.slice(after.lastIndexOf(':') + 1)) <= 0xffff_ffff)
        ? after
        : undefined;
  }
  return search;
}

function isShelfId(value: unknown): value is string {
  return typeof value === 'string' && /^[a-f0-9]{32}$/.test(value);
}

function isShelfPosition(value: unknown): value is string {
  return (
    typeof value === 'string' &&
    /^[1-9]\d{0,18}$/.test(value) &&
    (value.length < maxShelfPosition.length || value <= maxShelfPosition)
  );
}

export function shelfPaginationState(
  { manualShelfListPages, manualShelfGamePages, smartShelfPages }: HistoryState,
  search?: LibrarySearch,
) {
  const keepManual = !search || search.manualShelf;
  const keepSmart = !search || search.smartShelfAfter;
  return {
    ...(keepManual && manualShelfListPages && { manualShelfListPages }),
    ...(keepManual && manualShelfGamePages && { manualShelfGamePages }),
    ...(keepSmart && smartShelfPages && { smartShelfPages }),
  };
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
