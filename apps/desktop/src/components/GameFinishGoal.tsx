import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  raSelectedProfileQueryOptions,
  savedRetroAchievementsSetsQueryOptions,
  type RaPlayerGoalClient,
  type RaProfileClient,
  type RetroAchievementsSetsClient,
} from '../lib/library-queries';

type Kind = Parameters<RaPlayerGoalClient['save']>[3];
type Mode = Parameters<RaPlayerGoalClient['save']>[4];
type GoalDraft = { setId: number | null; kind: Kind | ''; mode: Mode };

const goalLabels = { beat: 'Beat', complete: 'Complete', master: 'Master' } satisfies Record<
  Kind,
  string
>;
const modeLabels = { casual: 'Casual', hardcore: 'Hardcore' } satisfies Record<Mode, string>;

function profileChanged(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_account_identifier';
}

type Props = {
  clientId: string;
  gameId: number;
  revision: string;
  profiles: RaProfileClient;
  sets: RetroAchievementsSetsClient | null;
  service: RaPlayerGoalClient;
};

export function GameFinishGoal({ profiles, ...props }: Props) {
  const profile = useQuery(raSelectedProfileQueryOptions(props.clientId, profiles));
  return (
    <>
      {profile.isError && (
        <div role="status">
          <p>
            {profile.data
              ? 'Couldn’t reload the goal profile. Showing the last saved profile. '
              : 'Couldn’t read the profile for the finish goal. '}
            {errorMessage(profile.error)}
          </p>
          <Button
            type="button"
            variant="link"
            disabled={profile.isFetching}
            focusableWhenDisabled
            onClick={() => void profile.refetch()}
          >
            Reload goal profile
          </Button>
        </div>
      )}
      {profile.data && (
        <FinishGoalEditor
          key={JSON.stringify([props.gameId, profile.data.accountUlid])}
          {...props}
          accountUlid={profile.data.accountUlid}
          displayName={profile.data.displayName}
          profileReady={profile.isSuccess && !profile.isFetching}
        />
      )}
    </>
  );
}

