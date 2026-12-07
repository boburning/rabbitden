import type { LibraryEntry } from '@rabbitden/contracts';
import {
  keepPreviousData,
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate } from '../lib/format';
import {
  applicationKeys,
  refreshCopyEvidence,
  refreshPreparedCopyHistory,
  type PreparedCopyHistoryClient,
  usePreparedCopyOpening,
} from '../lib/library-queries';

type Recovery = Parameters<PreparedCopyHistoryClient['rebuild']>[3];
type RebuildResult = Awaited<ReturnType<PreparedCopyHistoryClient['rebuild']>>;

function needsOutputCheck(result: RebuildResult | undefined) {
  return (
    result?.state === 'prepared' ||
    result?.state === 'output_exists' ||
    result?.state === 'destination_recorded'
  );
}

function rebuildInstructions(recovery: Recovery) {
  switch (recovery.kind) {
    case 'from_original':
      return 'Rebuild this version from the original file.';
    case 'catalog_bps':
      return 'The app will download the recorded patch from RAPatches.';
    case 'local_nes':
      return (
        'Choose the original ' + recovery.format.toUpperCase() + ' patch to rebuild this version.'
      );
  }
}

function rebuildMessage(result: RebuildResult | undefined) {
  if (result === undefined) return null;
  switch (result?.state) {
    case 'picker_canceled':
      return 'Patch selection canceled.';
    case 'prepared':
      return result.copy.directorySyncError
        ? 'Copy rebuilt. The app could not finish syncing the destination folder.'
        : 'Copy rebuilt. Open it to check it in Library.';
    case 'patch_rejected':
      return result.reason;
    case 'output_exists':
    case 'destination_recorded':
      return 'A file is already at this location. Check it before rebuilding.';
    case 'copy_rejected':
      return result.reason.state === 'copy_changed'
        ? 'The original file changed. Restore the original version before rebuilding.'
        : 'The app could not read the original file. Check it in Library.';
    case 'listing_unverified':
      return 'The saved listing no longer verifies this version.';
    case 'patch_download_failed':
      return result.reason === 'too_large'
        ? 'The RAPatches archive exceeds the download size limit.'
        : 'Could not download the recorded patch from RAPatches. Try again when it is available.';
    case 'patch_not_listed':
      return 'The recorded patch is no longer listed.';
    case 'patch_target_mismatch':
      return 'The downloaded patch did not produce the recorded version.';
    case 'patch_reference_changed':
      return 'The saved patch listing changed. This version needs its original patch.';
    case 'invalid_output_extension':
    case 'invalid_output_extensions':
    case 'patch_listings_unverified':
    case 'patch_selection_required':
    case undefined:
      return 'The app could not rebuild this prepared copy.';
  }
}

