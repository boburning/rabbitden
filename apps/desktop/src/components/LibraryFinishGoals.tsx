import { useQuery } from '@tanstack/react-query';
import { Link, useLocation, useRouter } from '@tanstack/react-router';
import { useEffect, useId, useLayoutEffect, useRef, useState, type MouseEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { ApplicationError, errorMessage } from '../lib/errors';
import { finishGoalLabels, playModeLabels } from '../lib/format';
import {
  applicationKeys,
  raSelectedProfileQueryOptions,
  type RaProfileClient,
  type SavedRaGoalsClient,
} from '../lib/library-queries';
import type { LibraryGoalReturn } from '../lib/library-search';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Props = {
  clientId: string;
  profiles: RaProfileClient;
  service: SavedRaGoalsClient;
};

export function LibraryFinishGoals(props: Props) {
  const router = useRouter();
  const returnTo = useLocation({ select: (location) => location.state.libraryGoalReturn });
  const [open, setOpen] = useState(Boolean(returnTo));
  const initialReturn = useRef(returnTo);
  const panel = useId();
  useLayoutEffect(() => {
    if (!initialReturn.current) return;
    const {
      href,
      state: { libraryGoalReturn, ...state },
    } = router.history.location;
    if (libraryGoalReturn) {
      router.history.replace(href, state);
      router.history.flush();
    }
  }, [router]);
  return (
    <div className="library-finish-goals">
      <Button
        type="button"
        size="sm"
        variant="secondary"
        aria-expanded={open}
        aria-controls={panel}
        onClick={() => {
          initialReturn.current = undefined;
          setOpen(!open);
        }}
      >
        Saved finish goals
      </Button>
      <div id={panel} hidden={!open}>
        {open && <SelectedFinishGoals {...props} returnTo={initialReturn.current} />}
      </div>
    </div>
  );
}

function SelectedFinishGoals({
  clientId,
  profiles,
  service,
  returnTo,
}: Props & {
  returnTo: LibraryGoalReturn | undefined;
}) {
  const headingId = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const section = useRef<HTMLElement>(null);
  const profile = useQuery({
    ...raSelectedProfileQueryOptions(clientId, profiles),
    refetchOnMount: 'always',
  });
  const opening = profile.isPending || (profile.isFetching && !profile.isFetchedAfterMount);
  const focusHeading = () => heading.current?.focus();

  return (
    <section ref={section} className="library-goal-page" aria-labelledby={headingId}>
      <h2 id={headingId} tabIndex={-1} ref={heading}>
        Finish goals
      </h2>
      {opening && <p role="status">Opening the saved profile…</p>}
      {profile.isError && (
        <>
          <p role="status">Couldn’t read the saved profile. {errorMessage(profile.error)}</p>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => {
              focusHeading();
              void profile.refetch();
            }}
          >
            Retry saved profile
          </Button>
        </>
      )}
      {!opening && profile.isSuccess && profile.data === null && (
        <Link to="/retroachievements" className="text-button">
          Choose a saved profile
        </Link>
      )}
      {!opening && profile.isSuccess && profile.data && (
        <GoalPage
          key={profile.data.accountUlid}
          clientId={clientId}
          accountUlid={profile.data.accountUlid}
          displayName={profile.data.displayName}
          service={service}
          returnTo={returnTo?.accountUlid === profile.data.accountUlid ? returnTo : undefined}
          focusHeading={focusHeading}
          focusRejectedProfile={() => {
            if (section.current?.contains(document.activeElement)) focusHeading();
          }}
          reloadProfile={async () => {
            const refreshed = await profile.refetch();
            return refreshed.isSuccess ? refreshed.data?.accountUlid : undefined;
          }}
        />
      )}
    </section>
  );
}

