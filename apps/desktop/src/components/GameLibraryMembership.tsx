import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { QueryFilters } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';
import { GameManualShelfPicker } from './GameManualShelfPicker';
import { SavedPageImport } from './SavedPageImport';
import { Button } from './ui/button';

type MembershipService = NonNullable<
  ReturnType<typeof useApplication>['client']['savedGameMembership']
>;
type Membership = NonNullable<Awaited<ReturnType<MembershipService['read']>>>;
type MembershipAction = { kind: 'remove'; savedAt: string } | { kind: 'undo'; removalId: string };

export function GameLibraryMembership({
  gameId,
  clientId,
  service,
  shelves,
}: {
  gameId: number;
  clientId: string;
  service: MembershipService;
  shelves: ManualShelvesClient | null;
}) {
  const cache = useQueryClient();
  const panel = useRef<HTMLElement>(null);
  const membershipButton = useRef<HTMLButtonElement>(null);
  const optionsId = useId();
  const [showChoices, setShowChoices] = useState(false);
  const [removalId, setRemovalId] = useState<string | null>(null);
  const [message, setMessage] = useState('');
  const key = [...applicationKeys.savedGameMembership(clientId), gameId] as const;
  const mutationKey = applicationKeys.savedGameMembershipUpdate(clientId);
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const query = useQuery({
    queryKey: key,
    queryFn: () => service.read(gameId),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const membership = query.isSuccess ? query.data : null;
  const reads: QueryFilters[] = [
    { queryKey: key, exact: true },
    { queryKey: applicationKeys.savedLibraryGames(clientId) },
    { queryKey: applicationKeys.raSavedGame(clientId, gameId), exact: true },
  ];
  async function refresh(current: Membership | null) {
    await Promise.all(reads.map((read) => cache.cancelQueries(read)));
    if (current) cache.setQueryData(key, current);
    await Promise.all([
      cache.resetQueries({ queryKey: applicationKeys.homeGameChoice(clientId), exact: true }),
      ...reads.map((read) => cache.invalidateQueries(read)),
    ]);
  }

  function holdFocus() {
    if (panel.current?.contains(document.activeElement))
      panel.current.focus({ preventScroll: true });
  }

  const update = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    mutationFn: async (action: MembershipAction) => {
      if (action.kind === 'remove') return service.remove(gameId, action.savedAt);
      const outcome = await service.undo(gameId, action.removalId);
      return outcome.state === 'restored' ? outcome.membership : null;
    },
    onSuccess: async (current, action) => {
      holdFocus();
      setShowChoices(false);
      setRemovalId(current?.removalId ?? null);
      setMessage(
        action.kind === 'remove'
          ? current?.removalId
            ? 'Removed from Library.'
            : 'Library membership changed. Check the current status.'
          : current?.inLibrary
            ? 'Restored to Library.'
            : 'This removal can no longer be undone.',
      );
      await refresh(current);
    },
  });

  function change(action: MembershipAction) {
    if (cache.isMutating({ mutationKey, exact: true })) return;
    setMessage('');
    update.mutate(action);
  }

  return (
    <section
      ref={panel}
      className="ra-game-membership"
      aria-label="Library membership"
      tabIndex={-1}
    >
      {query.isPending && <p role="status">Checking Library membership…</p>}
      {query.isError && (
        <div>
          <p role="alert">Could not read Library membership. {errorMessage(query.error)}</p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              holdFocus();
              void query.refetch();
            }}
          >
            Retry Library membership
          </Button>
        </div>
      )}
      {query.isSuccess &&
        (membership?.inLibrary ? (
          <>
            <Button
              ref={membershipButton}
              type="button"
              variant="secondary"
              aria-expanded={showChoices}
              aria-controls={optionsId}
              onClick={() => setShowChoices((open) => !open)}
            >
              In Library
            </Button>
            {shelves && (
              <GameManualShelfPicker
                clientId={clientId}
                gameId={gameId}
                service={shelves}
                membershipBusy={busy}
                reloadMembership={() => {
                  holdFocus();
                  void query.refetch();
                }}
              />
            )}
            <div id={optionsId} className="ra-game-membership-actions" hidden={!showChoices}>
              <Button
                type="button"
                variant="secondary"
                disabled={busy}
                focusableWhenDisabled
                onClick={() => {
                  setShowChoices(false);
                  membershipButton.current?.focus();
                }}
              >
                Keep in Library
              </Button>
              <Button
                type="button"
                variant="secondary"
                disabled={busy}
                focusableWhenDisabled
                onClick={() => change({ kind: 'remove', savedAt: membership.savedAt })}
              >
                Remove from Library
              </Button>
            </div>
          </>
        ) : (
          <SavedPageImport
            clientId={clientId}
            importPage={(capturedAt) => service.save(gameId, capturedAt)}
            summary="Add to Library"
            instructions="Choose the default RetroAchievements HTML page for this game saved while signed out."
            captureLabel="Game page capture date and time (UTC)"
            action="Choose game page and save"
            waiting="Waiting for selection or checking the saved game page…"
            report={() => 'Added to Library.'}
            onImported={async (saved) => {
              holdFocus();
              update.reset();
              setRemovalId(null);
              setMessage('Added to Library.');
              await refresh(saved);
            }}
          />
        ))}
      {query.isSuccess && removalId && !membership?.inLibrary && (
        <Button
          type="button"
          variant="secondary"
          disabled={busy}
          focusableWhenDisabled
          onClick={() => change({ kind: 'undo', removalId })}
        >
          Undo removal
        </Button>
      )}
      {message && <p role="status">{message}</p>}
      {update.error && <p role="alert">{errorMessage(update.error)}</p>}
    </section>
  );
}
