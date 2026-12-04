import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { savedRetroArchQueryOptions, type RetroArchSetupClient } from '../lib/library-queries';

type PlayResult = Awaited<ReturnType<RetroArchSetupClient['play']>>;
type PlayOutcome = { result: PlayResult | undefined; error: Error | null };

export function RetroArchTemporaryPlay({
  clientId,
  service,
  copyId,
  sourceSha256,
  pageGameId,
}: {
  clientId: string;
  service: RetroArchSetupClient;
  copyId: string;
  sourceSha256: string;
  pageGameId?: number | undefined;
}) {
  const queryClient = useQueryClient();
  const savedOptions = savedRetroArchQueryOptions(clientId, service);
  const saved = useQuery(savedOptions);
  const playKey = ['retroarch-temporary-play', clientId] as const;
  const mutationKey = [...playKey, copyId, sourceSha256] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const ownPending = useIsMutating({ mutationKey, exact: true }) > 0;
  const pending = useIsMutating({ mutationKey: playKey }) > 0;
  // The details keep the latest outcome alive after the launch observer unmounts.
  const outcome = useQuery<PlayOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const launch = useMutation({
    mutationKey,
    mutationFn: (page: number) => service.play(copyId, sourceSha256, page),
    networkMode: 'always',
    onSuccess: async (result) => {
      if (result.state !== 'setup_required') return;
      await queryClient.cancelQueries({ queryKey: savedOptions.queryKey, exact: true });
      queryClient.setQueryData(savedOptions.queryKey, null);
    },
    onSettled: (result, error) => {
      queryClient.setQueryData<PlayOutcome>(outcomeKey, { result, error });
    },
  });
  const play = ownPending ? undefined : outcome.data;
  const setupRequired = saved.data === null;
  const feedback = ownPending
    ? 'Waiting for RetroArch. Close its window to end temporary play.'
    : pending
      ? 'Another RetroArch session is in progress.'
      : play?.error
        ? errorMessage(play.error)
        : play?.result
          ? playFeedback(play.result)
          : null;

  return (
    <section className="ra-temporary-play">
      <h5>Temporary play</h5>
      <p>Starts a fresh game with saves and RetroAchievements tracking turned off.</p>
      <Button
        type="button"
        size="sm"
        disabled={pending || !saved.data || pageGameId === undefined}
        focusableWhenDisabled
        onClick={() => {
          if (pageGameId !== undefined && !queryClient.isMutating({ mutationKey: playKey })) {
            launch.mutate(pageGameId);
          }
        }}
      >
        Play temporarily
      </Button>
      <div role="status">
        {feedback && <p>{feedback}</p>}
        {saved.isPending && <p>Opening saved emulator setup…</p>}
        {saved.isError && !saved.data && <p>{errorMessage(saved.error)}</p>}
        {pageGameId === undefined && <p>Check this file for a single matching public listing.</p>}
      </div>
      {(setupRequired || (saved.isError && !saved.data) || play?.error) && (
        <Link to="/emulators" className="text-button">
          {setupRequired ? 'Set up RetroArch' : 'Review RetroArch setup'}
        </Link>
      )}
      {play?.result?.state === 'process_exited' && (
        <details className="ra-session-receipt">
          <summary>Session details</summary>
          <dl className="detail-facts">
            <div>
              <dt>Public listing page</dt>
              <dd>{play.result.receipt.pageGameId}</dd>
            </div>
            <div>
              <dt>RetroAchievements hash</dt>
              <dd className="fingerprint">{play.result.receipt.raHash}</dd>
            </div>
            <div>
              <dt>Prepared cartridge fingerprint</dt>
              <dd className="fingerprint">{play.result.receipt.contentSha256}</dd>
            </div>
          </dl>
        </details>
      )}
    </section>
  );
}

function playFeedback(result: PlayResult): string | null {
  switch (result.state) {
    case 'unsupported_platform':
      return 'Temporary RetroArch play is available on Windows x64.';
    case 'setup_required':
      return null;
    case 'already_running':
      return 'Another RetroArch session is in progress.';
    case 'copy_rejected':
      return 'The selected copy could not be verified. Check the file again before playing.';
    case 'listing_unverified':
      return 'The public listing could not be confirmed. Check the file again before playing.';
    case 'staging_refused':
      return 'Couldn’t prepare the temporary cartridge. Try again.';
    case 'process_exited':
      return result.completed
        ? 'RetroArch ran the selected cartridge and closed.'
        : 'RetroArch closed before RAbbitDen could confirm temporary play.';
    case 'interrupted':
      return 'Temporary play was interrupted.';
    case 'timed_out':
      return 'RetroArch did not finish initializing.';
  }
}
