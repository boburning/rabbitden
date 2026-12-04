import type { RaOfficialAwardKind } from '@rabbitden/contracts';
import { useId } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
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
  const saved = result.data?.progress;
  const award = saved?.highestAward;
  const loadingLabel = result.isPending ? 'Opening saved progress' : 'Reloading saved progress';

  return (
    <section className="ra-saved-progress" aria-labelledby={heading}>
      <div className="ra-progress-heading">
        <h5 id={heading}>Saved progress</h5>
        <Button
          type="button"
          size="sm"
          variant="link"
          aria-label="Reload saved progress"
          disabled={result.isFetching}
          focusableWhenDisabled
          onClick={() => void result.refetch()}
        >
          Reload
        </Button>
      </div>
      {result.isFetching && (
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
      {result.data === null && <p>Choose a saved profile in RADen to view progress.</p>}
      {result.data && (
        <>
          <p className="ra-progress-account">{result.data.displayName}</p>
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
            <p>No saved progress for this game. Fetch it in RADen.</p>
          )}
        </>
      )}
    </section>
  );
}
