import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import type { PpssppPlayClient } from '../lib/library-queries';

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
  const mutationKey = ['ppsspp-play', clientId] as const;
  const pending = useIsMutating({ mutationKey }) > 0;
  const play = useMutation({
    mutationKey,
    mutationFn: () => service.play(copyId, sourceSha256),
    networkMode: 'always',
    retry: false,
  });
  const receipt = play.data?.state === 'returned' ? play.data.receipt : null;
  let status = '';
  if (play.isPending) status = 'Choose a ZIP, then close PPSSPP when you finish playing.';
  else if (pending) status = 'A PPSSPP play request is in progress.';
  else if (play.error instanceof ApplicationError && play.error.code === 'library_changed')
    status = 'This copy changed. Scan its folder and select the copy again.';
  else if (play.error) status = errorMessage(play.error);
  else if (play.data?.state === 'unavailable')
    status = 'Temporary PPSSPP play is unavailable on this device.';
  else if (receipt)
    status = receipt.completed
      ? 'PPSSPP started this game and closed.'
      : 'RAbbitDen could not confirm that PPSSPP started this game and closed normally.';

  return (
    <section className="detail-section ppsspp-play">
      <h4>PPSSPP</h4>
      <p>
        Choose the official Windows portable ZIP. This session discards saves and keeps
        RetroAchievements tracking off.
      </p>
      <Button
        type="button"
        size="sm"
        disabled={pending}
        focusableWhenDisabled
        onClick={() => {
          if (!queryClient.isMutating({ mutationKey })) play.mutate();
        }}
      >
        Play PSP homebrew
      </Button>
      <p className="ppsspp-play-status" role="status">
        {status}
      </p>
      {!pending && receipt?.cleanupPending && (
        <p>RAbbitDen kept a temporary session for cleanup.</p>
      )}
    </section>
  );
}
