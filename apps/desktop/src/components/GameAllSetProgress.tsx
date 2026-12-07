import { skipToken, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';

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
}: {
  gameId: number;
  clientId: string;
  profiles: RaProfileClient;
  read: SavedGameSetProgressClient;
  revision: string;
}) {
  const [open, setOpen] = useState(false);
  const summary = useRef<HTMLElement>(null);
  const cache = useQueryClient();
  const profile = useQuery({ ...raSelectedProfileQueryOptions(clientId, profiles), enabled: open });
  const checkingProfile = profile.isPending || profile.isFetching;
  const account = profile.isSuccess && !checkingProfile ? profile.data : null;
  const progressScope = applicationKeys.raSetProgress(clientId, account?.accountUlid ?? null);
  const progress = useQuery({
    queryKey: [...progressScope, gameId, revision],
    queryFn: open && account ? () => read(gameId, account.accountUlid) : skipToken,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const profileChanged =
    progress.error instanceof ApplicationError &&
    progress.error.code === 'invalid_ra_account_identifier';
  const saved = profileChanged ? undefined : progress.data;
  const catalog = saved?.catalog;

  async function retryProgress() {
    summary.current?.focus();
    if (profileChanged) {
      const current = await profile.refetch();
      if (current.isSuccess && current.data?.accountUlid === account?.accountUlid) {
        await cache.invalidateQueries({ queryKey: progressScope });
      }
      return;
    }
    await progress.refetch();
  }

  return (
    <details
      className="ra-game-all-set-progress"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary ref={summary}>Saved progress across sets</summary>
      {open && (
        <>
          {(checkingProfile || (account && progress.isPending)) && (
            <p role="status">Opening saved set progress…</p>
          )}
          {profile.isError && (
            <div>
              <p role="alert">Couldn’t read the selected profile. {errorMessage(profile.error)}</p>
              <Button
                type="button"
                variant="secondary"
                onClick={() => {
                  summary.current?.focus();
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
          {account && progress.isError && (
            <div>
              <p role="alert">
                Couldn’t read saved set progress. {saved && 'Showing the last saved result. '}
                {errorMessage(progress.error)}
              </p>
              <Button type="button" variant="secondary" onClick={() => void retryProgress()}>
                Retry saved set progress
              </Button>
            </div>
          )}
          {account && progress.isSuccess && !catalog && <p>No saved set catalog for this game.</p>}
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
  );
}
