import { skipToken, useQuery } from '@tanstack/react-query';
import { getRouteApi, Link, useLocation } from '@tanstack/react-router';
import { useEffect, useRef, useState, type FormEvent } from 'react';

import { Button } from '@/components/ui/button';

import { comparisonGameIds, comparisonLink, readComparisonLink } from '../lib/discover-search';
import { formatDate, plural } from '../lib/format';
import { applicationKeys, type PublicCatalogClient } from '../lib/library-queries';
import { CopyText } from './CopyText';

const discover = getRouteApi('/discover');

export function OpenDiscoverComparison() {
  const navigate = discover.useNavigate();
  const search = discover.useSearch();
  const [invalid, setInvalid] = useState(false);

  function open(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const value = new FormData(event.currentTarget).get('comparison-link');
    const route = typeof value === 'string' ? readComparisonLink(value) : null;
    setInvalid(route === null);
    if (route) {
      void navigate({
        search: (current) => (current.system === route.system ? { ...current, ...route } : route),
        state: (current) => ({
          ...current,
          discoverComparisonReturn: { search, pages: current.discoverPages },
        }),
      });
    }
  }

  return (
    <details className="catalog-comparison-link">
      <summary>Open comparison link</summary>
      <form onSubmit={open}>
        <label htmlFor="comparison-link">Comparison link</label>
        <input
          id="comparison-link"
          name="comparison-link"
          type="text"
          required
          autoComplete="off"
          aria-invalid={invalid || undefined}
          aria-describedby={invalid ? 'invalid-comparison-link' : undefined}
          onChange={() => setInvalid(false)}
        />
        {invalid && (
          <p id="invalid-comparison-link" role="alert">
            Enter a comparison link copied from Discover.
          </p>
        )}
        <Button type="submit" variant="secondary">
          Open comparison
        </Button>
      </form>
    </details>
  );
}

export function DiscoverComparison({
  clientId,
  compareGames,
}: {
  clientId: string;
  compareGames: PublicCatalogClient['compare'] | undefined;
}) {
  const search = discover.useSearch();
  const navigate = discover.useNavigate();
  const origin = useLocation({ select: (location) => location.state.discoverComparisonReturn });
  const heading = useRef<HTMLHeadingElement>(null);
  const ids = comparisonGameIds(search.compare);
  const system = search.system;
  const canRead = compareGames && system !== undefined && ids !== null;
  const result = useQuery({
    queryKey: [...applicationKeys.publicCatalog(clientId), 'comparison', system, ids],
    queryFn: canRead ? () => compareGames(system, ids) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });

  useEffect(() => {
    heading.current?.focus();
  }, []);

  function remove(gameId: number) {
    heading.current?.focus();
    void navigate({
      search: (current) => ({
        ...current,
        compare:
          comparisonGameIds(current.compare)
            ?.filter((id) => id !== gameId)
            .join(',') || undefined,
      }),
      replace: true,
      state: true,
      resetScroll: false,
    });
  }

  const comparison = result.data;
  const link = system !== undefined && ids ? comparisonLink(system, ids) : null;
  return (
    <section className="catalog-surface">
      <header className="page-heading">
        <h1 ref={heading} tabIndex={-1}>
          Compare saved games
        </h1>
        <Link
          to="/discover"
          className="text-button"
          search={origin?.search ?? { ...search, view: undefined }}
          state={(current) => ({
            ...current,
            discoverPages: origin ? origin.pages : current.discoverPages,
            discoverComparisonReturn: undefined,
          })}
        >
          Back to Discover
        </Link>
      </header>
      {link && (
        <div className="catalog-share-link">
          <code>{link}</code>
          <CopyText key={link} value={link} label="comparison link" />
        </div>
      )}
      {!compareGames ? (
        <p>Open the RAbbitDen app to compare games in a saved catalog.</p>
      ) : !canRead ? (
        <p>Choose games in Discover or open a comparison link.</p>
      ) : result.isError ? (
        <div>
          <p role="alert">Could not read this saved comparison.</p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              heading.current?.focus();
              void result.refetch();
            }}
          >
            Retry comparison
          </Button>
        </div>
      ) : comparison === null ? (
        <p>No catalog is saved for RetroAchievements system {system}.</p>
      ) : comparison === undefined ? (
        <p role="status">Reading the saved comparison…</p>
      ) : (
        <section className="catalog-comparison" aria-labelledby="comparison-achievements">
          <h2 id="comparison-achievements">Published achievements</h2>
          <p>
            {comparison.catalog.systemName} catalog captured{' '}
            <time dateTime={comparison.catalog.capturedAt}>
              {formatDate(comparison.catalog.capturedAt)}
            </time>
          </p>
          <ul className="catalog-game-list">
            {comparison.selections.map(({ gameId, game }) => (
              <li key={gameId} className="catalog-comparison-row">
                <div>
                  {game ? (
                    <>
                      <Link to="/game/$gameId" params={{ gameId: String(gameId) }}>
                        {game.title}
                      </Link>
                      <span className="catalog-game-id">RA {gameId}</span>
                    </>
                  ) : (
                    <strong>RA {gameId}</strong>
                  )}
                  <p>
                    {game
                      ? plural(game.publishedAchievements, 'achievement')
                      : 'Unavailable in this saved catalog.'}
                  </p>
                </div>
                <Button
                  type="button"
                  variant="secondary"
                  aria-label={`Remove ${game?.title ?? `RA ${gameId}`} from comparison`}
                  onClick={() => remove(gameId)}
                >
                  Remove
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </section>
  );
}