function FinishGoalEditor({
  clientId,
  gameId,
  revision,
  sets,
  service,
  accountUlid,
  displayName,
  profileReady,
}: Omit<Props, 'profiles'> & {
  accountUlid: string;
  displayName: string;
  profileReady: boolean;
}) {
  const id = useId();
  const cache = useQueryClient();
  const profileKey = applicationKeys.raSelectedProfile(clientId);
  const [draft, setDraft] = useState<GoalDraft | null>(null);
  const setsOptions = savedRetroAchievementsSetsQueryOptions(clientId, sets, gameId, revision);
  const catalog = useQuery(setsOptions);
  const available = (catalog.data?.sets ?? []).filter(
    (set) => set.publishedAchievements > 0 && !set.kind.startsWith('planned_'),
  );
  const goalScope = [
    ...applicationKeys.raChecks(clientId),
    'player-goal',
    gameId,
    accountUlid,
  ] as const;
  const goalKey = [...goalScope, catalog.data?.captureSha256 ?? null] as const;
  const saved = useQuery({
    queryKey: goalKey,
    queryFn: () => service.read(gameId, accountUlid),
    enabled: !sets || !catalog.isPending,
    networkMode: 'always',
    retry: false,
  });
  const write = useMutation({
    mutationKey: goalScope,
    mutationFn: (goal: { setId: number; kind: Kind; mode: Mode }) =>
      service.save(gameId, accountUlid, goal.setId, goal.kind, goal.mode),
    networkMode: 'always',
    retry: false,
    onError: (error) => {
      if (profileChanged(error)) {
        void cache.invalidateQueries({ queryKey: profileKey, exact: true });
      }
    },
    onSuccess: async (result) => {
      if (result.state === 'saved') {
        await cache.cancelQueries({ queryKey: goalScope });
        cache.setQueryData(goalKey, result.goal);
        setDraft(null);
        await cache.invalidateQueries({ queryKey: goalScope });
      } else if (result.state === 'target_unavailable') {
        await cache.invalidateQueries({ queryKey: setsOptions.queryKey, exact: true });
      }
    },
  });
  const busy = useIsMutating({ mutationKey: goalScope, exact: true }) > 0;
  const goal = saved.data;
  const choice: GoalDraft = draft ?? goal ?? { setId: null, kind: '', mode: 'casual' };
  const goalModes = { beat: choice.mode, complete: 'casual', master: 'hardcore' } as const;
  const mode = choice.kind ? goalModes[choice.kind] : choice.mode;
  const target = available.find((set) => set.setId === choice.setId);
  const changed =
    !goal || goal.setId !== choice.setId || goal.kind !== choice.kind || goal.mode !== mode;
  const canSave = Boolean(
    target && choice.kind && changed && saved.isSuccess && !catalog.isError && profileReady,
  );
  const loading = saved.isPending || (sets !== null && catalog.isPending);
  const readError = saved.error ?? catalog.error;

  function edit(next: GoalDraft) {
    if (cache.isMutating({ mutationKey: goalScope, exact: true })) return;
    setDraft(next);
    write.reset();
  }

  async function reloadGoal() {
    if (catalog.isError) void catalog.refetch();
    if (profileChanged(saved.error)) {
      await cache.invalidateQueries({ queryKey: profileKey, exact: true });
      const selection =
        cache.getQueryState<Awaited<ReturnType<RaProfileClient['selected']>>>(profileKey);
      if (selection?.status !== 'success' || selection.data?.accountUlid !== accountUlid) return;
    }
    if (saved.isError) await saved.refetch();
  }

  return (
    <section className="ra-setup-form" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>Play plan</h2>
      <div role="status">
        {goal && (
          <p>
            {displayName}’s goal · {goalLabels[goal.kind]} · {modeLabels[goal.mode]} · Set{' '}
            {goal.setId}
          </p>
        )}
        {goal?.targetAvailable === false && <p>The saved goal’s achievement set is unavailable.</p>}
        {loading && <p>Opening the finish goal…</p>}
        {readError && <p>Couldn’t open the goal or saved sets. {errorMessage(readError)}</p>}
        {!loading && !readError && !available.length && (
          <p>No saved sets are available for a finish goal.</p>
        )}
        {busy && <p>Saving the finish goal…</p>}
        {!busy && write.isError && (
          <p>Couldn’t save the finish goal. {errorMessage(write.error)}</p>
        )}
        {!busy && write.data?.state === 'saved' && <p>Finish goal saved.</p>}
        {!busy && write.data?.state === 'target_unavailable' && (
          <p>This set is no longer available. Choose another saved set.</p>
        )}
        {!busy && write.data?.state === 'invalid_goal_mode' && (
          <p>Choose a mode that matches the finish goal.</p>
        )}
      </div>
      {readError && (
        <Button
          type="button"
          variant="secondary"
          disabled={saved.isFetching || catalog.isFetching || busy || !profileReady}
          focusableWhenDisabled
          onClick={() => void reloadGoal()}
        >
          Reload finish goal
        </Button>
      )}
      {(available.length > 0 || draft) && (
        <form
          className="ra-setup-form"
          aria-labelledby={`${id}-heading`}
          onSubmit={(event) => {
            event.preventDefault();
            if (
              !canSave ||
              !target ||
              !choice.kind ||
              cache.isMutating({ mutationKey: goalScope, exact: true })
            )
              return;
            write.mutate({ setId: target.setId, kind: choice.kind, mode });
          }}
        >
          <div className="ra-setup-field">
            <label htmlFor={`${id}-set`}>Goal achievement set</label>
            <NativeSelect
              id={`${id}-set`}
              value={choice.setId ?? ''}
              aria-disabled={busy || undefined}
              onChange={(event) => edit({ ...choice, setId: Number(event.currentTarget.value) })}
            >
              <option value="" disabled>
                Choose a set
              </option>
              {choice.setId !== null && !target && (
                <option value={choice.setId} disabled>
                  Set {choice.setId} · Unavailable
                </option>
              )}
              {available.map((set) => (
                <option key={set.setId} value={set.setId}>
                  {set.kind === 'base' ? 'Base' : (set.title ?? 'Achievement set')} · Set{' '}
                  {set.setId}
                </option>
              ))}
            </NativeSelect>
          </div>
          <div className="ra-setup-field">
            <label htmlFor={`${id}-kind`}>Finish goal</label>
            <NativeSelect
              id={`${id}-kind`}
              value={choice.kind}
              aria-disabled={busy || undefined}
              onChange={(event) => {
                const kind = event.currentTarget.value;
                if (kind === 'beat' || kind === 'complete' || kind === 'master') {
                  edit({ ...choice, kind });
                }
              }}
            >
              <option value="" disabled>
                Choose a finish goal
              </option>
              <option value="beat">Beat</option>
              <option value="complete">Complete</option>
              <option value="master">Master</option>
            </NativeSelect>
          </div>
          {choice.kind === 'beat' ? (
            <div className="ra-setup-field">
              <label htmlFor={`${id}-mode`}>Goal mode</label>
              <NativeSelect
                id={`${id}-mode`}
                value={mode}
                aria-disabled={busy || undefined}
                onChange={(event) => {
                  const nextMode = event.currentTarget.value;
                  if (nextMode === 'casual' || nextMode === 'hardcore')
                    edit({ ...choice, mode: nextMode });
                }}
              >
                <option value="casual">Casual</option>
                <option value="hardcore">Hardcore</option>
              </NativeSelect>
            </div>
          ) : (
            choice.kind && <p>Goal mode · {modeLabels[mode]}</p>
          )}
          <div className="ra-check-actions">
            <Button type="submit" size="sm" disabled={!canSave || busy} focusableWhenDisabled>
              Save finish goal
            </Button>
          </div>
        </form>
      )}
    </section>
  );
}
