import type { PpssppPackage } from '@rabbitden/contracts';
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
import {
  pspHomebrewCheckOptions,
  savedPpssppPackageOptions,
  type PpssppPlayClient,
  type PspHomebrewCheckOutcome,
  type PspHomebrewSourceFormat,
} from '../lib/library-queries';
import { ppssppPackages } from '../lib/ppsspp-package';

type PlayOutcome = {
  savedPath: string | null;
  result: Awaited<ReturnType<PpssppPlayClient['play']>> | undefined;
  error: Error | null;
};

function copyChanged(error: Error | null) {
  return error instanceof ApplicationError && error.code === 'library_changed';
}

function pspActionError(error: Error) {
  return copyChanged(error)
    ? 'This copy changed. Scan its folder and select the copy again.'
    : errorMessage(error);
}

export function PpssppPlay({
  clientId,
  service,
  format,
  copyId,
  sourceSha256,
  sourceFormat,
  checkOutcome,
}: {
  clientId: string;
  service: PpssppPlayClient;
  format: PpssppPackage;
  copyId: string;
  sourceSha256: string;
  sourceFormat: PspHomebrewSourceFormat;
  checkOutcome: PspHomebrewCheckOutcome | null;
}) {
  const { name, article } = ppssppPackages[format];
  const queryClient = useQueryClient();
  const savedPackage = useQuery(savedPpssppPackageOptions(clientId, service));
  const savedPath = savedPackage.data;
  const checkKey = pspHomebrewCheckOptions(clientId, copyId, sourceSha256, sourceFormat).queryKey;
  const checking = useIsMutating({ mutationKey: checkKey, exact: true }) > 0;
  const check = useMutation({
    mutationKey: checkKey,
    mutationFn: () => service.checkHomebrew(copyId, sourceSha256),
    onSettled: (result, error) =>
      queryClient.setQueryData(checkKey, (): PspHomebrewCheckOutcome => ({
        receipt: result ?? null,
        error,
      })),
    networkMode: 'always',
    retry: false,
  });
  const playKey = ['ppsspp-play', clientId] as const;
  const mutationKey = [...playKey, copyId, sourceSha256, sourceFormat] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const pending = useIsMutating({ mutationKey: playKey }) > 0;
  const ownPending = useIsMutating({ mutationKey, exact: true }) > 0;
  // Keep the result for this observation when the player closes and reopens File details.
  const outcome = useQuery<PlayOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const play = useMutation({
    mutationKey,
    mutationFn: (selected: string | null) => service.play(copyId, sourceSha256, selected, format),
    onSettled: (result, error, selected) => {
      queryClient.setQueryData<PlayOutcome>(outcomeKey, { savedPath: selected, result, error });
      if (copyChanged(error)) queryClient.setQueryData(checkKey, null);
    },
    networkMode: 'always',
    retry: false,
  });
  const result = outcome.data?.result;
  const error = outcome.data?.savedPath === savedPath ? outcome.data?.error : null;
  const receipt = result?.state === 'returned' ? result.receipt : null;
  const session = receipt?.session;
  const checkReceipt = checkOutcome?.receipt;
  const checkedSourceSha256 =
    sourceFormat === 'zip' ? checkReceipt?.archiveSha256 : checkReceipt?.homebrewSha256;
  let status = '';
  if (ownPending)
    status = savedPath
      ? 'Close PPSSPP when you finish playing.'
      : `Choose ${article}, then close PPSSPP when you finish playing.`;
  else if (pending) status = 'A PPSSPP play request is in progress.';
  else if (savedPackage.isPending) status = 'Opening saved PPSSPP setup…';
  else if (error) status = pspActionError(error);
  else if (result?.state === 'unavailable')
    status = 'Temporary PPSSPP play is unavailable on this device.';
  else if (receipt)
    status = receipt.completed
      ? 'PPSSPP started this game and closed.'
      : 'RAbbitDen could not confirm that PPSSPP started this game and closed normally.';

  return (
    <section className={sourceFormat === 'zip' ? 'ppsspp-play' : 'detail-section ppsspp-play'}>
      <h4>PPSSPP</h4>
      <p>This session discards saves and keeps RetroAchievements tracking off.</p>
      <div className="ra-check-actions">
        <Button
          type="button"
          size="sm"
          disabled={pending || checking || savedPath === undefined}
          focusableWhenDisabled
          onClick={() => {
            if (
              savedPath !== undefined &&
              !queryClient.isMutating({ mutationKey: playKey }) &&
              !queryClient.isMutating({ mutationKey: checkKey, exact: true })
            )
              play.mutate(savedPath);
          }}
        >
          {savedPath ? 'Play' : 'Play PSP homebrew'}
        </Button>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={checking || ownPending}
          focusableWhenDisabled
          onClick={() => {
            if (
              !queryClient.isMutating({ mutationKey: checkKey, exact: true }) &&
              !queryClient.isMutating({ mutationKey, exact: true })
            )
              check.mutate();
          }}
        >
          {checking ? 'Checking PSP homebrew…' : 'Check PSP homebrew'}
        </Button>
        <Link to="/emulators" hash="ppsspp-setup" className="text-button small">
          {savedPath === null ? 'Set up PPSSPP' : 'PPSSPP setup'}
        </Link>
      </div>
      <div className="ppsspp-play-status" role="status">
        {!checking && checkOutcome?.error && <p>{pspActionError(checkOutcome.error)}</p>}
        {!checking && checkOutcome?.receipt === null && !checkOutcome.error && (
          <p>PSP homebrew checks are unavailable.</p>
        )}
        {!checking && checkReceipt && checkedSourceSha256 === sourceSha256 && (
          <>
            <p>PSP homebrew checked.</p>
            <dl className="detail-facts">
              <div>
                <dt>Checked homebrew SHA-256</dt>
                <dd className="fingerprint">{checkReceipt.homebrewSha256}</dd>
              </div>
              {checkReceipt.archiveSha256 && (
                <div>
                  <dt>Checked ZIP SHA-256</dt>
                  <dd className="fingerprint">{checkReceipt.archiveSha256}</dd>
                </div>
              )}
            </dl>
          </>
        )}
      </div>
      <div className="ppsspp-play-status" role="status">
        {status}
        {!savedPackage.isFetching && savedPackage.error && (
          <p className="recovery-error">
            {savedPath === undefined
              ? `Could not read the saved PPSSPP ${name}. `
              : `Could not reload the saved PPSSPP ${name}. `}
            {errorMessage(savedPackage.error)} Open PPSSPP setup to reload it.
          </p>
        )}
        {!pending && receipt?.cleanupPending && (
          <p>RAbbitDen could not confirm cleanup of all temporary session files.</p>
        )}
      </div>
      {!pending && session && (
        <details className="ra-session-receipt">
          <summary>Session details</summary>
          <dl className="detail-facts">
            <div>
              <dt>PPSSPP version</dt>
              <dd>{session.version}</dd>
            </div>
            <div>
              <dt>PPSSPP package SHA-256</dt>
              <dd className="fingerprint">{session.packageSha256}</dd>
            </div>
            <div>
              <dt>Homebrew SHA-256</dt>
              <dd className="fingerprint">{session.homebrewSha256}</dd>
            </div>
            {session.archiveSha256 && (
              <div>
                <dt>Game ZIP SHA-256</dt>
                <dd className="fingerprint">{session.archiveSha256}</dd>
              </div>
            )}
            {typeof session.exitCode === 'number' && (
              <div>
                <dt>Process exit code</dt>
                <dd>{session.exitCode}</dd>
              </div>
            )}
          </dl>
        </details>
      )}
    </section>
  );
}
