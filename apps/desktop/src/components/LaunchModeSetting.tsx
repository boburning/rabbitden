import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId } from 'react';

import { errorMessage } from '../lib/errors';
import type { LaunchModeClient } from '../lib/library-queries';
import { Button } from './ui/button';
import { NativeSelect } from './ui/native-select';

type Mode = Parameters<LaunchModeClient['save']>[1];

function modeLabel(mode: NonNullable<Mode>) {
  return mode === 'hardcore' ? 'Hardcore' : 'Casual';
}

export function LaunchModeSetting({
  clientId,
  gameId = null,
  service,
}: {
  clientId: string;
  gameId?: number | null;
  service: LaunchModeClient;
}) {
  const id = useId();
  const gameScope = gameId !== null;
  const queryClient = useQueryClient();
  const preferenceKey = ['launch-mode', clientId, gameId] as const;
  const mutationKey = ['save-launch-mode', clientId, gameId] as const;
  const saved = useQuery({
    queryKey: preferenceKey,
    queryFn: () => service.read(gameId),
    networkMode: 'always',
    retry: false,
  });
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const write = useMutation({
    mutationKey,
    mutationFn: (mode: Mode) => service.save(gameId, mode),
    networkMode: 'always',
    retry: false,
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: gameScope ? preferenceKey : ['launch-mode', clientId],
      }),
  });
  const preference = saved.isSuccess ? saved.data : undefined;
  const choice = gameScope ? preference?.gameOverride : preference?.workspaceDefault;
  const effectiveMode = preference?.preferredMode;
  const showEffectiveMode = gameScope && preference !== undefined;
  const savedMessage = gameScope
    ? 'Launch mode saved for this game.'
    : 'Default launch mode saved.';
  const clearedMessage = gameScope
    ? 'This game now uses the workspace default.'
    : 'Default launch mode cleared.';

  return (
    <section className="ra-setup-form" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>
        {gameScope ? 'Launch preference for this game' : 'Preferred launch mode'}
      </h2>
      <div className="ra-setup-field">
        <label htmlFor={id}>{gameScope ? 'Game launch mode' : 'Default launch mode'}</label>
        <NativeSelect
          id={id}
          aria-describedby={showEffectiveMode ? `${id}-effective ${id}-help` : `${id}-help`}
          aria-disabled={busy || undefined}
          disabled={saved.isPending || saved.isError}
          value={choice === undefined ? 'unavailable' : (choice ?? 'unset')}
          onChange={(event) => {
            if (queryClient.isMutating({ mutationKey, exact: true })) return;
            const mode = event.currentTarget.value;
            if (mode === 'casual' || mode === 'hardcore' || mode === 'unset') {
              write.mutate(mode === 'unset' ? null : mode);
            }
          }}
        >
          {choice === undefined && (
            <option value="unavailable" disabled>
              {saved.isError ? 'Unavailable' : 'Loading…'}
            </option>
          )}
          <option value="unset">{gameScope ? 'Use workspace default' : 'No preference'}</option>
          <option value="casual">Casual</option>
          <option value="hardcore">Hardcore</option>
        </NativeSelect>
        {showEffectiveMode && (
          <p id={`${id}-effective`}>
            {choice
              ? `Requests ${modeLabel(choice)} for this game.`
              : effectiveMode
                ? `Uses the workspace default of ${modeLabel(effectiveMode)}.`
                : 'The workspace has no default launch mode.'}
          </p>
        )}
        <p id={`${id}-help`}>
          {!gameScope && 'Hardcore is recommended for supported online play. '}
          Temporary RetroArch play runs with tracking off.
        </p>
      </div>
      <div role="status">
        {saved.isPending && <p>Checking the saved launch mode…</p>}
        {saved.isError && <p>Could not read the saved launch mode. {errorMessage(saved.error)}</p>}
        {busy && <p>Saving launch mode…</p>}
        {!busy && !saved.isError && write.isError && <p>{errorMessage(write.error)}</p>}
        {!busy && write.isSuccess && choice === write.variables && (
          <p>{write.variables === null ? clearedMessage : savedMessage}</p>
        )}
      </div>
      {saved.isError && (
        <Button
          type="button"
          variant="link"
          disabled={busy || saved.isFetching}
          focusableWhenDisabled
          onClick={() => void saved.refetch()}
        >
          Check launch mode again
        </Button>
      )}
    </section>
  );
}
