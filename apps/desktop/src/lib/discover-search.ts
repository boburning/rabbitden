import type { RaCatalogAchievementFilter, RaPublicCatalogRequest } from '@rabbitden/contracts';

export const defaultDiscoverAchievementFilter = 'published';

export interface DiscoverSearch {
  system?: number;
  q?: string;
  achievements?: RaCatalogAchievementFilter | undefined;
  cursor?: string;
}

interface DiscoverPageHistory {
  scope: string;
  cursor: string;
  previous: readonly (string | null)[];
}

declare module '@tanstack/react-router' {
  interface HistoryState {
    discoverPages?: DiscoverPageHistory;
    discoverGameOrigin?: number;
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
  if (system !== undefined) search.system = system;
  if (typeof raw.q === 'string' && raw.q) search.q = raw.q;
  if (typeof raw.q === 'number' && publicId(raw.q) !== undefined) search.q = String(raw.q);
  if ('achievements' in raw) {
    const filter = raw.achievements;
    search.achievements =
      filter === 'any' || filter === 'published' || filter === 'none' ? filter : undefined;
  }
  if (typeof raw.cursor === 'string' && raw.cursor) search.cursor = raw.cursor;
  return search;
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
