import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { applicationKeys } from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { Button } from './ui/button';

type Client = ReturnType<typeof useApplication>['client'];

export function HomeGameChooser({
  clientId,
  savedGames,
  choice,
  gameId,
  available,
  onStartRead,
  onChosen,
}: {
  clientId: string;
  savedGames: NonNullable<Client['savedLibraryGames']>;
  choice: NonNullable<Client['homeGameChoice']>;
  gameId: number | undefined;
  available: boolean;
  onStartRead: () => void;
  onChosen: () => void;
}) {
  const id = useId();
  const region = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [pages, setPages] = useState<readonly (number | null)[]>([null]);
  const cache = useQueryClient();
  const after = pages.at(-1) ?? null;
  const query = search.trim() || null;
  const gamesKey = applicationKeys.savedLibraryGames(clientId);
  const homeChoice = { queryKey: applicationKeys.homeGameChoice(clientId), exact: true };
  const mutationKey = [...homeChoice.queryKey, 'write'] as const;
  const page = useQuery({
    queryKey: [...gamesKey, query, after],
    queryFn: () => savedGames.page(after, query),
    enabled: open && available,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const busy = useIsMutating({ mutationKey, exact: true }) !== 0;
  const save = useMutation({
    mutationKey,
    mutationFn: (gameId: number | null) => choice.write(gameId),
    networkMode: 'always',
    retry: false,
    onSuccess: async () => {
      const restoreFocus = region.current?.contains(document.activeElement);
      if (restoreFocus) onStartRead();
      setOpen(false);
      await cache.resetQueries(homeChoice);
      if (restoreFocus) onChosen();
    },
    onError: () => cache.invalidateQueries({ queryKey: gamesKey }),
  });

  function choose(id: number | null) {
    if (!cache.isMutating({ mutationKey, exact: true })) save.mutate(id);
  }

  const next = page.data?.nextAfterGameId;
  return (
    <div className="home-game-chooser" hidden={!available}>
      <Button
        type="button"
        variant="secondary"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        Change game
      </Button>
      <div id={id} ref={region} hidden={!open}>
        {open && (
          <div className="home-game-choices">
            <label className="search-field">
              <input
                type="search"
                aria-label="Find a saved game"
                placeholder="Find a saved game…"
                value={search}
                onChange={(event) => {
                  setSearch(event.currentTarget.value);
                  setPages([null]);
                }}
              />
            </label>
            {save.isError && (
              <p role="alert">Could not change the Home game. {errorMessage(save.error)}</p>
            )}
            {page.isPending && <p role="status">Loading saved games…</p>}
            {page.isError && (
              <div className="home-play-recovery">
                <p role="status">Saved games could not be loaded. {errorMessage(page.error)}</p>
                <Button type="button" variant="secondary" onClick={() => void page.refetch()}>
                  Reload saved games
                </Button>
              </div>
            )}
            {page.isSuccess && page.data.games.length === 0 && (
              <p role="status">
                {query ? 'No saved games match this search.' : 'No saved games are available.'}
              </p>
            )}
            {page.isSuccess && page.data.games.length > 0 && (
              <ul className="home-game-options">
                {page.data.games.map((game) => (
                  <li key={game.gameId}>
                    <Button
                      type="button"
                      variant="secondary"
                      aria-pressed={game.gameId === gameId}
                      disabled={busy || page.isFetching}
                      focusableWhenDisabled
                      onClick={() => choose(game.gameId)}
                    >
                      {game.title}
                    </Button>
                  </li>
                ))}
              </ul>
            )}
            {(pages.length > 1 || next != null) && (
              <LibraryPageNavigation
                label="Home game pages"
                prev={pages.length > 1 ? () => setPages(pages.slice(0, -1)) : undefined}
                next={next != null ? () => setPages([...pages, next]) : undefined}
                first={undefined}
              />
            )}
            <Button
              type="button"
              variant="secondary"
              aria-pressed={gameId === undefined}
              disabled={busy || gameId === undefined}
              focusableWhenDisabled
              onClick={() => choose(null)}
            >
              Use last played game
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}
