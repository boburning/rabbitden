import type { RaPublicCatalogBrowsePage } from '@rabbitden/contracts';
import { skipToken, useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { Link, getRouteApi, useRouter, useRouterState } from '@tanstack/react-router';
import { ArrowLeft, ChevronRight, Search } from 'lucide-react';
import { useEffect } from 'react';

import { LibraryPageNavigation } from '../components/LibraryPageNavigation';
import { Button } from '../components/ui/button';
import { NativeSelect } from '../components/ui/native-select';
import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { discoverRequest, publicId } from '../lib/discover-search';
import type { DiscoverSearch } from '../lib/discover-search';
import { ApplicationError } from '../lib/errors';
import { formatDate, plural } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

const discover = getRouteApi('/discover');
const game = getRouteApi('/game/$gameId');

type CatalogService = NonNullable<ApplicationClient['publicCatalog']>;

export function DiscoverScreen() {
  const { client } = useApplication();
  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <h1 tabIndex={-1}>Discover</h1>
        <p>Browse the public RetroAchievements catalogs saved on this device.</p>
      </header>
      {client.publicCatalog ? (
        <SavedCatalog clientId={client.id} service={client.publicCatalog} />
      ) : (
        <section className="no-results">
          <h2>Open the RAbbitDen app</h2>
          <p>Public catalogs are read from your local workspace in the app.</p>
        </section>
      )}
    </section>
  );
}

