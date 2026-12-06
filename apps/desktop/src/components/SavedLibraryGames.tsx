import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { QueryFilters } from '@tanstack/react-query';
import { getRouteApi, Link, useLocation, useRouter } from '@tanstack/react-router';
import { Search, X } from 'lucide-react';
import { useEffect, useId, useRef, useState, type MouseEvent } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { applicationKeys } from '../lib/library-queries';
import { manualShelfPaginationState, validateLibrarySearch } from '../lib/library-search';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { SavedPageImport } from './SavedPageImport';
import { Button } from './ui/button';

type SavedGames = NonNullable<ReturnType<typeof useApplication>['client']['savedLibraryGames']>;
type SavedGame = Awaited<ReturnType<SavedGames['page']>>['games'][number];
type Removal = { gameId: number; title: string; removalId: string };
type MembershipAction = { kind: 'remove'; game: SavedGame } | { kind: 'undo'; removal: Removal };

const library = getRouteApi('/library');

export function SavedLibraryGames({
  clientId,
  service,
}: {
  clientId: string;
  service: SavedGames;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const activated = useRef<HTMLButtonElement>(null);
  const originLink = useRef<HTMLAnchorElement>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const cache = useQueryClient();
  const router = useRouter();
  const key = applicationKeys.savedLibraryGames(clientId);
  const mutationKey = applicationKeys.savedGameMembershipUpdate(clientId);
  const [removal, setRemoval] = useState<Removal | null>(null);
  const after = library.useSearch({ select: (search) => search.savedAfter ?? null });
  const savedQuery = library.useSearch({ select: (search) => search.savedQuery ?? '' });
  const query = savedQuery.trim();
  const navigate = library.useNavigate();
  const history = useLocation({ select: (location) => location.state.savedLibraryPages });
  const origin = useLocation({ select: (location) => location.state.savedLibraryGameOrigin });
  const pendingOrigin = useRef(origin);
  const previous =
    history?.cursor === after && (history.query ?? '') === query ? history.previous : [];
  const last = previous.at(-1);
  const page = useQuery({
    queryKey: [...key, query, after],
    queryFn: () => service.page(after, query || null),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  useEffect(() => {
    if (origin !== pendingOrigin.current) pendingOrigin.current = undefined;
    if (!pendingOrigin.current || page.isPending || page.isFetching) return;
    pendingOrigin.current = undefined;

    const active = document.activeElement;
    const main = heading.current?.closest('main');
    const pageHeading = main?.querySelector('h1[tabindex="-1"]');
    if (active && active !== document.body && active !== main && active !== pageHeading) return;

    const target = (!page.isError && originLink.current) || heading.current;
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [origin, page.isError, page.isFetching, page.isPending]);
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const refresh = async (imported?: SavedGame) => {
    const reads: QueryFilters[] = [
      { queryKey: key },
      { queryKey: applicationKeys.savedGameMembership(clientId) },
    ];
    if (imported) {
      reads.push({ queryKey: applicationKeys.raSavedGame(clientId, imported.gameId), exact: true });
    }
    await Promise.all(reads.map((read) => cache.cancelQueries(read)));
    await Promise.all([
      cache.resetQueries({ queryKey: applicationKeys.homeGameChoice(clientId), exact: true }),
      ...reads.map((read) => cache.invalidateQueries(read)),
    ]);
  };
  const update = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    mutationFn: async (action: MembershipAction) => {
      if (action.kind === 'remove') {
        const game = await service.remove(action.game.gameId, action.game.savedAt);
        return game?.removalId
          ? {
              message: `Removed ${game.title} from Library.`,
              removal: { gameId: game.gameId, title: game.title, removalId: game.removalId },
            }
          : {
              message:
                'This membership already changed. Review the current entry before removing it.',
            };
      }
      const { gameId, removalId } = action.removal;
      const result = await service.undo(gameId, removalId);
      return {
        message:
          result.state === 'restored'
            ? `Restored ${result.membership.title} to Library.`
            : 'This removal can no longer be undone.',
        removal: null,
      };
    },
    onSuccess: async (result) => {
      if (document.activeElement === activated.current) heading.current?.focus();
      if (result.removal !== undefined) setRemoval(result.removal);
      await refresh();
    },
  });

  function change(action: MembershipAction, button: HTMLButtonElement) {
    if (cache.isMutating({ mutationKey, exact: true })) return;
    activated.current = button;
    update.mutate(action);
  }

  function changePage(cursor: number | null, prior: readonly (number | null)[]) {
    void navigate({
      search: (current) => validateLibrarySearch({ ...current, savedAfter: cursor }),
      state: (current) => ({
        ...(current.libraryPages ? { libraryPages: current.libraryPages } : {}),
        ...manualShelfPaginationState(current),
        ...(cursor === null ? {} : { savedLibraryPages: { cursor, query, previous: prior } }),
      }),
      resetScroll: false,
    });
  }

  function changeSearch(text: string) {
    void navigate({
      search: (current) =>
        validateLibrarySearch({ ...current, savedQuery: text, savedAfter: null }),
      state: ({ libraryPages, librarySelectedCopy, ...current }) => ({
        ...(libraryPages && { libraryPages }),
        ...(librarySelectedCopy && { librarySelectedCopy }),
        ...manualShelfPaginationState(current),
      }),
      replace: true,
      resetScroll: false,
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
    const {
      href,
      state: { librarySelectedCopy: _copy, ...state },
    } = router.history.location;
    router.history.replace(href, { ...state, savedLibraryGameOrigin: gameId });
    // Write the origin into this Library entry before the link pushes Game.
    router.history.flush();
  }

  const next = page.data?.nextAfterGameId;
  const emptyPage =
    after === null
      ? query
        ? 'No saved games match this search.'
        : 'No saved games yet.'
      : query
        ? 'No matching saved games on this page.'
        : 'No saved games on this page.';
  return (
    <section className="saved-library-games" aria-labelledby={id}>
      <h2 id={id} ref={heading} tabIndex={-1}>
        Saved RetroAchievements games
      </h2>
      <SavedPageImport
        clientId={clientId}
        importPage={service.save}
        summary="Save a game from a public page"
        instructions="Choose the default RetroAchievements game HTML page saved while signed out. You can save a game before adding a local file."
        captureLabel="Game page capture date and time (UTC)"
        action="Choose game page and save"
        waiting="Waiting for selection or checking the saved game page…"
        report={(game) => `Saved ${game.title} to Library.`}
        onImported={refresh}
      />
      <div className="search-field">
        <Search size={17} aria-hidden="true" />
        <input
          ref={searchField}
          type="search"
          aria-label="Find a saved game"
          placeholder="Find a saved game…"
          value={savedQuery}
          onChange={(event) => changeSearch(event.currentTarget.value)}
        />
        {savedQuery && (
          <Button
            type="button"
            variant="ghost"
            aria-label="Clear saved game search"
            onClick={() => {
              searchField.current?.focus();
              changeSearch('');
            }}
          >
            <X size={16} aria-hidden="true" />
          </Button>
        )}
      </div>
      <div role="status">
        {busy && <p>Updating Library membership…</p>}
        {!busy && update.data && <p>{update.data.message}</p>}
      </div>
      {!busy && update.isError && <p role="alert">{errorMessage(update.error)}</p>}
      {removal && (
        <Button
          type="button"
          variant="secondary"
          disabled={busy}
          focusableWhenDisabled
          aria-label={`Undo removal of ${removal.title}`}
          onClick={(event) => change({ kind: 'undo', removal }, event.currentTarget)}
        >
          Undo removal
        </Button>
      )}
      {page.isError && (
        <div>
          <p role="alert">
            Could not read saved games. {errorMessage(page.error)}
            {page.data?.games.length ? ' Showing the last loaded games.' : ''}
          </p>
          <Button
            type="button"
            variant="secondary"
            onClick={(event) => {
              if (document.activeElement === event.currentTarget) heading.current?.focus();
              void page.refetch();
            }}
          >
            Retry saved games
          </Button>
        </div>
      )}
      {page.isPending && <p role="status">Loading saved games…</p>}
      {page.data &&
        (page.data.games.length > 0 ? (
          <ul className="catalog-game-list">
            {page.data.games.map((game) => (
              <li className="saved-library-game" key={game.gameId}>
                <div>
                  <strong>
                    <Link
                      ref={origin === game.gameId ? originLink : undefined}
                      to="/game/$gameId"
                      params={{ gameId: String(game.gameId) }}
                      onClick={(event) => rememberOrigin(event, game.gameId)}
                    >
                      {game.title}
                    </Link>
                  </strong>
                  <span>RA {game.gameId}</span>
                </div>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={busy || page.isError}
                  focusableWhenDisabled
                  aria-label={`Remove ${game.title} from Library`}
                  onClick={(event) => change({ kind: 'remove', game }, event.currentTarget)}
                >
                  Remove
                </Button>
              </li>
            ))}
          </ul>
        ) : !page.isError ? (
          <p role="status">{emptyPage}</p>
        ) : null)}
      {(after !== null || next != null) && (
        <LibraryPageNavigation
          label="Saved game pages"
          first={after === null || previous[0] === null ? undefined : () => changePage(null, [])}
          prev={last === undefined ? undefined : () => changePage(last, previous.slice(0, -1))}
          next={
            next == null || page.isError ? undefined : () => changePage(next, [...previous, after])
          }
        />
      )}
    </section>
  );
}
