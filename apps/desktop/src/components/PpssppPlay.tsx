import type { PpssppPackage } from '@rabbitden/contracts';
import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath } from '../lib/format';
import {
  pspHomebrewCheckOptions,
  savedPpssppPackageOptions,
  type PpssppPlayClient,
  type PspHomebrewCheckOutcome,
  type PspHomebrewSourceFormat,
} from '../lib/library-queries';
import { ppssppPackages } from '../lib/ppsspp-package';
import { LaunchRequestCopy } from './LaunchRequestCopy';
import { LaunchReviewSheet } from './LaunchReviewSheet';

type PlayRequest = {
  copyId: string;
  sourceSha256: string;
  fileName: string;
  packagePath: string;
};

type PlayOutcome = {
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
  fileName,
  sourceSha256,
  sourceFormat,
  checkOutcome,
}: {
  clientId: string;
  service: PpssppPlayClient;
  format: PpssppPackage;
  copyId: string;
  fileName: string;
  sourceSha256: string;
  sourceFormat: PspHomebrewSourceFormat;
  checkOutcome: PspHomebrewCheckOutcome | null;
}) {
  const { name } = ppssppPackages[format];
  const [review, setReview] = useState<PlayRequest | null>(null);
  const confirmedRequest = useRef<PlayRequest | null>(null);
  const playAction = useRef<HTMLButtonElement>(null);
  const reviewOrigin = useRef<HTMLElement | null>(null);
  const queryClient = useQueryClient();
  const savedPackage = useQuery(savedPpssppPackageOptions(clientId, service));
  const savedPath = savedPackage.data;
  const waitingForSetup = savedPath === undefined && !savedPackage.isError;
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
  const chooseKey = [...mutationKey, 'choose-package'] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const pending = useIsMutating({ mutationKey: playKey }) > 0;
  const ownPending = useIsMutating({ mutationKey, exact: true }) > 0;
  const choosing = useIsMutating({ mutationKey: chooseKey, exact: true }) > 0;
  const openReview = (packagePath: string) =>
    setReview({ copyId, sourceSha256, fileName, packagePath });
  const choosePackage = useMutation({
    mutationKey: chooseKey,
    mutationFn: () => service.choosePackage(format),
    onSuccess: (path) => {
      if (path) openReview(path);
    },
    networkMode: 'always',
    retry: false,
  });
  // Keep the result for this observation when the player closes and reopens File details.
  const outcome = useQuery<PlayOutcome>({ queryKey: outcomeKey, queryFn: skipToken });
  const play = useMutation({
    mutationKey,
    mutationFn: (request: PlayRequest) =>
      service.play(request.copyId, request.sourceSha256, request.packagePath),
    onSettled: (result, error) => {
      queryClient.setQueryData<PlayOutcome>(outcomeKey, { result, error });
      if (copyChanged(error)) queryClient.setQueryData(checkKey, null);
    },
    networkMode: 'always',
    retry: false,
  });
  const result = outcome.data?.result;
  const error = outcome.data?.error;
  const receipt = result?.state === 'returned' ? result.receipt : null;
  const session = receipt?.session;
  const checkReceipt = checkOutcome?.receipt;
  const checkedSourceSha256 =
    sourceFormat === 'zip' ? checkReceipt?.archiveSha256 : checkReceipt?.homebrewSha256;
  let status = '';
  if (ownPending) status = 'Close PPSSPP when you finish playing.';
  else if (choosing) status = `Choose a PPSSPP ${name} for this session.`;
  else if (pending) status = 'A PPSSPP play request is in progress.';
  else if (savedPackage.isPending) status = 'Opening saved PPSSPP setup…';
  else if (choosePackage.error) status = errorMessage(choosePackage.error);
  else if (error) status = pspActionError(error);
  else if (result?.state === 'unavailable')
    status = 'Temporary PPSSPP play is unavailable on this device.';
  else if (receipt)
    status = receipt.completed
      ? 'PPSSPP started this game and closed.'
      : 'RAbbitDen could not confirm that PPSSPP started this game and closed normally.';
  const canStart = () =>
    !queryClient.isMutating({ mutationKey: playKey }) &&
    !queryClient.isMutating({ mutationKey: checkKey, exact: true });

  function reviewFrom(trigger: HTMLElement, packagePath?: string | null) {
    if (!canStart()) return;
    reviewOrigin.current = trigger;
    if (!packagePath) {
      choosePackage.mutate();
      return;
    }
    choosePackage.reset();
    openReview(packagePath);
  }

  return (
    <section className={sourceFormat === 'zip' ? 'ppsspp-play' : 'detail-section ppsspp-play'}>
      <h4>PPSSPP</h4>
      <p>This session discards saves and keeps RetroAchievements tracking off.</p>
      <div className="ra-check-actions">
        <Button
          ref={playAction}
          type="button"
          size="sm"
          disabled={pending || checking || waitingForSetup}
          focusableWhenDisabled
          onClick={(event) => {
            if (!waitingForSetup) reviewFrom(event.currentTarget, savedPath);
          }}
        >
          {savedPath ? 'Play' : 'Choose PPSSPP and review'}
        </Button>
        {savedPath && (
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={pending || checking}
            focusableWhenDisabled
            onClick={(event) => reviewFrom(event.currentTarget)}
          >
            Choose PPSSPP for this session
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={checking || ownPending || choosing}
          focusableWhenDisabled
          onClick={() => {
            if (
              !queryClient.isMutating({ mutationKey: checkKey, exact: true }) &&
              !queryClient.isMutating({ mutationKey })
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
      <LaunchReviewSheet
        open={review !== null}
        title="Review PPSSPP launch"
        description="This session uses a temporary memory stick. Your original game and saves stay in place."
        startLabel="Start PPSSPP"
        startDisabled={pending || checking}
        finalFocus={() =>
          reviewOrigin.current?.isConnected ? reviewOrigin.current : playAction.current
        }
        onDismiss={() => {
          confirmedRequest.current = null;
          setReview(null);
        }}
        onClosed={() => {
          const confirmed = confirmedRequest.current;
          confirmedRequest.current = null;
          if (confirmed && canStart()) play.mutate(confirmed);
        }}
        onStart={() => {
          if (!review || !canStart()) return;
          confirmedRequest.current = review;
          setReview(null);
        }}
      >
        {review && (
          <dl className="detail-facts">
            <LaunchRequestCopy
              fileName={review.fileName}
              copyId={review.copyId}
              sourceSha256={review.sourceSha256}
            />
            <div>
              <dt>Save choice</dt>
              <dd>Start fresh and discard save changes</dd>
            </div>
            <div>
              <dt>Emulator</dt>
              <dd>PPSSPP</dd>
            </div>
            <div>
              <dt>{name}</dt>
              <dd className="fingerprint">
                <bdi>{displayPath(review.packagePath)}</bdi>
              </dd>
            </div>
            <div>
              <dt>RetroAchievements mode</dt>
              <dd>Tracking off</dd>
            </div>
            <div>
              <dt>Achievement sets</dt>
              <dd>None requested</dd>
            </div>
            <div>
              <dt>Emulator account</dt>
              <dd>None used</dd>
            </div>
          </dl>
        )}
      </LaunchReviewSheet>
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
            {errorMessage(savedPackage.error)} Choose a package for this session or open PPSSPP
            setup to reload the saved choice.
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
