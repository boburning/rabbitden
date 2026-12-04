import type { RaSetKind } from '@rabbitden/contracts';
import { useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import type { RetroAchievementsSetsClient } from '../lib/library-queries';

const setNames = {
  base: 'Base',
  bonus: 'Bonus',
  challenge: 'Challenge',
  specialty: 'Specialty',
  exclusive: 'Exclusive',
  planned_bonus: 'Planned Bonus',
  planned_challenge: 'Planned Challenge',
  planned_specialty: 'Planned Specialty',
} satisfies Record<RaSetKind, string>;

export function RetroAchievementsSets({
  clientId,
  gameId,
  service,
  canRefresh,
}: {
  clientId: string;
  gameId: number;
  service: RetroAchievementsSetsClient;
  canRefresh: boolean;
}) {
  const heading = useId();
  const cache = useQueryClient();
  const queryKey = ['retro-achievement-sets', clientId, gameId] as const;
  const mutationKey = [...queryKey, 'refresh'] as const;
  const sets = useQuery({
    queryKey,
    queryFn: () => service.read(gameId),
    networkMode: 'always',
    retry: false,
  });
  const refresh = useMutation({
    mutationKey,
    mutationFn: () => service.refresh(gameId),
    networkMode: 'always',
    retry: false,
    onSuccess: async () => {
      await cache.cancelQueries({ queryKey, exact: true });
      await cache.invalidateQueries({ queryKey, exact: true });
    },
  });
  const attempts = useMutationState({
    filters: { mutationKey, exact: true },
    select: (mutation) => mutation.state,
  });
  const refreshing = attempts.some(({ status }) => status === 'pending');
  const latest = attempts.at(-1);
  const refreshError = !refreshing && latest?.status === 'error' ? latest.error : null;
  const keyRequired =
    refreshError instanceof ApplicationError && refreshError.code === 'ra_web_api_key_missing';
  const snapshot = sets.data;
  const loading = refreshing ? 'Refreshing achievement sets' : 'Opening saved achievement sets';

  return (
    <section className="ra-achievement-sets" aria-labelledby={heading}>
      <div className="ra-progress-heading">
        <h5 id={heading}>Achievement sets</h5>
        {canRefresh && (
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={refreshing || sets.isFetching}
            focusableWhenDisabled
            onClick={() => {
              if (!cache.isMutating({ mutationKey, exact: true })) refresh.mutate();
            }}
          >
            Refresh sets
          </Button>
        )}
      </div>
      {(refreshing || sets.isFetching) && (
        <div className="ra-check-progress">
          <IndeterminateProgress label={loading} />
          <span>{loading}…</span>
        </div>
      )}
      <div role="status">
        {sets.isError && (
          <p>
            Could not read saved sets. {snapshot && 'Showing the last saved result. '}
            {errorMessage(sets.error)}
          </p>
        )}
        {refreshError && (
          <p>
            Could not refresh achievement sets.{' '}
            {keyRequired ? 'Save a RetroAchievements Web API key.' : errorMessage(refreshError)}
          </p>
        )}
        {!refreshing && latest?.status === 'success' && !sets.isError && (
          <p>Achievement sets saved.</p>
        )}
      </div>
      {sets.isError && (
        <Button type="button" size="sm" variant="link" onClick={() => void sets.refetch()}>
          Reload saved sets
        </Button>
      )}
      {keyRequired && (
        <Link to="/retroachievements" hash="web-api-key" className="text-button">
          Manage Web API key
        </Link>
      )}
      {snapshot === null && <p>No saved achievement sets for this game.</p>}
      {snapshot && (
        <>
          {snapshot.sets.length === 0 ? (
            <p>The saved catalog lists no achievement sets for this game.</p>
          ) : (
            <ul>
              {snapshot.sets.map((set) => {
                const kind = setNames[set.kind];
                return (
                  <li key={set.setId}>
                    <strong>{set.title ?? kind}</strong>
                    {set.title && set.title !== kind && <span> · {kind}</span>}
                    <span> · {set.publishedAchievements} published</span>
                  </li>
                );
              })}
            </ul>
          )}
          <p>
            {snapshot.sourceKind === 'web_api' ? 'Fetched' : 'Imported capture'}{' '}
            <time dateTime={snapshot.capturedAt}>{formatDate(snapshot.capturedAt)}</time>
          </p>
        </>
      )}
    </section>
  );
}