function GoalPage({
  clientId,
  accountUlid,
  displayName,
  service,
  returnTo,
  focusHeading,
  focusRejectedProfile,
  reloadProfile,
}: Omit<Props, 'profiles'> & {
  accountUlid: string;
  displayName: string;
  returnTo: LibraryGoalReturn | undefined;
  focusHeading: () => void;
  focusRejectedProfile: () => void;
  reloadProfile: () => Promise<string | undefined>;
}) {
  const router = useRouter();
  const searchId = useId();
  const searchInput = useRef<HTMLInputElement>(null);
  const originLink = useRef<HTMLAnchorElement>(null);
  const [query, setQuery] = useState(returnTo?.query ?? '');
  const [draftQuery, setDraftQuery] = useState(query);
  const [profileRejected, setProfileRejected] = useState(false);
  const pendingReturn = useRef(returnTo?.gameId);
  const [{ cursors, index }, setPagination] = useState<{
    cursors: readonly (number | null)[];
    index: number;
  }>(
    returnTo ? { cursors: returnTo.cursors, index: returnTo.index } : { cursors: [null], index: 0 },
  );
  const [reloadingProfile, setReloadingProfile] = useState(false);
  const after = cursors[index] ?? null;
  const result = useQuery({
    queryKey: [...applicationKeys.savedRaGoals(clientId, accountUlid), query, after],
    queryFn: async ({ signal }) => {
      try {
        return await service.page(accountUlid, after, query || null);
      } catch (error) {
        if (
          !signal.aborted &&
          error instanceof ApplicationError &&
          error.code === 'invalid_ra_account_identifier'
        ) {
          focusRejectedProfile();
          setProfileRejected(true);
        }
        throw error;
      }
    },
    enabled: !profileRejected,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const stale = profileRejected;
  const data = !stale && !result.isError ? result.data : undefined;
  const next = result.data?.nextAfterGameId ?? null;
  const canNavigate = result.isSuccess && !result.isFetching && !reloadingProfile;

  useEffect(() => {
    if (pendingReturn.current === undefined || result.isFetching || result.isPending) return;
    pendingReturn.current = undefined;
    const active = document.activeElement;
    if (active === document.body || active?.matches('main, h1[tabindex="-1"]')) {
      if (originLink.current) originLink.current.focus();
      else focusHeading();
    }
  }, [result.isFetching, result.isPending, focusHeading]);

  function rememberReturn(event: MouseEvent<HTMLAnchorElement>, gameId: number) {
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
      state: { librarySelectedCopy: _copy, savedLibraryGameOrigin: _game, ...state },
    } = router.history.location;
    router.history.replace(href, {
      ...state,
      libraryGoalReturn: { accountUlid, gameId, cursors, index, query },
    });
    router.history.flush();
  }

  async function reload() {
    focusHeading();
    setReloadingProfile(true);
    try {
      if ((await reloadProfile()) === accountUlid) {
        const refreshed = await result.refetch();
        if (refreshed.isSuccess) setProfileRejected(false);
      }
    } finally {
      setReloadingProfile(false);
    }
  }

  function search(value: string) {
    const term = value.trim();
    setDraftQuery(term);
    setQuery(term);
    setPagination({ cursors: [null], index: 0 });
  }

  return (
    <>
      {!stale && (
        <>
          <p>{displayName}</p>
          <form
            className="library-goal-search"
            role="search"
            aria-label="Saved finish goals"
            onSubmit={(event) => {
              event.preventDefault();
              search(draftQuery);
            }}
          >
            <label htmlFor={searchId}>Search finish goals</label>
            <Input
              id={searchId}
              ref={searchInput}
              type="search"
              placeholder="Game title or RA game ID"
              value={draftQuery}
              onChange={(event) => setDraftQuery(event.currentTarget.value)}
            />
            <div>
              <Button type="submit" size="sm" variant="secondary">
                Search
              </Button>
              {(draftQuery || query) && (
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    search('');
                    searchInput.current?.focus();
                  }}
                >
                  Clear search
                </Button>
              )}
            </div>
          </form>
        </>
      )}
      {(result.isFetching || reloadingProfile) && <p role="status">Reading saved goals…</p>}
      {(result.isError || stale) && (
        <>
          {stale ? (
            <p role="status">The selected RetroAchievements profile changed.</p>
          ) : (
            <p role="status">Couldn’t read saved goals. {errorMessage(result.error)}</p>
          )}
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={result.isFetching || reloadingProfile}
            focusableWhenDisabled
            onClick={() => void reload()}
          >
            {stale ? 'Reload goal profile' : 'Retry saved goals'}
          </Button>
        </>
      )}
      {data?.goals.length ? (
        <ul>
          {data.goals.map((goal) => (
            <li key={goal.gameId}>
              <Link
                ref={returnTo?.gameId === goal.gameId ? originLink : undefined}
                to="/game/$gameId"
                params={{ gameId: String(goal.gameId) }}
                search={{ set: goal.setId }}
                onClick={(event) => rememberReturn(event, goal.gameId)}
              >
                {goal.title ?? `RetroAchievements game ${goal.gameId}`}
              </Link>
              <p>
                {finishGoalLabels[goal.kind]} · {playModeLabels[goal.mode]} · Set {goal.setId}
                {!goal.targetAvailable && ' · Saved set unavailable'}
              </p>
            </li>
          ))}
        </ul>
      ) : (
        data && (
          <p>
            {after !== null
              ? 'No saved goals on this page.'
              : query
                ? 'No saved finish goals match this search.'
                : 'No saved finish goals.'}
          </p>
        )
      )}
      {!stale && (cursors.length > 1 || next !== null) && (
        <LibraryPageNavigation
          label="Finish goal pages"
          first={canNavigate && index > 0 ? () => setPagination({ cursors, index: 0 }) : undefined}
          prev={
            canNavigate && index > 0
              ? () => setPagination({ cursors, index: index - 1 })
              : undefined
          }
          next={
            canNavigate && next !== null
              ? () =>
                  setPagination({
                    cursors: [...cursors.slice(0, index + 1), next],
                    index: index + 1,
                  })
              : undefined
          }
        />
      )}
    </>
  );
}
