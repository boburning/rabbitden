import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link, useLocation, useRouter } from '@tanstack/react-router';
import { useEffect, useId, useRef, type MouseEvent } from 'react';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type SmartShelvesClient } from '../lib/library-queries';
import { validateLibrarySearch } from '../lib/library-search';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { SmartShelfAuthoring } from './SmartShelfEditor';
import { Button } from './ui/button';

const library = getRouteApi('/library');
type Props = { clientId: string; service: SmartShelvesClient };

export function SmartLibraryShelves(props: Props) {
  const id = useId();
  const shelf = library.useSearch({ select: (search) => search.smartShelf });
  const navigate = library.useNavigate();
  return (
    <div className="smart-shelves">
      <Button
        type="button"
        size="sm"
        variant="secondary"
        aria-expanded={Boolean(shelf)}
        aria-controls={id}
        onClick={() =>
          void navigate({
            search: (current) =>
              validateLibrarySearch({
                ...current,
                smartShelf: shelf ? undefined : 'all',
                smartShelfAfter: undefined,
              }),
            state: ({ smartShelfPages: _pages, smartShelfGameOrigin: _game, ...current }) =>
              current,
            resetScroll: false,
          })
        }
      >
        Smart shelves
      </Button>
      <div id={id} hidden={!shelf}>
        {shelf && <SmartShelfBrowser {...props} shelf={shelf} />}
      </div>
    </div>
  );
}