function SavedCatalog({ clientId, service }: { clientId: string; service: CatalogService }) {
  const search = discover.useSearch();
  const navigate = discover.useNavigate();
  const history = useRouterState({ select: (state) => state.location.state.discoverPages });
  const key = applicationKeys.publicCatalog(clientId);
  const systems = useInfiniteQuery({
    queryKey: [...key, 'systems'],
    queryFn: ({ pageParam }) => service.systems(pageParam),
    initialPageParam: null as number | null,
    getNextPageParam: (last) => last.nextSystemId,
    networkMode: 'always',
    retry: false,
  });
  const choices = systems.data?.pages.flatMap((page) => page.systems) ?? [];
  const system = search.system ?? choices[0]?.systemId;
  useEffect(() => {
    if (search.system !== undefined || system === undefined) return;
    void navigate({
      search: (current) => (current.system === undefined ? { ...current, system } : current),
      replace: true,
      resetScroll: false,
    });
  }, [navigate, search.system, system]);

  const request = system === undefined ? undefined : discoverRequest(search, system);
  const page = useQuery({
    queryKey: [...key, 'page', request],
    queryFn: request ? () => service.page(request) : skipToken,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const queryScope = JSON.stringify([system, search.q, search.achievements]);
  const previous =
    history?.scope === queryScope && history.cursor === search.cursor ? history.previous : [];
  const last = previous.at(-1);
  const moveTo = (cursor: string | null, trail: readonly (string | null)[]) => {
    const scope = firstPage(search);
    void navigate({
      search: cursor ? { ...scope, cursor } : scope,
      state: cursor ? { discoverPages: { scope: queryScope, cursor, previous: trail } } : {},
    });
  };
  const refine = (next: DiscoverSearch) => {
    void navigate({ search: firstPage(next), replace: true, state: {} });
  };

  if (systems.isError && !systems.isFetchNextPageError && choices.length === 0) {
    return <CatalogReadFailure retry={() => void systems.refetch()} />;
  }
  if (!systems.data) return <p>Loading saved catalogs…</p>;
  if (system === undefined && !systems.hasNextPage) {
    return (
      <section className="no-results">
        <h2>No public catalogs saved</h2>
        <p>
          Save every page of a system’s All Games catalog, then import them with{' '}
          <code>raden import-ra-public-catalog</code>.
        </p>
        <Button type="button" variant="secondary" onClick={() => void systems.refetch()}>
          Check for saved catalogs
        </Button>
      </section>
    );
  }

  const result = page.data;
  const nextCursor = result?.nextCursor;
  const stalePage =
    search.cursor &&
    page.error instanceof ApplicationError &&
    page.error.code === 'invalid_library_page';
  return (
    <>
      <search className="catalog-controls" aria-label="Catalog filters">
        <div className="catalog-field">
          <label htmlFor="catalog-system">System</label>
          <NativeSelect
            id="catalog-system"
            value={system ?? ''}
            onChange={(event) => {
              const system = publicId(event.currentTarget.value);
              if (system !== undefined) refine({ ...search, system });
            }}
          >
            {system !== undefined && !choices.some((choice) => choice.systemId === system) && (
              <option value={system}>{result?.catalog.systemName ?? `System ${system}`}</option>
            )}
            {choices.map((choice) => (
              <option value={choice.systemId} key={choice.systemId}>
                {choice.systemName}
              </option>
            ))}
          </NativeSelect>
        </div>
        <div className="catalog-field catalog-search">
          <label htmlFor="catalog-search">Search</label>
          <span className="search-field">
            <Search size={17} aria-hidden="true" />
            <input
              id="catalog-search"
              type="search"
              value={search.q ?? ''}
              placeholder="Game title or RA ID"
              onChange={(event) => refine({ ...search, q: event.currentTarget.value })}
            />
          </span>
        </div>
        <div className="catalog-field">
          <label htmlFor="catalog-achievements">Achievements</label>
          <NativeSelect
            id="catalog-achievements"
            value={search.achievements ?? 'any'}
            onChange={(event) => {
              const value = event.currentTarget.value;
              refine({
                ...firstPage(search, false),
                ...(value === 'published' || value === 'none' ? { achievements: value } : {}),
              });
            }}
          >
            <option value="any">All games</option>
            <option value="published">With achievements</option>
            <option value="none">Without achievements</option>
          </NativeSelect>
        </div>
        {systems.hasNextPage && (
          <Button
            variant="secondary"
            type="button"
            disabled={systems.isFetchingNextPage}
            onClick={() => void systems.fetchNextPage()}
          >
            {systems.isFetchNextPageError ? 'Retry loading systems' : 'Load more systems'}
          </Button>
        )}
      </search>

      {systems.isRefetchError && !systems.isFetchNextPageError && (
        <CatalogReadFailure retry={() => void systems.refetch()} />
      )}
      {page.isError && (
        <CatalogReadFailure
          retry={stalePage ? () => moveTo(null, []) : () => void page.refetch()}
          stale={Boolean(stalePage)}
        />
      )}
      {result && <CatalogResults result={result} />}
      {(result || search.cursor) && !stalePage && (
        <LibraryPageNavigation
          label="Catalog pages"
          first={search.cursor ? () => moveTo(null, []) : undefined}
          prev={last !== undefined ? () => moveTo(last, previous.slice(0, -1)) : undefined}
          next={
            nextCursor ? () => moveTo(nextCursor, [...previous, search.cursor ?? null]) : undefined
          }
        />
      )}
      {!page.isError &&
        (result === null ? (
          <section className="no-results">
            <h2>No catalog saved for this system</h2>
            <p>Choose another system or import this system’s All Games pages with RADen.</p>
          </section>
        ) : result === undefined ? (
          <p>Loading catalog…</p>
        ) : null)}
    </>
  );
}

function firstPage(search: DiscoverSearch, keepAchievements = true): DiscoverSearch {
  return {
    ...(search.system === undefined ? {} : { system: search.system }),
    ...(search.q ? { q: search.q } : {}),
    ...(keepAchievements && search.achievements ? { achievements: search.achievements } : {}),
  };
}

function CatalogResults({ result }: { result: RaPublicCatalogBrowsePage }) {
  const { catalog, matchingGames, games } = result;
  return (
    <section className="catalog-results" aria-labelledby="catalog-result-heading">
      <div className="catalog-results-heading">
        <h2 id="catalog-result-heading">{catalog.systemName}</h2>
        <p role="status">
          {matchingGames.toLocaleString()} of {catalog.gameCount.toLocaleString()} saved games
        </p>
        <p className="catalog-capture">
          Captured <time dateTime={catalog.capturedAt}>{formatDate(catalog.capturedAt)}</time>
        </p>
      </div>
      {games.length > 0 ? (
        <ul className="catalog-game-list">
          {games.map((entry) => (
            <li key={entry.gameId}>
              <Link
                to="/game/$gameId"
                params={{ gameId: String(entry.gameId) }}
                state={{ fromDiscover: true }}
                className="catalog-game-link"
              >
                <span className="catalog-game-title">{entry.title}</span>
                <span className="catalog-game-count">
                  {achievementCount(entry.publishedAchievements)}
                </span>
                <ChevronRight size={17} aria-hidden="true" />
              </Link>
            </li>
          ))}
        </ul>
      ) : (
        <div className="no-results">
          <h3>{catalog.gameCount === 0 ? 'No games in this capture' : 'No matching games'}</h3>
          {catalog.gameCount > 0 && <p>Try a different search or achievement filter.</p>}
        </div>
      )}
    </section>
  );
}

function CatalogReadFailure({ retry, stale = false }: { retry: () => void; stale?: boolean }) {
  return (
    <section className="no-results">
      <p role="alert">
        {stale
          ? 'This page is no longer available. Open the first page to continue.'
          : 'Could not read the saved catalog.'}
      </p>
      <Button type="button" variant="secondary" onClick={retry}>
        {stale ? 'First page' : 'Try again'}
      </Button>
    </section>
  );
}

export function PublicGameScreen() {
  const { client } = useApplication();
  const router = useRouter();
  const returning = useRouterState({
    select: (state) => state.location.state.fromDiscover === true,
  });
  const gameId = publicId(game.useParams().gameId);
  const service = client.publicCatalog;
  const result = useQuery({
    queryKey: [...applicationKeys.publicCatalog(client.id), 'game', gameId],
    queryFn: service && gameId !== undefined ? () => service.game(gameId) : skipToken,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const saved = result.isError ? undefined : result.data;

  return (
    <section className="catalog-surface">
      <div className="catalog-back">
        {returning && router.history.canGoBack() ? (
          <Button type="button" variant="ghost" onClick={() => router.history.back()}>
            <ArrowLeft size={16} /> Back to Discover
          </Button>
        ) : (
          <Link to="/discover" search={{}} className="button secondary">
            <ArrowLeft size={16} /> Browse Discover
          </Link>
        )}
      </div>
      <header className="page-heading">
        <h1 tabIndex={-1}>{saved?.game.title ?? 'Game'}</h1>
      </header>
      {saved ? (
        <dl className="catalog-game-facts">
          <div>
            <dt>System</dt>
            <dd>{saved.system.systemName}</dd>
          </div>
          <div>
            <dt>Published achievements</dt>
            <dd>{saved.game.publishedAchievements.toLocaleString()}</dd>
          </div>
          <div>
            <dt>RetroAchievements game ID</dt>
            <dd>{saved.game.gameId}</dd>
          </div>
          <div>
            <dt>Catalog captured</dt>
            <dd>
              <time dateTime={saved.capturedAt}>{formatDate(saved.capturedAt)}</time>
            </dd>
          </div>
        </dl>
      ) : result.isError ? (
        <CatalogReadFailure retry={() => void result.refetch()} />
      ) : gameId === undefined || !service || saved === null ? (
        <section className="no-results">
          <h2>Game unavailable</h2>
          <p>
            {service
              ? 'This game is absent from the saved public catalogs.'
              : 'Open the RAbbitDen app to read saved game details.'}
          </p>
        </section>
      ) : (
        <p>Loading game…</p>
      )}
    </section>
  );
}

function achievementCount(count: number) {
  return count === 0 ? 'No achievements' : plural(count, 'achievement');
}
