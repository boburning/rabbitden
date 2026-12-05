import type { RaPublicCatalogBrowsePage } from '@rabbitden/contracts';
import {
  skipToken,
  useInfiniteQuery,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { getRouteApi, useRouter, useRouterState } from '@tanstack/react-router';
import { Search } from 'lucide-react';
import { useEffect, useId, useState } from 'react';

import { LibraryPageNavigation } from '../components/LibraryPageNavigation';
import { Button } from '../components/ui/button';
import { Input } from '../components/ui/input';
import { NativeSelect } from '../components/ui/native-select';
import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { discoverRequest, publicId } from '../lib/discover-search';
import type { DiscoverSearch } from '../lib/discover-search';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate, plural } from '../lib/format';
import { applicationKeys, refreshCopyEvidence } from '../lib/library-queries';

const discover = getRouteApi('/discover');

type CatalogService = NonNullable<ApplicationClient['publicCatalog']>;
type CatalogImport = NonNullable<ApplicationClient['importSavedPublicCatalog']>;
type HashPageImport = NonNullable<ApplicationClient['importSavedPublicHashPage']>;

export function DiscoverScreen() {
  const { client, data } = useApplication();
  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <h1 tabIndex={-1}>Discover</h1>
        <p>Browse the public RetroAchievements catalogs saved on this device.</p>
      </header>
      {client.publicCatalog ? (
        <SavedCatalog
          clientId={client.id}
          service={client.publicCatalog}
          importCatalog={data.canScan ? client.importSavedPublicCatalog : null}
          importHashPage={data.canScan ? client.importSavedPublicHashPage : null}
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
  importCatalog,
  importHashPage,
}: {
  clientId: string;
  service: CatalogService;
  importCatalog: CatalogImport | null;
  importHashPage: HashPageImport | null;
}) {
  const cache = useQueryClient();
  const search = discover.useSearch();
  const navigate = discover.useNavigate();
  const router = useRouter();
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
          instructions="Select the complete Supported Game Hashes HTML page for one RetroAchievements game."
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

  if (systems.isError && !systems.isFetchNextPageError && choices.length === 0) {
    return (
      <>
        {importForms}
        <CatalogReadFailure retry={() => void systems.refetch()} />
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
          <h2>No All Games catalogs saved</h2>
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

function SavedPageImport<Receipt>({
  clientId,
  importPage,
  onImported,
  summary,
  instructions,
  captureLabel,
  action,
  waiting,
  report,
}: {
  clientId: string;
  importPage: (capturedAt: string) => Promise<Receipt | null>;
  onImported: (result: Receipt) => Promise<void>;
  summary: string;
  instructions: string;
  captureLabel: string;
  action: string;
  waiting: string;
  report: (result: Receipt) => string;
}) {
  const timeLabel = useId();
  const cache = useQueryClient();
  const [time, setTime] = useState('');
  const mutationKey = ['import-public-capture', clientId] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const ingest = useMutation({
    mutationKey,
    mutationFn: (capturedAt: string) => importPage(capturedAt),
    networkMode: 'always',
    retry: false,
    onSuccess: async (receipt) => {
      if (receipt !== null) await onImported(receipt);
    },
  });

  return (
    <details className="catalog-import">
      <summary>{summary}</summary>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!time || cache.isMutating({ mutationKey, exact: true })) return;
          ingest.mutate(time.length === 16 ? `${time}:00Z` : `${time}Z`);
        }}
      >
        <p>{instructions}</p>
        <div className="catalog-field">
          <label htmlFor={timeLabel}>{captureLabel}</label>
          <Input
            id={timeLabel}
            type="datetime-local"
            value={time}
            required
            onChange={(event) => setTime(event.currentTarget.value)}
          />
        </div>
        <Button type="submit" variant="secondary" disabled={pending} focusableWhenDisabled>
          {action}
        </Button>
        <div role="status">
          {ingest.isPending && <p>{waiting}</p>}
          {!ingest.isPending && ingest.data != null && <p>{report(ingest.data)}</p>}
        </div>
        {!ingest.isPending && ingest.error && (
          <p className="recovery-error" role="alert">
            {errorMessage(ingest.error)}
          </p>
        )}
      </form>
    </details>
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
              <div className="catalog-game-row">
                <span className="catalog-game-title">{entry.title}</span>
                <span className="catalog-game-count">
                  {achievementCount(entry.publishedAchievements)}
                </span>
                <span className="catalog-game-id">RA {entry.gameId}</span>
              </div>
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

function achievementCount(count: number) {
  return count === 0 ? 'No achievements' : plural(count, 'achievement');
}