function SmartShelfBrowser({ clientId, service, shelf }: Props & { shelf: string }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const originLink = useRef<HTMLAnchorElement>(null);
  const id = useId();
  const after = library.useSearch({ select: (search) => search.smartShelfAfter });
  const navigate = library.useNavigate();
  const router = useRouter();
  const history = useLocation({ select: (location) => location.state.smartShelfPages });
  const origin = useLocation({ select: (location) => location.state.smartShelfGameOrigin });
  const pendingOrigin = useRef(origin);
  const previous = history?.shelf === shelf && history.after === after ? history.previous : [];
  const last = previous.at(-1);

  const page = useQuery({
    queryKey: [...applicationKeys.smartShelves(clientId), shelf, after],
    queryFn: async () =>
      shelf === 'all'
        ? { kind: 'list' as const, page: await service.list(after ?? null) }
        : { kind: 'matches' as const, page: await service.matches(shelf, after ?? null) },
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const data = page.isSuccess ? page.data : undefined;
  const next = data?.kind === 'list' ? data.page.nextAfterShelfId : data?.page.nextCursor;
  const stale =
    after && page.error instanceof ApplicationError && page.error.code === 'invalid_library_page';

  useEffect(() => {
    if (origin !== pendingOrigin.current) pendingOrigin.current = undefined;
    if (!pendingOrigin.current || page.isFetching || page.isPending) return;
    pendingOrigin.current = undefined;
    const target = originLink.current ?? heading.current;
    const {
      href,
      state: { smartShelfGameOrigin, ...state },
    } = router.history.location;
    if (smartShelfGameOrigin) {
      router.history.replace(href, state);
      router.history.flush();
    }
    const active = document.activeElement;
    const main = heading.current?.closest('main');
    if (
      active &&
      active !== document.body &&
      active !== main &&
      active !== main?.querySelector('h1')
    )
      return;
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [origin, page.isFetching, page.isPending, router]);

  function moveTo(nextShelf: string, cursor?: string, trail: readonly (string | undefined)[] = []) {
    heading.current?.focus({ preventScroll: true });
    void navigate({
      search: (current) =>
        validateLibrarySearch({ ...current, smartShelf: nextShelf, smartShelfAfter: cursor }),
      state: ({ smartShelfPages: _pages, smartShelfGameOrigin: _game, ...current }) => ({
        ...current,
        ...(cursor && { smartShelfPages: { shelf: nextShelf, after: cursor, previous: trail } }),
      }),
      resetScroll: false,
    });
  }

  function rememberGame(event: MouseEvent<HTMLAnchorElement>, gameId: number) {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    const {
      href,
      state: {
        librarySelectedCopy: _copy,
        libraryGoalReturn: _goal,
        manualShelfGameOrigin: _manual,
        savedLibraryGameOrigin: _saved,
        ...state
      },
    } = router.history.location;
    router.history.replace(href, { ...state, smartShelfGameOrigin: gameId });
    router.history.flush();
  }

  return (
    <section className="smart-shelf-page" aria-labelledby={id}>
      <h2 id={id} ref={heading} tabIndex={-1}>
        {shelf === 'all' ? 'Saved smart shelves' : 'Smart shelf matches'}
      </h2>
      {shelf !== 'all' && (
        <Button type="button" variant="secondary" size="sm" onClick={() => moveTo('all')}>
          All smart shelves
        </Button>
      )}
      {page.isPending && <p role="status">Reading saved smart shelves…</p>}
      {page.isError && (
        <div>
          <p role="alert">
            {stale ? (
              'This shelf’s rules changed. Open the first page to see current matches.'
            ) : (
              <>
                {shelf === 'all'
                  ? 'Couldn’t read smart shelves.'
                  : 'Couldn’t read this smart shelf.'}{' '}
                {errorMessage(page.error)}
              </>
            )}
          </p>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            onClick={() => {
              if (stale) moveTo(shelf);
              else {
                heading.current?.focus({ preventScroll: true });
                void page.refetch();
              }
            }}
          >
            {stale ? 'First page' : 'Try again'}
          </Button>
        </div>
      )}
      {data?.kind === 'matches' && (
        <>
          <h3>{data.page.shelf.name}</h3>
          <p>
            {data.page.shelf.systemId ? `RA system ${data.page.shelf.systemId}` : 'All systems'}
            {data.page.shelf.query && ` · Search for “${data.page.shelf.query}”`}
          </p>
        </>
      )}
      <SmartShelfAuthoring
        key={JSON.stringify([shelf, after])}
        clientId={clientId}
        service={service}
        canCreate={data?.kind === 'list'}
        rule={data?.kind === 'matches' ? data.page.shelf : null}
        onClose={() => heading.current?.focus({ preventScroll: true })}
        onChecked={() => moveTo('all')}
        onSaved={(saved) => moveTo(saved.shelfId)}
      />
      {data?.kind === 'list' &&
        (data.page.shelves.length > 0 ? (
          <ul>
            {data.page.shelves.map((rule) => (
              <li key={rule.shelfId}>
                <Button type="button" variant="link" size="sm" onClick={() => moveTo(rule.shelfId)}>
                  {rule.name}
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          <p>{after ? 'No smart shelves on this page.' : 'No smart shelves saved.'}</p>
        ))}
      {data?.kind === 'matches' && (
        <>
          {data.page.games.length > 0 ? (
            <ul>
              {data.page.games.map((game) => (
                <li key={game.gameId}>
                  <Link
                    className="text-button"
                    to="/game/$gameId"
                    params={{ gameId: String(game.gameId) }}
                    ref={origin === game.gameId ? originLink : undefined}
                    onClick={(event) => rememberGame(event, game.gameId)}
                  >
                    {game.title}
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <p>{after ? 'No matching games on this page.' : 'No Library games match this rule.'}</p>
          )}
        </>
      )}
      {(after || next) && !stale && (
        <LibraryPageNavigation
          label={shelf === 'all' ? 'Smart shelf pages' : 'Smart shelf match pages'}
          first={after ? () => moveTo(shelf) : undefined}
          prev={previous.length > 0 ? () => moveTo(shelf, last, previous.slice(0, -1)) : undefined}
          next={next ? () => moveTo(shelf, next, [...previous, after]) : undefined}
        />
      )}
    </section>
  );
}
