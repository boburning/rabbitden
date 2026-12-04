import type { RaOfficialAwardKind } from '@rabbitden/contracts';
import { useId } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  useRefreshRetroAchievementsProgress,
  useSavedRetroAchievementsProgress,
  type RetroAchievementsRequest,
} from '../lib/library-queries';

const awardLabels = {
  beaten_casual: 'Beaten (Casual)',
  beaten_hardcore: 'Beaten (Hardcore)',
  completed: 'Completed',
  mastered: 'Mastered',
} satisfies Record<RaOfficialAwardKind, string>;

export function RetroAchievementsProgress({
  clientId,
  service,
  gameId,
}: Pick<RetroAchievementsRequest, 'clientId' | 'service'> & { gameId: number }) {
  const heading = useId();
  const result = useSavedRetroAchievementsProgress(clientId, service, gameId);
  const { refresh, refreshing } = useRefreshRetroAchievementsProgress(clientId, service, gameId);
  const account = result.data;
  const saved = account?.progress;
  const refreshError = refresh.error;
  const showRefreshResult = refresh.variables === account?.accountUlid && !refreshing;
  const award = saved?.highestAward;
  const localLoadingLabel = result.isPending
    ? 'Opening saved progress'
    : 'Reloading saved progress';
  const loadingLabel = refreshing
    ? 'Refreshing progress from RetroAchievements'
    : localLoadingLabel;

  return (
    <section className="ra-saved-progress" aria-labelledby={heading}>
      <div className="ra-progress-heading">
        <h5 id={heading}>Saved progress</h5>
        <div className="ra-check-actions">
          <Button
            type="button"
            size="sm"
            variant="link"
            aria-label="Reload saved progress"
            disabled={result.isFetching || refreshing}
            focusableWhenDisabled
            onClick={() => void result.refetch()}
          >
            Reload saved
          </Button>
          {account && (
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={result.isFetching || refreshing}
              focusableWhenDisabled
              onClick={() => refresh.mutate(account.accountUlid)}
            >
              Refresh progress
            </Button>
          )}
        </div>
      </div>
      {(refreshing || result.isFetching) && (
        <div className="ra-check-progress">
          <IndeterminateProgress label={loadingLabel} />
          <span>{loadingLabel}…</span>
        </div>
      )}
      {result.isError && (
        <p role="alert">
          {result.data !== undefined
            ? 'Couldn’t reload saved progress. Showing the last result. '
            : 'Couldn’t read saved progress. '}
          {errorMessage(result.error)}
        </p>
      )}
      <div className="ra-progress-status" role="status">
        {showRefreshResult && refresh.isSuccess && <p>RetroAchievements progress saved.</p>}
        {showRefreshResult && refreshError && (
          <p>
            Could not refresh progress.{' '}
            {refreshError instanceof ApplicationError &&
            refreshError.code === 'ra_web_api_key_missing' ? (
              <>
                Store a Web API key with <code>raden ra-credentials store-key</code>, then retry.
              </>
            ) : (
              errorMessage(refreshError)
            )}
          </p>
        )}
      </div>
      {account === null && <p>Choose a saved profile in RADen to view progress.</p>}
      {account && (
        <>
          <p className="ra-progress-account">{account.displayName}</p>
          {saved ? (
            <>
              <dl className="detail-facts ra-progress-facts">
                <div>
                  <dt>Total unlocks</dt>
                  <dd>
                    {saved.unlockedAchievements} of {saved.publishedAchievements}
                  </dd>
                </div>
                <div>
                  <dt>Hardcore unlocks</dt>
                  <dd>
                    {saved.hardcoreUnlocks} of {saved.publishedAchievements}
                  </dd>
                </div>
                <div>
                  <dt>Highest game award</dt>
                  <dd>{award ? awardLabels[award.kind] : 'No award reported'}</dd>
                </div>
              </dl>
              {award && (
                <p>
                  Granted <time dateTime={award.awardedAt}>{formatDate(award.awardedAt)}</time>
                </p>
              )}
              <p>
                Fetched <time dateTime={saved.fetchedAt}>{formatDate(saved.fetchedAt)}</time>
              </p>
            </>
          ) : (
            <p>No saved progress for this game.</p>
          )}
        </>
      )}
    </section>
  );
}