export function PreparedCopyHistory({
  clientId,
  entry,
  service,
  onOpened,
}: {
  clientId: string;
  entry: LibraryEntry;
  service: PreparedCopyHistoryClient;
  onOpened: (entry: LibraryEntry) => void;
}) {
  const disclosure = useRef<HTMLDetailsElement>(null);
  const summary = useRef<HTMLElement>(null);
  const openAction = useRef<HTMLButtonElement>(null);
  const locateAction = useRef<HTMLButtonElement>(null);
  const rebuildAction = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  type Cursor = Parameters<PreparedCopyHistoryClient['list']>[1];
  const [before, setBefore] = useState<Cursor>(null);
  const cache = useQueryClient();
  const queryKey = applicationKeys.preparedCopyHistory(clientId, entry.id);
  const mutationKey = ['open-preparation-receipt', clientId, entry.id, entry.sha256];
  const busy = useIsMutating({ mutationKey }) > 0;
  const history = useQuery({
    queryKey: [...queryKey, before],
    queryFn: () => service.list(entry.id, before),
    placeholderData: keepPreviousData,
    enabled: open,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const opening = usePreparedCopyOpening(
    clientId,
    mutationKey,
    (output: string) => service.open(entry.id, entry.sha256, output),
    (copy) => {
      if (disclosure.current?.open) onOpened(copy);
    },
  );
  const rebuild = useMutation({
    mutationKey: [...mutationKey, 'rebuild'],
    mutationFn: ({ output, recovery }: { output: string; recovery: Recovery }) =>
      service.rebuild(entry.id, entry.sha256, output, recovery),
    onSuccess: (result) => {
      if (needsOutputCheck(result) && document.activeElement === rebuildAction.current) {
        openAction.current?.focus({ preventScroll: true });
      }
    },
    networkMode: 'always',
    retry: false,
  });
  const missingOutput = opening.data?.state === 'output_missing' ? opening.variables : undefined;
  const location = useQuery({
    queryKey: [...queryKey, 'location', missingOutput, opening.submittedAt],
    queryFn: missingOutput ? () => service.status(entry.id, missingOutput) : skipToken,
    enabled: open,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const binding = location.data?.recordedOutput === missingOutput ? location.data : undefined;
  const registration = binding?.registeredCopy;
  const extension = registration?.locateExtension;
  const relink = useMutation({
    mutationKey: [...mutationKey, 'locate'],
    mutationFn: (request: Parameters<PreparedCopyHistoryClient['locate']>) =>
      service.locate(...request),
    onSuccess: async (result) => {
      if (!result) return;
      if (locateAction.current === document.activeElement) {
        openAction.current?.focus({ preventScroll: true });
      }
      opening.reset();
      await Promise.all([
        refreshCopyEvidence(cache, clientId),
        refreshPreparedCopyHistory(cache, clientId, entry.id),
      ]);
    },
    networkMode: 'always',
    retry: false,
  });
  const rebuildFeedback = rebuild.error
    ? errorMessage(rebuild.error)
    : rebuildMessage(rebuild.data);
  const relinkFeedback = relink.isPending
    ? 'Locating the prepared copy…'
    : relink.error
      ? errorMessage(relink.error)
      : relink.data
        ? 'Copy located. Open it to check it in Library.'
        : 'File selection canceled.';
  const page = history.data;
  const next = page?.nextBefore;
  const navigating = history.isFetching;
  const changePage = (cursor: Cursor) => {
    opening.reset();
    rebuild.reset();
    relink.reset();
    setBefore(cursor);
  };

  return (
    <details
      ref={disclosure}
      className="detail-section"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary ref={summary}>Prepared copies</summary>
      {open && (
        <div className="ra-save-history">
          <div role="status">{navigating ? 'Loading prepared copies…' : null}</div>
          {history.isError && (
            <>
              <p role="alert">Could not load prepared copies. {errorMessage(history.error)}</p>
              <Button
                type="button"
                variant="secondary"
                onClick={(event) => {
                  if (event.currentTarget === document.activeElement) {
                    summary.current?.focus({ preventScroll: true });
                  }
                  void history.refetch();
                }}
              >
                Reload prepared copies
              </Button>
            </>
          )}
          {history.isSuccess && page === null && (
            <p>Prepared copies are unavailable on this device.</p>
          )}
          {history.isSuccess && page?.copies.length === 0 && (
            <p>No prepared copies to open here.</p>
          )}
          {!!page?.copies.length && (
            <ul className="detail-history-list" aria-label="Prepared copies">
              {page.copies.map((copy) => {
                const path = copy.relocatedOutput ?? copy.output;
                const isMissing = copy.output === missingOutput;
                const recovery = isMissing ? copy.recovery : null;
                const needsCheck =
                  rebuild.variables?.output === copy.output && needsOutputCheck(rebuild.data);
                const showLocation = isMissing && !needsCheck;
                return (
                  <li key={copy.output}>
                    <strong className="path-text">{folderName(path)}</strong>
                    <p>
                      {copy.listingTitle} · {formatDate(copy.recordedAt)}
                    </p>
                    <p className="path-text">{displayPath(path)}</p>
                    {copy.sourceSha256 === entry.sha256 ? (
                      <Button
                        ref={isMissing ? openAction : undefined}
                        type="button"
                        variant="secondary"
                        aria-label={`Open prepared copy ${displayPath(path)}`}
                        disabled={busy || history.isPlaceholderData}
                        focusableWhenDisabled
                        onClick={() => {
                          if (cache.isMutating({ mutationKey })) return;
                          rebuild.reset();
                          relink.reset();
                          opening.mutate(copy.output);
                        }}
                      >
                        Open prepared copy
                      </Button>
                    ) : (
                      <p>Prepared for an earlier source version.</p>
                    )}
                    <div role="status">
                      {!needsCheck &&
                        opening.variables === copy.output &&
                        (opening.isPending ? 'Checking prepared copy…' : opening.status)}
                    </div>
                    {showLocation && location.isFetching && (
                      <p role="status">Checking the saved location…</p>
                    )}
                    {showLocation && location.isError && (
                      <>
                        <p role="alert">
                          Could not check the saved location. {errorMessage(location.error)}
                        </p>
                        <Button
                          type="button"
                          variant="link"
                          onClick={(event) => {
                            if (event.currentTarget === document.activeElement) {
                              openAction.current?.focus({ preventScroll: true });
                            }
                            void location.refetch();
                          }}
                        >
                          Retry location check
                        </Button>
                      </>
                    )}
                    {showLocation &&
                      registration &&
                      !registration.storedFingerprintMatchesReceipt && (
                        <p>
                          The registered copy has a different fingerprint. Check that copy in
                          Library.
                        </p>
                      )}
                    {showLocation &&
                      binding &&
                      registration?.storedFingerprintMatchesReceipt &&
                      extension && (
                        <Button
                          ref={locateAction}
                          type="button"
                          variant="secondary"
                          disabled={
                            busy ||
                            !location.isSuccess ||
                            location.isFetching ||
                            history.isPlaceholderData
                          }
                          focusableWhenDisabled
                          onClick={() => {
                            if (
                              cache.isMutating({ mutationKey }) ||
                              !location.isSuccess ||
                              location.isFetching
                            )
                              return;
                            rebuild.reset();
                            relink.mutate([
                              {
                                sourceCopyId: entry.id,
                                recordedOutput: copy.output,
                                receiptSha256: binding.receiptSha256,
                                copyId: registration.copyId,
                                outputSha256: binding.outputSha256,
                                registeredPath: registration.path,
                              },
                              extension,
                            ]);
                          }}
                        >
                          Locate prepared copy
                        </Button>
                      )}
                    {relink.variables?.[0].recordedOutput === copy.output && (
                      <div role="status">{relinkFeedback}</div>
                    )}
                    {recovery && !needsCheck && (
                      <>
                        <p>{rebuildInstructions(recovery)}</p>
                        <Button
                          ref={rebuildAction}
                          type="button"
                          variant="secondary"
                          disabled={busy || history.isPlaceholderData}
                          focusableWhenDisabled
                          onClick={() => {
                            if (!cache.isMutating({ mutationKey })) {
                              rebuild.mutate({ output: copy.output, recovery });
                            }
                          }}
                        >
                          Rebuild copy
                        </Button>
                      </>
                    )}
                    <div role="status">
                      {rebuild.variables?.output === copy.output &&
                        (rebuild.isPending ? 'Preparing to rebuild this copy…' : rebuildFeedback)}
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
          {(before || next) && (
            <div className="ra-check-actions">
              <Button
                type="button"
                variant="secondary"
                disabled={busy || navigating || !before}
                focusableWhenDisabled
                onClick={() => changePage(null)}
              >
                Newest prepared copies
              </Button>
              <Button
                type="button"
                variant="secondary"
                disabled={busy || navigating || !next}
                focusableWhenDisabled
                onClick={() => {
                  if (next) changePage(next);
                }}
              >
                Older prepared copies
              </Button>
            </div>
          )}
        </div>
      )}
    </details>
  );
}
