import type { RaPublicCatalogBrowsePage } from '@rabbitden/contracts';
import { skipToken, useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, Link, useRouter, useRouterState } from '@tanstack/react-router';
import { Check, Search, X } from 'lucide-react';
import { useEffect, useRef, type MouseEvent, type ReactNode, type RefObject } from 'react';

import { CachedGameIcon } from '../components/CachedGameIcon';
import { CopyText } from '../components/CopyText';
import { DiscoverCatalogDraw } from '../components/DiscoverCatalogDraw';
import { DiscoverComparison, OpenDiscoverComparison } from '../components/DiscoverComparison';
import { LibraryPageNavigation } from '../components/LibraryPageNavigation';
import { SavedPageImport } from '../components/SavedPageImport';
import { Button } from '../components/ui/button';
import { NativeSelect } from '../components/ui/native-select';
import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import {
  comparisonGameIds,
  defaultDiscoverAchievementFilter,
  discoverRequest,
  maxComparisonGames,
  publicId,
} from '../lib/discover-search';
import type { DiscoverSearch } from '../lib/discover-search';
import { ApplicationError } from '../lib/errors';
import { formatDate, plural } from '../lib/format';
import {
  applicationKeys,
  refreshCopyEvidence,
  type PublicCatalogClient,
} from '../lib/library-queries';

const discover = getRouteApi('/discover');

type CatalogImport = NonNullable<ApplicationClient['importSavedPublicCatalog']>;
type HashPageImport = NonNullable<ApplicationClient['importSavedPublicHashPage']>;

const officialCatalogLinks = [
  ['New Sets & Revisions', 'https://retroachievements.org/claims/completed'],
  ['Most Requested Sets', 'https://retroachievements.org/games/requests'],
  ['All Games', 'https://retroachievements.org/games'],
] as const;

export function DiscoverScreen() {
  const { client, data } = useApplication();
  const heading = useRef<HTMLHeadingElement>(null);
  const { view } = discover.useSearch();
  const previousView = useRef(view);
  useEffect(() => {
    if (previousView.current === 'comparison' && view !== 'comparison') heading.current?.focus();
    previousView.current = view;
  }, [view]);
  if (view === 'comparison') {
    return <DiscoverComparison clientId={client.id} compareGames={client.publicCatalog?.compare} />;
  }
  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <h1 ref={heading} tabIndex={-1}>
          Discover
        </h1>
        <p>Browse the public RetroAchievements catalogs saved on this device.</p>
      </header>
      <details className="catalog-official-links">
        <summary>Browse on RetroAchievements</summary>
        <ul>
          {officialCatalogLinks.map(([title, url]) => (
            <li key={url}>
              <div>
                <strong>{title}</strong>
                <code>{url}</code>
              </div>
              <CopyText value={url} label={`link to ${title}`} />
            </li>
          ))}
        </ul>
      </details>
      {client.publicCatalog && <OpenDiscoverComparison />}
      {client.publicCatalog ? (
        <SavedCatalog
          clientId={client.id}
          service={client.publicCatalog}
          cachedGameIconUrl={data.canScan ? client.cachedGameIconUrl : undefined}
          importCatalog={data.canScan ? client.importSavedPublicCatalog : null}
          importHashPage={data.canScan ? client.importSavedPublicHashPage : null}
          heading={heading}
        />
      ) : (
        <section className="no-results">
          <h2>Open the RAbbitDen app</h2>
          <p>Public catalogs are read from your local workspace in the app.</p>
        </section>
      )}
    </section>
  );
}

