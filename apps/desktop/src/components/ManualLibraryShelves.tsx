import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, Link, useLocation, useRouter } from '@tanstack/react-router';
import { useEffect, useId, useLayoutEffect, useRef, type MouseEvent } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';
import { validateLibrarySearch } from '../lib/library-search';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { ManualShelfChecklistSource } from './ManualShelfChecklistSource';

const library = getRouteApi('/library');

type Props = {
  clientId: string;
  service: ManualShelvesClient;
};
type ShelfPage = Awaited<ReturnType<ManualShelvesClient['list']>>;

export function ManualLibraryShelves(props: Props) {
  const id = useId();
  const shelf = library.useSearch({ select: (search) => search.manualShelf });
  const navigate = library.useNavigate();

  return (
    <div className="manual-shelves">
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
                manualShelf: shelf ? undefined : 'all',
                shelfListAfter: undefined,
              }),
            state: ({
              manualShelfListPages: _list,
              manualShelfGamePages: _games,
              manualShelfGameOrigin: _origin,
              ...current
            }) => current,
            resetScroll: false,
          })
        }
      >
        Manual shelves
      </Button>
      <div id={id} hidden={!shelf}>
        {shelf && <ShelfBrowser {...props} shelf={shelf} />}
      </div>
    </div>
  );
}

