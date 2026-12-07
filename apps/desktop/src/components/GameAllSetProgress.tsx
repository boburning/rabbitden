import { skipToken, useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { awardLabels, formatDate, raSetKindLabels, savedSetProgressGapLabels } from '../lib/format';
import {
  applicationKeys,
  raSelectedProfileQueryOptions,
  type RaProfileClient,
  type SavedGameSetProgressClient,
} from '../lib/library-queries';

export function GameAllSetProgress({
  gameId,
  clientId,
  profiles,
  read,
  revision,
  viewedSet,
}: {
  gameId: number;
  clientId: string;
  profiles: RaProfileClient;
  read: SavedGameSetProgressClient;
  revision: string;
  viewedSet?:
    | { setId: number; captureSha256: string; reloadCatalog: () => Promise<unknown> }
    | undefined;
}) {
  const [open, setOpen] = useState(false);
  const summary = useRef<HTMLElement>(null);
  const recovery = useRef<HTMLDivElement>(null);
  const setRecovery = useCallback((element: HTMLDivElement | null) => {
    if (!element && recovery.current?.contains(document.activeElement)) {
      summary.current?.focus({ preventScroll: true });
    }
    recovery.current = element;
  }, []);
  const showViewed = viewedSet !== undefined && !open;
  const enabled = open || showViewed;
  const cache = useQueryClient();
  const profile = useQuery({
    ...raSelectedProfileQueryOptions(clientId, profiles),
    enabled,
  });
  const checkingProfile = profile.isPending || profile.isFetching;
  const account = profile.isSuccess && !checkingProfile ? profile.data : null;
  const progressScope = applicationKeys.raSetProgress(clientId, account?.accountUlid ?? null);
  const progress = useQuery({
    queryKey: [...progressScope, gameId, revision],
    queryFn: enabled && account ? () => read(gameId, account.accountUlid) : skipToken,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const profileChanged =
    progress.error instanceof ApplicationError &&
    progress.error.code === 'invalid_ra_account_identifier';
  const saved = profileChanged ? undefined : progress.data;
  const catalog = saved?.catalog;
  const catalogChanged =
    showViewed && saved !== undefined && catalog?.captureSha256 !== viewedSet.captureSha256;
  const selected =
    showViewed && !catalogChanged
      ? catalog?.sets.find((set) => set.setId === viewedSet.setId)
      : undefined;

  async function retryProgress() {
    summary.current?.focus({ preventScroll: true });
    if (profileChanged) {
      const current = await profile.refetch();
      if (current.isSuccess && current.data?.accountUlid === account?.accountUlid) {
        await cache.invalidateQueries({ queryKey: progressScope });
      }
      return;
    }
    if (catalogChanged) {
      await Promise.all([viewedSet.reloadCatalog(), progress.refetch()]);
    } else {
      await progress.refetch();
    }
  }

  const status = (
    <>
      {(checkingProfile || (account && progress.isPending)) && (
        <p role="status">Opening saved set progress…</p>
      )}
      {profile.isError && (
        <div ref={setRecovery}>
          <p role="alert">Couldn’t read the selected profile. {errorMessage(profile.error)}</p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              summary.current?.focus({ preventScroll: true });
              void profile.refetch();
            }}
          >
            Retry profile
          </Button>
        </div>
      )}
      {profile.isSuccess && !checkingProfile && !account && (
        <p>Select a saved RetroAchievements profile to see set progress.</p>
      )}
      {account && !profileChanged && <p>Saved progress for {account.displayName}.</p>}
      {account && progress.isError ? (
        <div ref={setRecovery}>
          <p role="alert">
            Couldn’t read saved set progress.{' '}
            {(showViewed ? selected : saved) && 'Showing the last saved result. '}
            {errorMessage(progress.error)}
          </p>
          <Button type="button" variant="secondary" onClick={() => void retryProgress()}>
            Retry saved set progress
          </Button>
        </div>
      ) : catalogChanged ? (
        <div ref={setRecovery}>
          <p role="status">
            {catalog
              ? 'Saved sets and progress use different catalog captures.'
              : 'The saved set catalog is unavailable.'}
          </p>
          <Button type="button" variant="secondary" onClick={() => void retryProgress()}>
            Reload sets and progress
          </Button>
        </div>
      ) : null}
    </>
  );

  return (
    <>
      {showViewed && (
        <div className="ra-viewed-set-progress">
          {status}
          {selected ? (
            <SetProgressDetails set={selected} />
          ) : !catalogChanged && account && progress.isSuccess ? (
            <p>No saved progress for this set.</p>
          ) : null}
        </div>
      )}
      <details
        className="ra-game-all-set-progress"
        onToggle={(event) => setOpen(event.currentTarget.open)}
      >
        <summary ref={summary}>Saved progress across sets</summary>
        {open && (
          <>
            {status}
            {account && progress.isSuccess && !catalog && (
              <p>No saved set catalog for this game.</p>
            )}
            {account && catalog && (
              <>
                <p>
                  {catalog.sourceKind === 'web_api' ? 'Catalog fetched' : 'Catalog imported'}{' '}
                  <time dateTime={catalog.capturedAt}>{formatDate(catalog.capturedAt)}</time>.
                </p>
                {catalog.sets.length ? (
                  <ul className="ra-all-set-list">
                    {catalog.sets.map((set) => (
                      <li key={set.setId}>
                        <p>
                          <strong>{set.title ?? raSetKindLabels[set.kind]}</strong>
                          {' · Set '}
                          {set.setId}
                          {set.title && ` · ${raSetKindLabels[set.kind]}`}
                        </p>
                        <SetProgressDetails set={set} />
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p>The saved catalog lists no achievement sets.</p>
                )}
              </>
            )}
          </>
        )}
      </details>
    </>
  );
}

type SavedSetProgress = NonNullable<
  Awaited<ReturnType<SavedGameSetProgressClient>>['catalog']
>['sets'][number];

function SetProgressDetails({ set }: { set: SavedSetProgress }) {
  return (
    <>
      {set.state === 'captured' ? (
        <>
          <p>
            {set.unlockedAchievements} of {set.capturedPublishedTotal} unlocked ·{' '}
            {set.hardcoreUnlocks} in Hardcore
          </p>
          {set.highestAward ? (
            <p>
              Highest award {awardLabels[set.highestAward.kind]} ·{' '}
              <time dateTime={set.highestAward.awardedAt}>
                {formatDate(set.highestAward.awardedAt)}
              </time>
            </p>
          ) : (
            <p>No award reported in this capture.</p>
          )}
        </>
      ) : (
        <p>Progress unavailable. {savedSetProgressGapLabels[set.reason]}</p>
      )}
      {set.setEvidence && (
        <p>
          Set captured{' '}
          <time dateTime={set.setEvidence.capturedAt}>
            {formatDate(set.setEvidence.capturedAt)}
          </time>
          {set.setEvidence.backingGameId !== null &&
            ` · Backing game ${set.setEvidence.backingGameId}`}
        </p>
      )}
      {set.progressSource && (
        <p>
          Account progress captured{' '}
          <time dateTime={set.progressSource.fetchedAt}>
            {formatDate(set.progressSource.fetchedAt)}
          </time>
        </p>
      )}
    </>
  );
}