function SavedCatalog({
  clientId,
  service,
  cachedGameIconUrl,
  importCatalog,
  importHashPage,
  heading,
}: {
  clientId: string;
  service: PublicCatalogClient;
  cachedGameIconUrl: ApplicationClient['cachedGameIconUrl'];
  importCatalog: CatalogImport | null;
  importHashPage: HashPageImport | null;
  heading: RefObject<HTMLHeadingElement | null>;
}) {
  const cache = useQueryClient();
  const search = discover.useSearch();
  const compared = comparisonGameIds(search.compare) ?? [];
  const navigate = discover.useNavigate();
  const router = useRouter();
  const history = useRouterState({ select: (state) => state.location.state.discoverPages });
  const origin = useRouterState({ select: (state) => state.location.state.discoverGameOrigin });
  const pendingOrigin = useRef(origin);
  const resultHeading = useRef<HTMLHeadingElement>(null);
  const originLink = useRef<HTMLAnchorElement>(null);
  const retryPage = useRef<HTMLButtonElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const achievementField = useRef<HTMLSelectElement>(null);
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
  const cannotReadSystems =
    systems.isError && !systems.isFetchNextPageError && choices.length === 0;
  const waitingForPage =
    !cannotReadSystems && (!systems.data || (request && (page.isPending || page.isFetching)));
  useEffect(() => {
    if (origin !== pendingOrigin.current) pendingOrigin.current = undefined;
    if (!pendingOrigin.current || waitingForPage) return;
    pendingOrigin.current = undefined;

    const active = document.activeElement;
    if (
      active &&
      active !== document.body &&
      active !== heading.current &&
      active !== heading.current?.closest('main')
    )
      return;

    const target =
      page.isError || cannotReadSystems
        ? retryPage.current
        : (originLink.current ?? resultHeading.current);
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [cannotReadSystems, heading, origin, page.isError, waitingForPage]);
  const achievementFilter = search.achievements ?? defaultDiscoverAchievementFilter;
  const searchRefinement = search.q?.trim();
  const achievementRefinement =
    achievementFilter === 'any'
      ? 'All games'
      : achievementFilter === 'none'
        ? 'Without achievements'
        : null;
  const queryScope = JSON.stringify([system, search.q, achievementFilter]);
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

  function toggleComparison(gameId: number) {
    void navigate({
      search: (current) => {
        if ((current.system ?? system) !== system) return current;
        const ids = comparisonGameIds(current.compare) ?? [];
        const included = ids.includes(gameId);
        if (!included && ids.length >= maxComparisonGames) return current;
        const next = included ? ids.filter((id) => id !== gameId) : [...ids, gameId];
        return { ...current, compare: next.length ? next.join(',') : undefined };
      },
      replace: true,
      resetScroll: false,
      state: true,
    });
  }

  function rememberOrigin(event: MouseEvent<HTMLAnchorElement>, gameId: number) {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    const { href, state } = router.history.location;
    router.history.replace(href, { ...state, discoverGameOrigin: gameId });
    // Update the Discover history entry before the link pushes Game.
    router.history.flush();
  }

  function focusBeforeRetry() {
    if (document.activeElement === retryPage.current)
      heading.current?.focus({ preventScroll: true });
  }

  const importForms = (
    <>
      {importCatalog && (
        <SavedPageImport
          clientId={clientId}
          importPage={importCatalog}
          summary="Import a saved catalog"
          instructions="Select every saved All Games HTML page for one RetroAchievements system."
          captureLabel="Capture date and time (UTC)"
          action="Choose pages and import"
          waiting="Waiting for selection or checking the saved pages…"
          report={(receipt) =>
            `${receipt.updated ? 'Imported' : 'Already saved'} ${plural(receipt.gameCount, 'game')} for ${receipt.systemName}.`
          }
          onImported={async ({ systemId }) => {
            // A first read may still hold the catalog that preceded this import.
            await cache.cancelQueries({ queryKey: key });
            if (router.state.location.pathname === '/discover') {
              await navigate({ search: { system: systemId }, replace: true, state: {} });
            }
            await cache.invalidateQueries({ queryKey: key });
          }}
        />
      )}
      {importHashPage && (
        <SavedPageImport
          clientId={clientId}
          importPage={importHashPage}
          summary="Import saved supported hashes"
          instructions="Select the complete Supported Game Hashes HTML page saved while signed out."
          captureLabel="Hash page capture date and time (UTC)"
          action="Choose hash page and import"
          waiting="Waiting for selection or checking the saved hash page…"
          report={(receipt) =>
            receipt.updated
              ? `Imported supported hashes for RA game ${receipt.pageGameId}.`
              : `Supported hashes for RA game ${receipt.pageGameId} are already saved.`
          }
          onImported={async () => {
            await Promise.all([
              cache.cancelQueries({ queryKey: applicationKeys.raChecks(clientId) }),
              cache.cancelQueries({ queryKey: applicationKeys.library(clientId) }),
            ]);
            await refreshCopyEvidence(cache, clientId);
          }}
        />
      )}
    </>
  );

  if (cannotReadSystems) {
    return (
      <>
        {importForms}
        <CatalogReadFailure
          buttonRef={retryPage}
          retry={() => {
            focusBeforeRetry();
            void systems.refetch();
          }}
        />
      </>
    );
  }
  if (!systems.data) {
    return (
      <>
        {importForms}
        <p>Loading saved catalogs…</p>
      </>
    );
  }
  if (system === undefined && !systems.hasNextPage) {
    return (
      <>
        {importForms}
        <section className="no-results">
          <h2 ref={resultHeading} tabIndex={-1}>
            No All Games catalogs saved
          </h2>
          {!importCatalog && (
            <p>
              Save every page of a system’s All Games catalog, then import them with{' '}
              <code>raden import-ra-public-catalog</code>.
            </p>
          )}
          <Button type="button" variant="secondary" onClick={() => void systems.refetch()}>
            Check for saved catalogs
          </Button>
        </section>
      </>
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
      {importForms}
      <search className="catalog-controls" aria-label="Catalog filters">
        <div className="catalog-field">
          <label htmlFor="catalog-system">System</label>
          <NativeSelect
            id="catalog-system"
            value={system ?? ''}
            onChange={(event) => {
              const system = publicId(event.currentTarget.value);
              if (system !== undefined) refine({ ...search, system, compare: undefined });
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
              ref={searchField}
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
            ref={achievementField}
            value={achievementFilter}
            onChange={(event) => {
              const value = event.currentTarget.value;
              refine({
                ...firstPage(search, false),
                ...(value === 'any' || value === 'none' ? { achievements: value } : {}),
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
      {(searchRefinement || achievementRefinement) && (
        <ul className="catalog-refinements" aria-label="Catalog refinements">
          {searchRefinement && (
            <li>
              <Button
                variant="secondary"
                type="button"
                aria-label={`Clear search for ${searchRefinement}`}
                onClick={() => {
                  searchField.current?.focus();
                  refine({ ...search, q: '' });
                }}
              >
                <span>{searchRefinement}</span>
                <X size={16} aria-hidden="true" />
              </Button>
            </li>
          )}
          {achievementRefinement && (
            <li>
              <Button
                variant="secondary"
                type="button"
                aria-label={`Reset ${achievementRefinement} to With achievements`}
                onClick={() => {
                  achievementField.current?.focus();
                  refine(firstPage(search, false));
                }}
              >
                <span>{achievementRefinement}</span>
                <X size={16} aria-hidden="true" />
              </Button>
            </li>
          )}
        </ul>
      )}

      {compared.length > 0 && (
        <Link
          className="text-button"
          to="/discover"
          search={{ ...search, view: 'comparison' }}
          state={(current) => ({ ...current, discoverComparisonReturn: undefined })}
        >
          Compare {plural(compared.length, 'saved game')}
        </Link>
      )}
      {compared.length === maxComparisonGames && <p>Remove a game before adding another.</p>}
      {systems.isRefetchError && !systems.isFetchNextPageError && (
        <CatalogReadFailure retry={() => void systems.refetch()} />
      )}
      {page.isError && (
        <CatalogReadFailure
          retry={() => {
            focusBeforeRetry();
            if (stalePage) moveTo(null, []);
            else void page.refetch();
          }}
          stale={Boolean(stalePage)}
          buttonRef={retryPage}
        />
      )}
      {result && (
        <CatalogResults
          result={result}
          cachedGameIconUrl={cachedGameIconUrl}
          heading={resultHeading}
          origin={origin}
          originLink={originLink}
          onOpen={rememberOrigin}
          compared={compared}
          onCompare={toggleComparison}
          randomAction={
            request && (
              <DiscoverCatalogDraw
                key={JSON.stringify([
                  request,
                  result.catalog.captureSha256,
                  result.catalog.capturedAt,
                ])}
                result={result}
                request={request}
                drawGame={service.draw}
                canRead={!waitingForPage && !page.isError}
                onRefresh={() => {
                  heading.current?.focus({ preventScroll: true });
                  if (search.cursor) moveTo(null, []);
                  else void page.refetch();
                }}
                onOpen={rememberOrigin}
              />
            )
          }
        />
      )}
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
            <h2 ref={resultHeading} tabIndex={-1}>
              No catalog saved for this system
            </h2>
            <p>
              {importCatalog
                ? 'Choose another system or import its saved All Games pages.'
                : 'Choose another system or import this system’s All Games pages with RADen.'}
            </p>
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
    ...(search.compare ? { compare: search.compare } : {}),
  };
}

function CatalogResults({
  result,
  cachedGameIconUrl,
  heading,
  origin,
  originLink,
  onOpen,
  randomAction,
  compared,
  onCompare,
}: {
  result: RaPublicCatalogBrowsePage;
  cachedGameIconUrl: ApplicationClient['cachedGameIconUrl'];
  heading: RefObject<HTMLHeadingElement | null>;
  origin: number | undefined;
  originLink: RefObject<HTMLAnchorElement | null>;
  onOpen: (event: MouseEvent<HTMLAnchorElement>, gameId: number) => void;
  randomAction: ReactNode;
  compared: number[];
  onCompare: (gameId: number) => void;
}) {
  const { catalog, matchingGames, games } = result;
  return (
    <section className="catalog-results" aria-labelledby="catalog-result-heading">
      <div className="catalog-results-heading">
        <h2 id="catalog-result-heading" ref={heading} tabIndex={-1}>
          {catalog.systemName}
        </h2>
        <p role="status">
          {matchingGames.toLocaleString()} of {catalog.gameCount.toLocaleString()} saved games
        </p>
        <p className="catalog-capture">
          Captured <time dateTime={catalog.capturedAt}>{formatDate(catalog.capturedAt)}</time>
        </p>
      </div>
      {randomAction}
      {games.length > 0 ? (
        <ul className="catalog-game-list">
          {games.map((entry) => {
            const selected = compared.includes(entry.gameId);
            const icon = entry.gameIconPath
              ? cachedGameIconUrl?.(catalog.systemId, entry.gameId, entry.gameIconPath)
              : undefined;
            return (
              <li key={entry.gameId}>
                <div className="catalog-game-row">
                  <Link
                    ref={origin === entry.gameId ? originLink : undefined}
                    className="catalog-game-title"
                    to="/game/$gameId"
                    params={{ gameId: String(entry.gameId) }}
                    onClick={(event) => onOpen(event, entry.gameId)}
                  >
                    <CachedGameIcon key={icon} src={icon} />
                    <span>{entry.title}</span>
                  </Link>
                  <span className="catalog-game-count">
                    {achievementCount(entry.publishedAchievements)}
                  </span>
                  <span className="catalog-game-id">RA {entry.gameId}</span>
                </div>
                <Button
                  className="catalog-game-compare"
                  type="button"
                  size="sm"
                  variant="secondary"
                  aria-label={`Compare ${entry.title}`}
                  aria-pressed={selected}
                  disabled={compared.length >= maxComparisonGames && !selected}
                  onClick={() => onCompare(entry.gameId)}
                >
                  {selected && <Check size={16} aria-hidden="true" />}
                  Compare
                </Button>
              </li>
            );
          })}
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

function CatalogReadFailure({
  retry,
  stale = false,
  buttonRef,
}: {
  retry: () => void;
  stale?: boolean;
  buttonRef?: RefObject<HTMLButtonElement | null>;
}) {
  return (
    <section className="no-results">
      <p role="alert">
        {stale
          ? 'This page is no longer available. Open the first page to continue.'
          : 'Could not read the saved catalog.'}
      </p>
      <Button ref={buttonRef} type="button" variant="secondary" onClick={retry}>
        {stale ? 'First page' : 'Try again'}
      </Button>
    </section>
  );
}

function achievementCount(count: number) {
  return count === 0 ? 'No achievements' : plural(count, 'achievement');
}