function ShelfBrowser({ clientId, service, shelf }: Props & { shelf: string }) {
  const router = useRouter();
  const navigate = library.useNavigate();
  const headingId = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const restoreButton = useRef<HTMLButtonElement>(null);
  const origin = useLocation({ select: (location) => location.state.manualShelfGameOrigin });
  const initialOrigin = useRef(origin);
  const pendingOrigin = useRef(origin !== undefined);
  const originLink = useRef<HTMLAnchorElement>(null);
  const { shelfListAfter, shelfGamesAfter } = library.useSearch();
  const archived = shelf === 'archived';
  const listOpen = shelf === 'all' || archived;
  const historyKey = listOpen ? 'manualShelfListPages' : 'manualShelfGamePages';
  const history = useLocation({ select: (location) => location.state[historyKey] });
  const cursor = listOpen ? shelfListAfter : shelfGamesAfter;
  const previous = history?.shelf === shelf && history.after === cursor ? history.previous : [];
  const key = applicationKeys.manualShelves(clientId);
  const queryClient = useQueryClient();
  const restoreKey = [...key, 'restore'] as const;
  const restoring = useIsMutating({ mutationKey: restoreKey, exact: true }) > 0;
  const restore = useMutation({
    mutationKey: restoreKey,
    mutationFn: service.restore,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async (_changed, shelfId) => {
      if (document.activeElement === restoreButton.current) heading.current?.focus();
      const reads = { queryKey: key };
      await queryClient.cancelQueries(reads);
      queryClient.setQueriesData<ShelfPage>({ queryKey: [...key, 'list', true] }, (page) =>
        page ? { ...page, shelves: page.shelves.filter((item) => item.shelfId !== shelfId) } : page,
      );
      void queryClient.invalidateQueries(reads);
    },
  });
  const list = useQuery({
    queryKey: [...key, 'list', archived, shelfListAfter],
    queryFn: () => service.list(shelfListAfter ?? null, archived),
    enabled: listOpen,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const members = useQuery({
    queryKey: [...key, shelf, shelfGamesAfter],
    queryFn: () => service.games(shelf, shelfGamesAfter ?? null),
    enabled: !listOpen,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const result = listOpen ? list : members;
  const shelves = listOpen && (archived || list.isSuccess) ? list.data?.shelves : undefined;
  const games = !listOpen && members.isSuccess ? members.data.games : undefined;
  const next = listOpen ? list.data?.nextAfterShelfId : members.data?.nextAfterPosition;
  const unavailable =
    !listOpen &&
    result.error instanceof ApplicationError &&
    result.error.code === 'invalid_ra_library_shelf';

  useLayoutEffect(() => {
    if (!pendingOrigin.current) return;
    const {
      href,
      state: { manualShelfGameOrigin, ...state },
    } = router.history.location;
    if (manualShelfGameOrigin) {
      router.history.replace(href, state);
      router.history.flush();
    }
  }, [router]);

  useEffect(() => {
    if (!pendingOrigin.current || result.isPending || result.isFetching) return;
    pendingOrigin.current = false;
    const active = document.activeElement;
    if (active === document.body || active?.matches('main, h1[tabindex="-1"]')) {
      (originLink.current ?? heading.current)?.focus();
    }
  }, [result.isFetching, result.isPending]);

  function openShelf(selected: string) {
    heading.current?.focus();
    restore.reset();
    const switchArchive = archived !== (selected === 'archived');
    void navigate({
      search: (current) =>
        validateLibrarySearch({
          ...current,
          manualShelf: selected,
          shelfGamesAfter: undefined,
          shelfListAfter: switchArchive ? undefined : current.shelfListAfter,
        }),
      state: ({
        manualShelfListPages,
        manualShelfGamePages: _pages,
        manualShelfGameOrigin: _origin,
        ...current
      }) => ({
        ...current,
        ...(!switchArchive && manualShelfListPages && { manualShelfListPages }),
      }),
      resetScroll: false,
    });
  }

  function changePage(after: string | undefined, prior: readonly (string | undefined)[]) {
    void navigate({
      search: (current) =>
        validateLibrarySearch({
          ...current,
          ...(listOpen ? { shelfListAfter: after } : { shelfGamesAfter: after }),
        }),
      state: ({ [historyKey]: _page, manualShelfGameOrigin: _origin, ...current }) =>
        after ? { ...current, [historyKey]: { shelf, after, previous: prior } } : current,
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
    ) {
      return;
    }
    const {
      href,
      state: { librarySelectedCopy: _copy, savedLibraryGameOrigin: _game, ...state },
    } = router.history.location;
    router.history.replace(href, { ...state, manualShelfGameOrigin: gameId });
    router.history.flush();
  }

  return (
    <section className="manual-shelf-page" aria-labelledby={headingId}>
      <h2 id={headingId} ref={heading} tabIndex={-1}>
        {games ? members.data?.shelf.name : archived ? 'Archived shelves' : 'Manual shelves'}
      </h2>
      {shelf === 'all' ? (
        <Button type="button" size="sm" variant="secondary" onClick={() => openShelf('archived')}>
          Archived shelves
        </Button>
      ) : (
        <Button type="button" size="sm" variant="secondary" onClick={() => openShelf('all')}>
          {archived ? 'Active shelves' : 'All shelves'}
        </Button>
      )}
      {archived && restore.isError && <p role="alert">{errorMessage(restore.error)}</p>}
      {archived && restore.isSuccess && (
        <div className="manual-shelf-restore-result">
          <p role="status">{restore.data ? 'Shelf restored.' : 'Shelf is already active.'}</p>
          <Button
            type="button"
            size="sm"
            variant="link"
            onClick={() => openShelf(restore.variables)}
          >
            Open restored shelf
          </Button>
        </div>
      )}
      {games && (
        <ManualShelfChecklistSource
          key={shelf}
          clientId={clientId}
          shelfId={shelf}
          read={service.checklistSource}
        />
      )}
      {result.isPending && <p role="status">Opening {listOpen ? 'shelves' : 'shelf'}…</p>}
      {result.isError && (
        <>
          <p role="alert">
            {unavailable
              ? 'This active shelf is unavailable.'
              : archived && list.data
                ? `Couldn’t refresh the archive. Showing the last loaded shelves. ${errorMessage(result.error)}`
                : errorMessage(result.error)}
          </p>
          {!unavailable && (
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() => {
                heading.current?.focus();
                void result.refetch();
              }}
              disabled={result.isFetching}
              focusableWhenDisabled
            >
              Retry {listOpen ? 'shelves' : 'shelf'}
            </Button>
          )}
        </>
      )}
      {shelves?.length === 0 && (
        <p>
          {cursor
            ? 'No more shelves on this page.'
            : archived
              ? 'No archived shelves.'
              : 'No saved manual shelves.'}
        </p>
      )}
      {games?.length === 0 && (
        <p>{cursor ? 'No more games on this page.' : 'This shelf has no games.'}</p>
      )}
      {shelves && shelves.length > 0 && (
        <ul>
          {shelves.map((item) => (
            <li key={item.shelfId}>
              {archived ? (
                <div className="manual-shelf-archive-row">
                  <bdi>{item.name}</bdi>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    aria-label={
                      restore.isPending && restore.variables === item.shelfId
                        ? `Restoring ${item.name}`
                        : `Restore ${item.name}`
                    }
                    disabled={restoring}
                    focusableWhenDisabled
                    onClick={(event) => {
                      if (queryClient.isMutating({ mutationKey: restoreKey, exact: true })) return;
                      restoreButton.current = event.currentTarget;
                      restore.mutate(item.shelfId);
                    }}
                  >
                    {restore.isPending && restore.variables === item.shelfId
                      ? 'Restoring…'
                      : 'Restore'}
                  </Button>
                </div>
              ) : (
                <Button type="button" variant="link" onClick={() => openShelf(item.shelfId)}>
                  {item.name}
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      {games && games.length > 0 && (
        <ul>
          {games.map((game) => (
            <li key={game.gameId}>
              <Link
                to="/game/$gameId"
                params={{ gameId: String(game.gameId) }}
                ref={game.gameId === initialOrigin.current ? originLink : undefined}
                onClick={(event) => rememberGame(event, game.gameId)}
              >
                {game.title}
              </Link>
              {!game.inLibrary && <span className="manual-shelf-state">Removed from Library</span>}
            </li>
          ))}
        </ul>
      )}
      {!unavailable && (cursor || next) && (
        <LibraryPageNavigation
          label={archived ? 'Archived shelf pages' : listOpen ? 'Shelf pages' : 'Shelf game pages'}
          first={cursor ? () => changePage(undefined, []) : undefined}
          prev={
            previous.length > 0
              ? () => changePage(previous.at(-1), previous.slice(0, -1))
              : undefined
          }
          next={
            result.isSuccess && next ? () => changePage(next, [...previous, cursor]) : undefined
          }
        />
      )}
    </section>
  );
}
