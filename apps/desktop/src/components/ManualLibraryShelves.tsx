import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, Link, useLocation, useRouter } from '@tanstack/react-router';
import { useEffect, useId, useLayoutEffect, useRef, useState, type MouseEvent } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  type ManualShelvesClient,
  type ShelfChecklistExportClient,
  type ShelfChecklistRevisionClient,
} from '../lib/library-queries';
import { validateLibrarySearch } from '../lib/library-search';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { ManualShelfChecklistSource } from './ManualShelfChecklistSource';
import { ManualShelfCreate } from './ManualShelfCreate';
import { ManualShelfNotes } from './ManualShelfNotes';
import { ManualShelfRename } from './ManualShelfRename';

const library = getRouteApi('/library');

type Props = {
  clientId: string;
  service: ManualShelvesClient;
  revisions: ShelfChecklistRevisionClient | null;
  exportReference?: ShelfChecklistExportClient | undefined;
};
type ShelfPage = Awaited<ReturnType<ManualShelvesClient['list']>>;
type ShelfGamePage = Awaited<ReturnType<ManualShelvesClient['games']>>;

type MoveDirection = Parameters<ManualShelvesClient['moveGame']>[2];
type GameEdit = { shelfId: string; gameId: number } & (
  | { action: 'remove' | MoveDirection }
  | { action: 'undo'; removalId: string }
);
type GameEditResult =
  | { action: 'remove'; removalId: string | null }
  | { action: 'undo'; restored: boolean }
  | { action: MoveDirection; state: Awaited<ReturnType<ManualShelvesClient['moveGame']>> };

const gameActions = [
  { action: 'earlier', label: 'Move earlier', pending: 'Moving earlier…' },
  { action: 'later', label: 'Move later', pending: 'Moving later…' },
  { action: 'remove', label: 'Remove from shelf', pending: 'Removing…' },
] as const;

function gameEditReceipt(result: GameEditResult) {
  if (result.action === 'remove') {
    return result.removalId ? 'Game removed from this shelf.' : 'Game is already off this shelf.';
  }
  if (result.action === 'undo') {
    return result.restored
      ? 'Game restored to this shelf.'
      : 'This removal is no longer available to undo.';
  }
  if (result.state === 'game_missing') return 'This game is no longer on this shelf.';
  if (result.state === 'moved') {
    return result.action === 'earlier' ? 'Game moved earlier.' : 'Game moved later.';
  }
  return result.action === 'earlier'
    ? 'This game is already first on the shelf.'
    : 'This game is already last on the shelf.';
}

function invalidShelf(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_library_shelf';
}

function restoreGameFocus(shelfId: string, gameId?: number) {
  const focused = document.activeElement;
  const shelf = focused?.closest<HTMLElement>('[data-manual-shelf-id]');
  const row = focused?.closest<HTMLElement>('[data-manual-shelf-game]');
  if (
    shelf?.dataset.manualShelfId === shelfId &&
    (gameId === undefined
      ? focused?.closest('[data-shelf-detail-control]')
      : row?.dataset.manualShelfGame === String(gameId))
  ) {
    shelf.querySelector<HTMLHeadingElement>('h2')?.focus();
  }
}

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

