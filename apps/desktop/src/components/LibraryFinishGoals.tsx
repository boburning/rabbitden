import { useQuery } from '@tanstack/react-query';
import { Link, useLocation, useRouter } from '@tanstack/react-router';
import { useEffect, useId, useLayoutEffect, useRef, useState, type MouseEvent } from 'react';

import { Button } from '@/components/ui/button';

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
  const profile = useQuery({
    ...raSelectedProfileQueryOptions(clientId, profiles),
    refetchOnMount: 'always',
  });
  const opening = profile.isPending || (profile.isFetching && !profile.isFetchedAfterMount);
  const focusHeading = () => heading.current?.focus();

  return (
    <section className="library-goal-page" aria-labelledby={headingId}>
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
  reloadProfile,
}: Omit<Props, 'profiles'> & {
  accountUlid: string;
  displayName: string;
  returnTo: LibraryGoalReturn | undefined;
  focusHeading: () => void;
  reloadProfile: () => Promise<string | undefined>;
}) {
  const router = useRouter();
  const originLink = useRef<HTMLAnchorElement>(null);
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
    queryKey: [...applicationKeys.raChecks(clientId), 'saved-goal-page', accountUlid, after],
    queryFn: () => service.page(accountUlid, after),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const stale =
    result.error instanceof ApplicationError &&
    result.error.code === 'invalid_ra_account_identifier';
  const data = result.isError ? undefined : result.data;
  const next = data?.nextAfterGameId ?? null;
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
      libraryGoalReturn: { accountUlid, gameId, cursors, index },
    });
    router.history.flush();
  }

  async function reload() {
    focusHeading();
    setReloadingProfile(true);
    try {
      if ((await reloadProfile()) === accountUlid) {
        await result.refetch();
      }
    } finally {
      setReloadingProfile(false);
    }
  }

  return (
    <>
      {!stale && <p>{displayName}</p>}
      {(result.isFetching || reloadingProfile) && <p role="status">Reading saved goals…</p>}
      {result.isError && (
        <>
          <p role="status">Couldn’t read saved goals. {errorMessage(result.error)}</p>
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
        data && <p>{after === null ? 'No saved finish goals.' : 'No saved goals on this page.'}</p>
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
