import { skipToken, useQuery } from '@tanstack/react-query';
import { useNavigate, useRouterState } from '@tanstack/react-router';
import { Search } from 'lucide-react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { applicationKeys } from '../lib/library-queries';
import { CopyText } from './CopyText';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { Sheet, SheetContent, SheetDescription, SheetTitle, SheetTrigger } from './ui/sheet';

const workspacePages = [
  { to: '/home', title: 'Home' },
  { to: '/discover', title: 'Discover' },
  { to: '/library', title: 'Library' },
  { to: '/emulators', title: 'Emulator setup' },
  { to: '/retroachievements', title: 'RetroAchievements settings' },
  { to: '/recovery', title: 'Workspace recovery' },
  { to: '/roadmap', title: 'What’s next' },
] as const;

const guides = [
  {
    title: 'RetroAchievements documentation',
    href: 'https://docs.retroachievements.org/',
    summary: 'Find account setup, supported emulators, and achievement rules.',
  },
  {
    title: 'RetroArch and Libretro documentation',
    href: 'https://docs.libretro.com/',
    summary: 'Find core support, input settings, and save file guidance.',
  },
] as const;

type Guide = (typeof guides)[number];
type Destination = (typeof workspacePages)[number]['to'] | { gameId: number };

export function WorkspaceSearch({
  navigationOpen,
  focusPage,
}: {
  navigationOpen: boolean;
  focusPage: () => void;
}) {
  const { client, data } = useApplication();
  const navigate = useNavigate();
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const guideHeading = useRef<HTMLHeadingElement>(null);
  const resultList = useRef<HTMLDivElement>(null);
  const queued = useRef<Destination | null>(null);
  const [open, setOpen] = useState(false);
  const [text, setText] = useState('');
  const [guide, setGuide] = useState<Guide | null>(null);
  const [cursors, setCursors] = useState<readonly (number | null)[]>([null]);
  const query = text.trim();
  const term = query.toLowerCase();
  const after = cursors.at(-1) ?? null;
  const saved = open && !guide && query ? client.savedLibraryGames : null;
  const games = useQuery({
    queryKey: saved
      ? [...applicationKeys.savedLibraryGames(client.id), query, after]
      : ['workspace-search-idle', client.id],
    queryFn: saved ? () => saved.page(after, query) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const pages = workspacePages.filter(
    ({ to, title }) =>
      (to !== '/retroachievements' || data.raWebApiCredentials) &&
      title.toLowerCase().includes(term),
  );
  const matchingGuides = guides.filter(({ title }) => title.toLowerCase().includes(term));
  const next = games.data?.nextAfterGameId;

  useEffect(() => {
    function shortcut(event: globalThis.KeyboardEvent) {
      if (
        !navigationOpen &&
        !event.defaultPrevented &&
        !event.repeat &&
        !event.isComposing &&
        (event.ctrlKey || event.metaKey) &&
        !event.altKey &&
        !event.shiftKey &&
        event.key.toLowerCase() === 'k'
      ) {
        event.preventDefault();
        if (!open) queued.current = null;
        setOpen(true);
        input.current?.focus();
      }
    }
    window.addEventListener('keydown', shortcut);
    return () => window.removeEventListener('keydown', shortcut);
  }, [navigationOpen, open]);

  useEffect(() => {
    if (guide) guideHeading.current?.focus();
  }, [guide]);

  function choose(destination: Destination) {
    queued.current = destination;
    setOpen(false);
  }

  function completeClose() {
    const destination = queued.current;
    setText('');
    setGuide(null);
    setCursors([null]);
    if (!destination) return;

    const nextPath = typeof destination === 'string' ? destination : `/game/${destination.gameId}`;
    if (pathname === nextPath) {
      focusPage();
    } else if (typeof destination === 'object') {
      void navigate({ to: '/game/$gameId', params: { gameId: String(destination.gameId) } });
    } else if (
      destination === '/library' ||
      destination === '/discover' ||
      destination === '/emulators'
    ) {
      void navigate({ to: destination, search: {} });
    } else {
      void navigate({ to: destination });
    }
  }

  function moveThroughResults(event: KeyboardEvent) {
    const results = Array.from(
      resultList.current?.querySelectorAll<HTMLElement>('[data-workspace-search-result]') ?? [],
    );
    if (!results.length || event.nativeEvent.isComposing) return;
    if (event.key === 'Enter' && event.target === input.current) {
      event.preventDefault();
      results[0]?.click();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const focused = results.findIndex((element) => element === event.target);
      if (focused < 0 && event.target !== input.current) return;
      event.preventDefault();
      const requested = event.key === 'ArrowDown' ? focused + 1 : focused - 1;
      const target = requested < 0 ? input.current : results[requested];
      target?.focus();
    }
  }

  return (
    <Sheet
      open={open}
      onOpenChange={(nextOpen) => {
        if (nextOpen) queued.current = null;
        setOpen(nextOpen);
      }}
      onOpenChangeComplete={(nextOpen) => {
        if (!nextOpen) completeClose();
      }}
    >
      <SheetTrigger
        ref={trigger}
        aria-label="Search workspace"
        aria-haspopup={undefined}
        title="Search workspace (Ctrl+K or Command+K)"
        aria-keyshortcuts="Control+K Meta+K"
        render={
          <Button
            variant="ghost"
            size="icon"
            className="workspace-search-trigger"
            aria-label="Search workspace"
          />
        }
      >
        <Search size={20} />
      </SheetTrigger>
      <SheetContent
        className="workspace-search"
        initialFocus={input}
        finalFocus={() => (queued.current ? false : trigger.current)}
        onKeyDown={moveThroughResults}
      >
        <SheetTitle>Search workspace</SheetTitle>
        <SheetDescription className="sr-only">Find saved games, tools and guides.</SheetDescription>
        <label className="search-field">
          <input
            ref={input}
            type="search"
            aria-label="Find a game, tool or guide"
            placeholder="Find a game, tool or guide…"
            value={text}
            onChange={(event) => {
              setText(event.currentTarget.value);
              setGuide(null);
              setCursors([null]);
            }}
          />
        </label>
        {guide ? (
          <section className="workspace-search-guide">
            <h3 ref={guideHeading} tabIndex={-1}>
              {guide.title}
            </h3>
            <p>{guide.summary}</p>
            <code>{guide.href}</code>
            <div className="workspace-search-guide-actions">
              <CopyText value={guide.href} label={`link to ${guide.title}`} />
              <Button
                size="sm"
                variant="secondary"
                onClick={() => {
                  setGuide(null);
                  input.current?.focus();
                }}
              >
                Back to results
              </Button>
            </div>
          </section>
        ) : (
          <div className="workspace-search-results" ref={resultList}>
            {query && saved && (
              <section aria-label="Saved games">
                <h3>Saved games</h3>
                {games.isPending && <p role="status">Searching saved games…</p>}
                {games.isError && (
                  <>
                    <p role="status">Couldn’t search saved games. {errorMessage(games.error)}</p>
                    <Button variant="secondary" size="sm" onClick={() => void games.refetch()}>
                      Retry saved games
                    </Button>
                  </>
                )}
                {games.isSuccess && games.data.games.length === 0 && <p>No saved games match.</p>}
                {!!games.data?.games.length && (
                  <ul>
                    {games.data.games.map((game) => (
                      <li key={game.gameId}>
                        <button
                          type="button"
                          data-workspace-search-result
                          onClick={() => choose({ gameId: game.gameId })}
                        >
                          {game.title}
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                {(cursors.length > 1 || next != null) && (
                  <LibraryPageNavigation
                    label="Saved game search pages"
                    prev={cursors.length > 1 ? () => setCursors(cursors.slice(0, -1)) : undefined}
                    next={next != null ? () => setCursors([...cursors, next]) : undefined}
                    first={undefined}
                  />
                )}
              </section>
            )}
            {(pages.length > 0 || matchingGuides.length > 0) && (
              <section aria-label="Tools and guides">
                <h3>Tools and guides</h3>
                <ul>
                  {pages.map(({ to, title }) => (
                    <li key={to}>
                      <button type="button" data-workspace-search-result onClick={() => choose(to)}>
                        {title}
                      </button>
                    </li>
                  ))}
                  {matchingGuides.map((result) => (
                    <li key={result.href}>
                      <button
                        type="button"
                        data-workspace-search-result
                        onClick={() => setGuide(result)}
                      >
                        {result.title}
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}
            {pages.length === 0 && matchingGuides.length === 0 && <p>No tools or guides match.</p>}
          </div>
        )}
      </SheetContent>
    </Sheet>
  );
}
