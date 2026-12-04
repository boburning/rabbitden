import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import type { PpssppPlayClient } from '../lib/library-queries';

type PlayOutcome = {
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
  const playKey = ['ppsspp-play', clientId] as const;
  const mutationKey = [...playKey, copyId, sourceSha256] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const pending = useIsMutating({ mutationKey: playKey }) > 0;
  const ownPending = useIsMutating({ mutationKey, exact: true }) > 0;
  // Keep the result for this observation when the player closes and reopens File details.
  const outcome = useQuery<PlayOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const play = useMutation({
    mutationKey,
    mutationFn: () => service.play(copyId, sourceSha256),
    onSettled: (result, error) => {
      queryClient.setQueryData<PlayOutcome>(outcomeKey, { result, error });
    },
    networkMode: 'always',
    retry: false,
  });
  const result = outcome.data?.result;
  const error = outcome.data?.error;
  const receipt = result?.state === 'returned' ? result.receipt : null;
  let status = '';
  if (ownPending) status = 'Choose a ZIP, then close PPSSPP when you finish playing.';
  else if (pending) status = 'A PPSSPP play request is in progress.';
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
      <p>
        Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP. This session discards saves and
        keeps RetroAchievements tracking off.
      </p>
      <Button
        type="button"
        size="sm"
        disabled={pending}
        focusableWhenDisabled
        onClick={() => {
          if (!queryClient.isMutating({ mutationKey: playKey })) play.mutate();
        }}
      >
        Play PSP homebrew
      </Button>
      <div className="ppsspp-play-status" role="status">
        {status}
        {!pending && receipt?.cleanupPending && (
          <p>RAbbitDen could not confirm cleanup of all temporary session files.</p>
        )}
      </div>
    </section>
  );
}