function ShelfBrowser({
  clientId,
  service,
  revisions,
  exportReference,
  shelf,
}: Props & { shelf: string }) {
  const router = useRouter();
  const navigate = library.useNavigate();
  const headingId = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const archiveButton = useRef<HTMLButtonElement>(null);
  const undoButton = useRef<HTMLButtonElement>(null);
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
  const [editingShelf, setEditingShelf] = useState<string>();
  const editingGames = editingShelf === shelf;
  const gameEditKey = [...key, 'edit-games'] as const;
  const editingMember = useIsMutating({ mutationKey: gameEditKey, exact: true }) > 0;
  const editGame = useMutation({
    mutationKey: gameEditKey,
    mutationFn: async (edit: GameEdit): Promise<GameEditResult> => {
      const { shelfId, gameId, action } = edit;
      switch (action) {
        case 'undo':
          return {
            action,
            restored: await service.undoRemoveGame(shelfId, gameId, edit.removalId),
          };
        case 'remove':
          return { action, removalId: await service.removeGame(shelfId, gameId) };
        case 'earlier':
        case 'later':
          return { action, state: await service.moveGame(shelfId, gameId, action) };
      }
    },
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async (outcome, { shelfId, gameId }) => {
      const reads = { queryKey: [...key, 'games', shelfId] };
      await queryClient.cancelQueries(reads);
      restoreGameFocus(shelfId, gameId);
      if (
        outcome.action === 'undo' &&
        undoButton.current &&
        document.activeElement === undoButton.current
      ) {
        heading.current?.focus();
      }
      if (
        outcome.action === 'undo' ||
        (outcome.action !== 'remove' && outcome.state !== 'game_missing')
      ) {
        // Reordering or restoring a game can change which entries appear on each page.
        await queryClient.invalidateQueries(reads, { cancelRefetch: false });
        return;
      }
      queryClient.setQueriesData<ShelfGamePage>(reads, (page) =>
        page ? { ...page, games: page.games.filter((game) => game.gameId !== gameId) } : page,
      );
      void queryClient.invalidateQueries(reads, { cancelRefetch: false });
    },
    onError: (error, { shelfId }) => {
      if (invalidShelf(error)) {
        restoreGameFocus(shelfId);
        void queryClient.resetQueries({ queryKey: [...key, 'games', shelfId] });
      }
    },
  });
  const currentEdit = editGame.variables;
  const gameEditHere = !listOpen && currentEdit?.shelfId === shelf;
  const undoReceipt =
    !gameEditHere || !currentEdit
      ? undefined
      : editGame.data?.action === 'remove' && editGame.data.removalId
        ? { gameId: currentEdit.gameId, removalId: editGame.data.removalId }
        : currentEdit.action === 'undo' && (editGame.isPending || editGame.isError)
          ? currentEdit
          : undefined;
  const archiveKey = [...key, 'change-archive-state'] as const;
  const updatingArchive = useIsMutating({ mutationKey: archiveKey, exact: true }) > 0;
  const changeArchive = useMutation({
    mutationKey: archiveKey,
    mutationFn: ({ shelfId, archived }: { shelfId: string; archived: boolean }) =>
      archived ? service.archive(shelfId) : service.restore(shelfId),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async (_changed, { shelfId, archived }) => {
      const focused = document.activeElement;
      const focusedShelf = focused?.closest<HTMLElement>('[data-manual-shelf-id]');
      const focusedRow = focused?.closest<HTMLElement>('[data-manual-shelf-row]');
      const previousList = archived ? 'all' : 'archived';
      if (
        (focused && focused === archiveButton.current) ||
        (archived &&
          focusedShelf?.dataset.manualShelfId === shelfId &&
          focused?.closest('[data-shelf-detail-control]')) ||
        (focusedShelf?.dataset.manualShelfId === previousList &&
          focusedRow?.dataset.manualShelfRow === shelfId)
      ) {
        (focusedShelf?.querySelector<HTMLHeadingElement>('h2') ?? heading.current)?.focus();
      }
      const reads = { queryKey: key };
      await queryClient.cancelQueries(reads);
      queryClient.setQueriesData<ShelfPage>({ queryKey: [...key, 'list', !archived] }, (page) =>
        page ? { ...page, shelves: page.shelves.filter((item) => item.shelfId !== shelfId) } : page,
      );
      if (archived) {
        void queryClient.resetQueries({ queryKey: [...key, 'games', shelfId] });
      }
      void queryClient.invalidateQueries(reads, { cancelRefetch: false });
    },
  });
  const archiveResultHere =
    !listOpen &&
    changeArchive.variables?.archived === true &&
    changeArchive.variables.shelfId === shelf;
  const archivedHere = archiveResultHere && changeArchive.isSuccess;
  const list = useQuery({
    queryKey: [...key, 'list', archived, shelfListAfter],
    queryFn: () => service.list(shelfListAfter ?? null, archived),
    enabled: listOpen,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const members = useQuery({
    queryKey: [...key, 'games', shelf, shelfGamesAfter],
    queryFn: () => service.games(shelf, shelfGamesAfter ?? null),
    enabled: !listOpen && !archivedHere,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const result = listOpen ? list : members;
  const shelves = listOpen ? list.data?.shelves : undefined;
  const next = listOpen ? list.data?.nextAfterShelfId : members.data?.nextAfterPosition;
  const unavailable = !listOpen && invalidShelf(result.error);
  const games = !listOpen && !archivedHere && !unavailable ? members.data?.games : undefined;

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
    changeArchive.reset();
    setEditingShelf(undefined);
    editGame.reset();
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

  function updateArchive(event: MouseEvent<HTMLButtonElement>, shelfId: string, value: boolean) {
    if (
      queryClient.isMutating({ mutationKey: archiveKey, exact: true }) ||
      queryClient.isMutating({ mutationKey: gameEditKey, exact: true })
    )
      return;
    archiveButton.current = event.currentTarget;
    changeArchive.mutate({ shelfId, archived: value });
  }

  function submitShelfGameEdit(edit: GameEdit) {
    if (
      queryClient.isMutating({ mutationKey: gameEditKey, exact: true }) ||
      queryClient.isMutating({ mutationKey: archiveKey, exact: true })
    )
      return;
    editGame.mutate(edit);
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
    <section className="manual-shelf-page" aria-labelledby={headingId} data-manual-shelf-id={shelf}>
      <h2 id={headingId} ref={heading} tabIndex={-1}>
        {games || archivedHere
          ? (members.data?.shelf.name ?? 'Manual shelf')
          : archived
            ? 'Archived shelves'
            : 'Manual shelves'}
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
      {shelf === 'all' && (
        <ManualShelfCreate clientId={clientId} createShelf={service.create} onOpen={openShelf} />
      )}
      {members.data && !listOpen && !archivedHere && !unavailable && (
        <ManualShelfRename
          key={shelf}
          clientId={clientId}
          shelf={members.data.shelf}
          renameShelf={service.rename}
        />
      )}
      {games && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={updatingArchive || editingMember}
          focusableWhenDisabled
          data-shelf-detail-control
          onClick={(event) => updateArchive(event, shelf, true)}
        >
          {archiveResultHere && changeArchive.isPending ? 'Archiving shelf…' : 'Archive shelf'}
        </Button>
      )}
      {changeArchive.isError &&
        (archiveResultHere || (archived && !changeArchive.variables?.archived)) && (
          <p role="alert">{errorMessage(changeArchive.error)}</p>
        )}
      {archivedHere && (
        <div className="manual-shelf-restore-result">
          <p role="status">Shelf archived.</p>
          <Button type="button" size="sm" variant="link" onClick={() => openShelf('archived')}>
            View archived shelves
          </Button>
        </div>
      )}
      {archived && changeArchive.isSuccess && !changeArchive.variables.archived && (
        <div className="manual-shelf-restore-result">
          <p role="status">{changeArchive.data ? 'Shelf restored.' : 'Shelf is already active.'}</p>
          <Button
            type="button"
            size="sm"
            variant="link"
            onClick={() => openShelf(changeArchive.variables.shelfId)}
          >
            Open restored shelf
          </Button>
        </div>
      )}
      {games && (
        <div data-shelf-detail-control>
          <ManualShelfChecklistSource
            key={shelf}
            clientId={clientId}
            shelfId={shelf}
            read={service.checklistSource}
            revisions={revisions}
            exportReference={exportReference}
          />
        </div>
      )}
      {!listOpen && service.notes && (
        <ManualShelfNotes
          key={`notes-${shelf}`}
          clientId={clientId}
          shelfId={shelf}
          service={service.notes}
          canOpen={Boolean(games)}
          onUnavailableClose={() => heading.current?.focus()}
        />
      )}
      {games && (editingGames || games.length > 0) && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={editingMember}
          focusableWhenDisabled
          data-shelf-detail-control
          onClick={() => {
            if (editingGames && games.length === 0) heading.current?.focus();
            setEditingShelf(editingGames ? undefined : shelf);
            if (!undoReceipt) editGame.reset();
          }}
        >
          {editingGames ? 'Done editing games' : 'Edit shelf games'}
        </Button>
      )}
      {!archivedHere && !unavailable && gameEditHere && (editGame.isSuccess || undoReceipt) && (
        <div className="manual-shelf-restore-result" data-shelf-detail-control>
          {editGame.isSuccess && <p role="status">{gameEditReceipt(editGame.data)}</p>}
          {undoReceipt && (
            <Button
              ref={undoButton}
              type="button"
              size="sm"
              variant="link"
              disabled={editingMember || updatingArchive}
              focusableWhenDisabled
              onClick={() =>
                submitShelfGameEdit({
                  shelfId: shelf,
                  gameId: undoReceipt.gameId,
                  action: 'undo',
                  removalId: undoReceipt.removalId,
                })
              }
            >
              {editGame.isPending ? 'Undoing removal…' : 'Undo removal'}
            </Button>
          )}
        </div>
      )}
      {!archivedHere &&
        !unavailable &&
        gameEditHere &&
        editGame.isError &&
        !invalidShelf(editGame.error) && <p role="alert">{errorMessage(editGame.error)}</p>}
      {!archivedHere && !unavailable && result.isPending && (
        <p role="status">Opening {listOpen ? 'shelves' : 'shelf'}…</p>
      )}
      {!archivedHere &&
        !(archiveResultHere && changeArchive.isPending) &&
        (unavailable || result.isError) && (
          <>
            <p role="alert">
              {unavailable
                ? 'This active shelf is unavailable.'
                : listOpen && list.data
                  ? `Couldn’t refresh ${archived ? 'the archive' : 'manual shelves'}. Showing the last loaded shelves. ${errorMessage(result.error)}`
                  : games
                    ? `Couldn’t refresh the shelf. Showing the last loaded games. ${errorMessage(result.error)}`
                    : errorMessage(result.error)}
            </p>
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
      {games?.length === 0 && !members.isFetching && !members.isError && !editingMember && (
        <p>{cursor || next ? 'No games on this page.' : 'This shelf has no games.'}</p>
      )}
      {shelves && shelves.length > 0 && (
        <ul>
          {shelves.map((item) => (
            <li key={item.shelfId} data-manual-shelf-row={item.shelfId}>
              {archived ? (
                <div className="manual-shelf-archive-row">
                  <bdi>{item.name}</bdi>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    aria-label={
                      changeArchive.isPending && changeArchive.variables.shelfId === item.shelfId
                        ? `Restoring ${item.name}`
                        : `Restore ${item.name}`
                    }
                    disabled={updatingArchive || editingMember}
                    focusableWhenDisabled
                    onClick={(event) => updateArchive(event, item.shelfId, false)}
                  >
                    {changeArchive.isPending && changeArchive.variables.shelfId === item.shelfId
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
        <ul data-shelf-detail-control>
          {games.map((game, index) => {
            const pendingAction =
              gameEditHere && editGame.isPending && editGame.variables.gameId === game.gameId
                ? editGame.variables.action
                : undefined;
            return (
              <li key={game.gameId} data-manual-shelf-game={game.gameId}>
                <div className="manual-shelf-game-row">
                  <Link
                    to="/game/$gameId"
                    params={{ gameId: String(game.gameId) }}
                    ref={game.gameId === initialOrigin.current ? originLink : undefined}
                    onClick={(event) => rememberGame(event, game.gameId)}
                  >
                    {game.title}
                  </Link>
                  {!game.inLibrary && (
                    <span className="manual-shelf-state">Removed from Library</span>
                  )}
                  {editingGames &&
                    gameActions.map(({ action, label, pending }) => {
                      const visible = pendingAction === action ? pending : label;
                      const boundary =
                        (action === 'earlier' && index === 0 && !cursor) ||
                        (action === 'later' && index === games.length - 1 && !next);
                      return (
                        <Button
                          key={action}
                          type="button"
                          size="sm"
                          variant="secondary"
                          aria-label={`${visible}: ${game.title}`}
                          disabled={
                            boundary ||
                            editingMember ||
                            updatingArchive ||
                            (action !== 'remove' && members.isError)
                          }
                          focusableWhenDisabled
                          onClick={() =>
                            submitShelfGameEdit({ shelfId: shelf, gameId: game.gameId, action })
                          }
                        >
                          {visible}
                        </Button>
                      );
                    })}
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {!archivedHere && !unavailable && (cursor || next) && (
        <div data-shelf-detail-control={listOpen ? undefined : true}>
          <LibraryPageNavigation
            label={
              archived ? 'Archived shelf pages' : listOpen ? 'Shelf pages' : 'Shelf game pages'
            }
            first={cursor ? () => changePage(undefined, []) : undefined}
            prev={
              previous.length > 0
                ? () => changePage(previous.at(-1), previous.slice(0, -1))
                : undefined
            }
            next={
              (listOpen ? result.isSuccess : games) && next
                ? () => changePage(next, [...previous, cursor])
                : undefined
            }
          />
        </div>
      )}
    </section>
  );
}
