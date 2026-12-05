import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { savedPpssppArchiveOptions, type PpssppPlayClient } from '../lib/library-queries';

type PlayOutcome = {
  archive: string | null;
  result: Awaited<ReturnType<PpssppPlayClient['play']>> | undefined;
  error: Error | null;
};

export function PpssppPlay({
  clientId,
  service,
  copyId,
  sourceSha256,
}: {
  clientId: string;
  service: PpssppPlayClient;
  copyId: string;
  sourceSha256: string;
}) {
  const queryClient = useQueryClient();
  const savedArchive = useQuery(savedPpssppArchiveOptions(clientId, service));
  const archive = savedArchive.data;
  const playKey = ['ppsspp-play', clientId] as const;
  const mutationKey = [...playKey, copyId, sourceSha256] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const pending = useIsMutating({ mutationKey: playKey }) > 0;
  const ownPending = useIsMutating({ mutationKey, exact: true }) > 0;
  // Keep the result for this observation when the player closes and reopens File details.
  const outcome = useQuery<PlayOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const play = useMutation({
    mutationKey,
    mutationFn: (selected: string | null) => service.play(copyId, sourceSha256, selected),
    onSettled: (result, error, selected) => {
      queryClient.setQueryData<PlayOutcome>(outcomeKey, { archive: selected, result, error });
    },
    networkMode: 'always',
    retry: false,
  });
  const result = outcome.data?.result;
  const error = outcome.data?.archive === archive ? outcome.data?.error : null;
  const receipt = result?.state === 'returned' ? result.receipt : null;
  let status = '';
  if (ownPending)
    status = archive
      ? 'Close PPSSPP when you finish playing.'
      : 'Choose a ZIP, then close PPSSPP when you finish playing.';
  else if (pending) status = 'A PPSSPP play request is in progress.';
  else if (savedArchive.isPending) status = 'Opening saved PPSSPP setup…';
  else if (error instanceof ApplicationError && error.code === 'library_changed')
    status = 'This copy changed. Scan its folder and select the copy again.';
  else if (error) status = errorMessage(error);
  else if (result?.state === 'unavailable')
    status = 'Temporary PPSSPP play is unavailable on this device.';
  else if (receipt)
    status = receipt.completed
      ? 'PPSSPP started this game and closed.'
      : 'RAbbitDen could not confirm that PPSSPP started this game and closed normally.';

  return (
    <section className="detail-section ppsspp-play">
      <h4>PPSSPP</h4>
      <p>This session discards saves and keeps RetroAchievements tracking off.</p>
      <div className="ra-check-actions">
        <Button
          type="button"
          size="sm"
          disabled={pending || archive === undefined}
          focusableWhenDisabled
          onClick={() => {
            if (archive !== undefined && !queryClient.isMutating({ mutationKey: playKey }))
              play.mutate(archive);
          }}
        >
          {archive ? 'Play' : 'Play PSP homebrew'}
        </Button>
        <Link to="/emulators" hash="ppsspp-setup" className="text-button small">
          {archive === null ? 'Set up PPSSPP' : 'PPSSPP setup'}
        </Link>
      </div>
      <div className="ppsspp-play-status" role="status">
        {status}
        {!savedArchive.isFetching && savedArchive.error && (
          <p className="recovery-error">
            {archive === undefined
              ? 'Could not read the saved PPSSPP ZIP. '
              : 'Could not reload the saved PPSSPP ZIP. '}
            {errorMessage(savedArchive.error)} Open PPSSPP setup to reload it.
          </p>
        )}
        {!pending && receipt?.cleanupPending && (
          <p>RAbbitDen could not confirm cleanup of all temporary session files.</p>
        )}
      </div>
    </section>
  );
}
