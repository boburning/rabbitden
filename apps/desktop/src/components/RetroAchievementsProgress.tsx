import type { RaOfficialAwardKind } from '@rabbitden/contracts';
import { Link } from '@tanstack/react-router';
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
import { SavedAchievementDates, type SavedAchievementView } from './SavedAchievementDates';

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
  canManageKey,
  labelledBy,
  achievementView,
}: Pick<RetroAchievementsRequest, 'clientId' | 'service'> & {
  gameId: number;
  canManageKey: boolean;
  labelledBy?: string;
  achievementView?: SavedAchievementView;
}) {
  const heading = useId();
  const result = useSavedRetroAchievementsProgress(clientId, service, gameId);
  const account = result.data;
  const { refresh, refreshing, latest } = useRefreshRetroAchievementsProgress(
    clientId,
    service,
    gameId,
    account?.accountUlid,
  );
  const saved = account?.progress;
  const award = saved?.highestAward;
  const refreshError = latest?.status === 'error' ? latest.error : null;
  const missingKey =
    refreshError instanceof ApplicationError && refreshError.code === 'ra_web_api_key_missing';
  const showKeySettings =
    canManageKey &&
    !refreshing &&
    (missingKey ||
      (refreshError instanceof ApplicationError &&
        refreshError.code === 'ra_web_api_access_denied'));
  const localLoadingLabel = result.isPending
    ? 'Opening saved progress'
    : 'Reloading saved progress';
  const loadingLabel = refreshing
    ? 'Refreshing progress from RetroAchievements'
    : localLoadingLabel;

  return (
    <section className="ra-saved-progress" aria-labelledby={labelledBy ?? heading}>
      <div className="ra-progress-heading">
        {!labelledBy && <h5 id={heading}>Saved progress</h5>}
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
              onClick={() => refresh(account.accountUlid)}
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
        {!refreshing && latest?.status === 'success' && <p>RetroAchievements progress saved.</p>}
        {!refreshing && refreshError && (
          <p>
            Could not refresh progress.{' '}
            {showKeySettings && missingKey
              ? 'Save a Web API key for this app.'
              : errorMessage(refreshError)}
          </p>
        )}
      </div>
      {showKeySettings && (
        <Link to="/retroachievements" hash="web-api-key" className="text-button">
          Manage Web API key
        </Link>
      )}
      {account === null &&
        (canManageKey ? (
          <Link to="/retroachievements" className="text-button">
            Choose a progress profile
          </Link>
        ) : (
          <p>Choose a saved profile in RADen to view progress.</p>
        ))}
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
              <SavedAchievementDates
                clientId={clientId}
                service={service}
                gameId={gameId}
                accountUlid={account.accountUlid}
                capture={saved}
                reloadingProgress={result.isFetching || refreshing}
                reloadProgress={() => result.refetch()}
                view={achievementView}
              />
            </>
          ) : (
            <p>No saved progress for this game.</p>
          )}
        </>
      )}
    </section>
  );
}
