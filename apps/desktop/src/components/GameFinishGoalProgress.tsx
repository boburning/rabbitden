import { useQuery } from '@tanstack/react-query';
import { useId } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate, plural } from '../lib/format';
import { applicationKeys, type RaPlayerGoalClient } from '../lib/library-queries';

type SavedGoal = NonNullable<Awaited<ReturnType<RaPlayerGoalClient['read']>>>;
type EvidenceGap = Extract<
  Awaited<ReturnType<RaPlayerGoalClient['assess']>>,
  { state: 'unavailable' }
>['reason'];

const evidenceGaps = {
  target_unavailable: 'The saved goal’s achievement set is unavailable.',
  published_membership_unavailable: 'The exact set needs a complete saved achievement list.',
  backing_game_unavailable: 'The saved set capture needs a verified backing game.',
  progress_details_unavailable:
    'Saved achievement details are unavailable for this profile and set.',
  published_membership_mismatch: 'Saved progress covers a different achievement list.',
  published_catalog_mismatch: 'The saved catalog and the set capture disagree.',
  unlock_counts_mismatch: 'The saved unlock dates and progress totals disagree.',
  achievement_types_unavailable: 'The saved progress needs achievement types to assess Beat.',
  no_beat_requirements: 'This capture has no Progression or Win Condition achievements.',
} satisfies Record<EvidenceGap, string>;

export function GameFinishGoalProgress({
  clientId,
  service,
  goal,
  catalogSha,
  profileReady,
  viewSetKind,
  onProfileChange,
  onGoalChange,
  onBrowseAchievements,
}: {
  clientId: string;
  service: RaPlayerGoalClient;
  goal: SavedGoal;
  catalogSha: string | null;
  profileReady: boolean;
  viewSetKind: 'base' | 'additional' | null;
  onProfileChange: () => Promise<void>;
  onGoalChange: () => Promise<boolean>;
  onBrowseAchievements: (setId: number) => void;
}) {
  const id = useId();
  const { gameId, accountUlid, setId, kind, mode } = goal;
  const read = useQuery({
    queryKey: [
      ...applicationKeys.raGoalAssessments(clientId),
      gameId,
      accountUlid,
      setId,
      kind,
      mode,
      catalogSha,
    ],
    queryFn: () => service.assess(gameId, accountUlid),
    enabled: profileReady,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const data = read.data;
  const sameGoal =
    data?.state !== undefined &&
    data.state !== 'no_goal' &&
    data.goal.gameId === gameId &&
    data.goal.accountUlid === accountUlid &&
    data.goal.setId === setId &&
    data.goal.kind === kind &&
    data.goal.mode === mode;
  const result = sameGoal && profileReady && !read.isError ? data : null;
  const goalChanged = profileReady && !read.isError && data !== undefined && !sameGoal;

  async function reload() {
    if (
      read.error instanceof ApplicationError &&
      read.error.code === 'invalid_ra_account_identifier'
    ) {
      await onProfileChange();
    } else if (goalChanged) {
      if (await onGoalChange()) await read.refetch();
    } else {
      await read.refetch();
    }
  }

  return (
    <section className="ra-goal-progress" aria-labelledby={id}>
      <h3 id={id}>Goal progress</h3>
      <div className="ra-goal-progress-status" role="status">
        {profileReady && read.isPending && <p>Checking saved goal progress…</p>}
        {profileReady && read.isError && (
          <p>Couldn’t assess the saved goal. {errorMessage(read.error)}</p>
        )}
        {goalChanged && <p>The saved goal changed. Reload to see the current goal.</p>}
        {result?.state === 'unavailable' && <p>{evidenceGaps[result.reason]}</p>}
        {result?.state === 'assessed' &&
          (result.requirementsMet ? (
            <p>Goal requirements met in saved progress.</p>
          ) : (
            <>
              {result.remainingRequired > 0 && (
                <p>
                  {plural(
                    result.remainingRequired,
                    kind === 'beat' ? 'Progression achievement' : 'achievement',
                  )}{' '}
                  remaining.
                </p>
              )}
              {result.winConditionRemaining && (
                <p>Earn any one Win Condition in {mode === 'casual' ? 'Casual' : 'Hardcore'}.</p>
              )}
            </>
          ))}
      </div>
      {(result?.setEvidence || result?.progressSource) && (
        <details className="ra-game-index-details">
          <summary>Saved evidence</summary>
          {result.setEvidence && (
            <p>
              Set captured{' '}
              <time dateTime={result.setEvidence.capturedAt}>
                {formatDate(result.setEvidence.capturedAt)}
              </time>
            </p>
          )}
          {result.progressSource && (
            <p>
              Progress captured{' '}
              <time dateTime={result.progressSource.fetchedAt}>
                {formatDate(result.progressSource.fetchedAt)}
              </time>
            </p>
          )}
          {viewSetKind === 'additional' &&
            result.state === 'assessed' &&
            result.requirementsMet && (
              <p className="ra-official-set-address">
                Official set page{' '}
                <span>{`https://retroachievements.org/game/${gameId}?set=${setId}`}</span>
              </p>
            )}
        </details>
      )}
      <div className="ra-check-actions">
        {viewSetKind && result?.state === 'assessed' && result.requirementsMet && (
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => onBrowseAchievements(setId)}
          >
            {viewSetKind === 'base' ? 'Browse achievements' : 'View achievement set'}
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="link"
          disabled={!profileReady || read.isFetching}
          focusableWhenDisabled
          onClick={() => void reload()}
        >
          Reload goal progress
        </Button>
      </div>
    </section>
  );
}
