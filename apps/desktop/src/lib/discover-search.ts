import type { RaCatalogAchievementFilter, RaPublicCatalogRequest } from '@rabbitden/contracts';

import { parseApplicationSearch } from './library-search';

export const defaultDiscoverAchievementFilter = 'published';
export const maxComparisonGames = 100;

export interface DiscoverSearch {
  system?: number | undefined;
  q?: string;
  achievements?: RaCatalogAchievementFilter | undefined;
  cursor?: string;
  compare?: string | undefined;
  view?: 'comparison' | undefined;
}

interface DiscoverPageHistory {
  scope: string;
  cursor: string;
  previous: readonly (string | null)[];
}

declare module '@tanstack/react-router' {
  interface HistoryState {
    discoverPages?: DiscoverPageHistory | undefined;
    discoverGameOrigin?: number;
    discoverComparisonReturn?:
      | {
          search: DiscoverSearch;
          pages?: DiscoverPageHistory | undefined;
        }
      | undefined;
  }
}

export function publicId(value: unknown): number | undefined {
  const id = typeof value === 'string' && /^\d{1,10}$/.test(value) ? Number(value) : value;
  return typeof id === 'number' && Number.isInteger(id) && id > 0 && id <= 4_294_967_295
    ? id
    : undefined;
}

export function validateDiscoverSearch(raw: Record<string, unknown>): DiscoverSearch {
  const search: DiscoverSearch = {};
  const system = publicId(raw.system);
  if ('system' in raw) search.system = system;
  if (typeof raw.q === 'string' && raw.q) search.q = raw.q;
  if (typeof raw.q === 'number' && publicId(raw.q) !== undefined) search.q = String(raw.q);
  if ('achievements' in raw) {
    const filter = raw.achievements;
    search.achievements =
      filter === 'any' || filter === 'published' || filter === 'none' ? filter : undefined;
  }
  if (typeof raw.cursor === 'string' && raw.cursor) search.cursor = raw.cursor;
  if ('compare' in raw) {
    search.compare = system === undefined ? undefined : comparisonGameIds(raw.compare)?.join(',');
  }
  if ('view' in raw) search.view = raw.view === 'comparison' ? 'comparison' : undefined;
  return search;
}

export function comparisonGameIds(value: unknown): number[] | null {
  if (typeof value !== 'string' || !value.length || value.length > maxComparisonGames * 11)
    return null;
  const fields = value.split(',');
  if (fields.length > maxComparisonGames) return null;
  const games = new Set<number>();
  for (const field of fields) {
    if (!/^[1-9]\d{0,9}$/.test(field)) return null;
    const id = publicId(field);
    if (id === undefined) return null;
    games.add(id);
  }
  return [...games];
}

export function comparisonLink(system: number, gameIds: number[]) {
  const params = new URLSearchParams({
    system: String(system),
    compare: gameIds.join(','),
    view: 'comparison',
  });
  return `/discover?${params}`;
}

export function readComparisonLink(value: string): DiscoverSearch | null {
  const text = value.trim();
  if (!text.startsWith('/discover?') || text.length > maxComparisonGames * 13 + 48) return null;
  const params = new URLSearchParams(text.slice('/discover?'.length));
  if (
    params.getAll('system').length !== 1 ||
    params.getAll('compare').length !== 1 ||
    params.getAll('view').length !== 1 ||
    params.get('view') !== 'comparison'
  )
    return null;
  const { system, compare } = validateDiscoverSearch(parseApplicationSearch(params.toString()));
  return system !== undefined && compare ? { system, compare, view: 'comparison' } : null;
}

export function discoverRequest(search: DiscoverSearch, system: number): RaPublicCatalogRequest {
  return {
    systemId: system,
    query: search.q?.trim() || null,
    achievements: search.achievements ?? defaultDiscoverAchievementFilter,
    pageSize: 30,
    cursor: search.cursor ?? null,
  };
}
