import type { LibraryEntry } from '@rabbitden/contracts';
import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Input } from '@/components/ui/input';

import { errorMessage } from '../lib/errors';
import { displayPath, folderName } from '../lib/format';
import {
  type ExportPreparedCopyReceiptClient,
  type NesPatchPreparationClient,
  refreshPreparedCopyHistory,
  usePreparedCopyOpening,
  usePreparedCopyReceiptExport,
} from '../lib/library-queries';

type RaNesPatchResult = Awaited<ReturnType<NesPatchPreparationClient['review']>>;
type RaNesPatchReview = Parameters<NesPatchPreparationClient['save']>[0];
type PatchFormat = Parameters<NesPatchPreparationClient['choosePatch']>[0];
type PatchSelection = { format: PatchFormat; path: string };
type SaveOutcome = { result: RaNesPatchResult | null | undefined; error: Error | null };

function preparationMessage(result: RaNesPatchResult) {
  switch (result.state) {
    case 'ready':
      return null;
    case 'saved':
      return result.directorySyncError
        ? 'Copy created. The app could not finish syncing the destination folder.'
        : result.openRequest
          ? 'Cartridge copy saved.'
          : 'Cartridge copy saved. Scan its folder to add it to Library.';
    case 'copy_rejected':
      if (result.reason.state === 'copy_changed') {
        return 'The source file changed. Scan its folder again before reviewing the patch.';
      }
      if (result.reason.state === 'copy_unavailable') {
        return 'The source file is unavailable. Check its folder and scan again.';
      }
      return 'The app could not read a supported NES/Famicom cartridge from this file.';
    case 'patch_rejected':
      return result.reason;
    case 'listing_unverified':
      return 'The patched cartridge does not match a unique saved listing for that page.';
    case 'review_changed':
      return 'The patch or saved listing changed. Review the patch again.';
    case 'output_exists':
      return 'A file already exists at that destination. Choose a new filename.';
    case 'destination_recorded':
      return 'An earlier preparation uses this location. Choose a different filename or folder.';
    case 'invalid_output_extension':
      return 'Choose a filename that ends in .nes.';
    case 'unsupported_platform':
      return 'This desktop build cannot prepare an NES patch.';
  }
}

export function NesPatchPreparation({
  clientId,
  copyId,
  sourceSha256,
  service,
  exportReceipt,
  onOpened,
}: {
  clientId: string;
  copyId: string;
  sourceSha256: string;
  service: NesPatchPreparationClient;
  exportReceipt: ExportPreparedCopyReceiptClient | undefined;
  onOpened: ((entry: LibraryEntry) => void) | undefined;
}) {
  const id = useId();
  const queryClient = useQueryClient();
  const mutationKey = ['prepare-nes-patch', clientId, copyId, sourceSha256] as const;
  const saveKey = [...mutationKey, 'save'] as const;
  const outcomeKey = [...mutationKey, 'outcome'] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const saving = useIsMutating({ mutationKey: saveKey, exact: true }) > 0;
  const outcome = useQuery<SaveOutcome | null>({ queryKey: outcomeKey, queryFn: skipToken });
  const [open, setOpen] = useState(saving || !!outcome.data);
  const [page, setPage] = useState('');
  const [patch, setPatch] = useState<PatchSelection | null>(null);
  const [ipsSourceSha256, setIpsSourceSha256] = useState('');
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const disclosure = useRef<HTMLDetailsElement>(null);
  const openCopy = usePreparedCopyOpening(clientId, mutationKey, service.open, (entry) => {
    if (disclosure.current?.isConnected && disclosure.current.open) onOpened?.(entry);
  });
  const exporting = usePreparedCopyReceiptExport(mutationKey, exportReceipt);
  const clearOutcome = () => {
    openCopy.reset();
    exporting.reset();
    queryClient.setQueryData(outcomeKey, null);
  };
  const check = useMutation({
    mutationKey,
    mutationFn: ({
      pageId,
      selection,
      expectedSourceSha256,
    }: {
      pageId: number;
      selection: PatchSelection;
      expectedSourceSha256: string;
    }) =>
      service.review(
        copyId,
        sourceSha256,
        pageId,
        selection.path,
        ...(selection.format === 'ips' ? ([expectedSourceSha256] as const) : ([] as const)),
      ),
    networkMode: 'always',
    retry: false,
  });
  const save = useMutation({
    mutationKey: saveKey,
    mutationFn: (selection: { review: RaNesPatchReview; patch: string }) =>
      service.save(selection.review, selection.patch),
    networkMode: 'always',
    // The publication can finish after the selected file's details close.
    onSettled: (result, error) => {
      if (result || error) queryClient.setQueryData<SaveOutcome>(outcomeKey, { result, error });
      if (result?.state === 'saved') void refreshPreparedCopyHistory(queryClient, clientId, copyId);
    },
    retry: false,
  });
  const choose = useMutation({
    mutationKey,
    mutationFn: (format: PatchFormat) => service.choosePatch(format),
    networkMode: 'always',
    onSuccess: (path, format) => {
      if (!path) return;
      setPatch({ path, format });
      setIpsSourceSha256('');
      check.reset();
      clearOutcome();
    },
    retry: false,
  });
  const review = check.data?.state === 'ready' ? check.data.review : null;
  const saveResult = saving ? undefined : outcome.data?.result;
  const saved = saveResult?.state === 'saved' ? saveResult : null;
  const requiresReview =
    saveResult?.state === 'review_changed' ||
    saveResult?.state === 'copy_rejected' ||
    saveResult?.state === 'patch_rejected';
  const result = saveResult ?? check.data;
  const error = choose.error ?? (saving ? null : outcome.data?.error) ?? check.error;
  const message = error ? errorMessage(error) : result ? preparationMessage(result) : null;

  useEffect(() => {
    const heading = reviewHeading.current;
    if (review && heading && disclosure.current?.open) {
      heading.focus({ preventScroll: true });
      heading.scrollIntoView({ block: 'center' });
    }
  }, [review]);

  return (
    <details
      ref={disclosure}
      className="cartridge-patch"
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Prepare a patched NES copy</summary>
      <form
        className="cartridge-patch-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (!patch || queryClient.isMutating({ mutationKey })) return;
          clearOutcome();
          choose.reset();
          check.mutate({
            pageId: Number(page),
            selection: patch,
            expectedSourceSha256: ipsSourceSha256,
          });
        }}
      >
        <label htmlFor={id}>RetroAchievements game page ID</label>
        <p id={`${id}-hint`}>
          Use the number in the game page address. Its Supported Game Hashes listing must be
          imported.
        </p>
        <Input
          id={id}
          type="number"
          min={1}
          max={4294967295}
          required
          aria-describedby={`${id}-hint`}
          value={page}
          readOnly={busy}
          onChange={(event) => {
            setPage(event.currentTarget.value);
            check.reset();
            choose.reset();
            clearOutcome();
          }}
        />
        <div className="ra-check-actions">
          {(['bps', 'ips'] as const).map((format) => (
            <Button
              key={format}
              size="sm"
              type="button"
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                if (!queryClient.isMutating({ mutationKey })) choose.mutate(format);
              }}
            >
              Choose {format.toUpperCase()} patch
            </Button>
          ))}
          {patch && <span>{folderName(patch.path)}</span>}
        </div>
        {patch?.format === 'ips' && (
          <>
            <label htmlFor={`${id}-ips-source`}>Expected source SHA-256</label>
            <p id={`${id}-ips-hint`}>
              Use the fingerprint of the decoded NES image this patch was made for, including its
              iNES header.
            </p>
            <Input
              id={`${id}-ips-source`}
              type="text"
              required
              pattern="[0-9a-fA-F]{64}"
              spellCheck={false}
              autoCapitalize="none"
              aria-describedby={`${id}-ips-hint`}
              value={ipsSourceSha256}
              readOnly={busy}
              onChange={(event) => {
                setIpsSourceSha256(event.currentTarget.value.trim());
                check.reset();
                choose.reset();
                clearOutcome();
              }}
            />
          </>
        )}
        <Button type="submit" size="sm" disabled={!patch || busy} focusableWhenDisabled>
          Review patch
        </Button>
        {busy && (
          <IndeterminateProgress
            label={
              choose.isPending
                ? 'Choosing a patch'
                : openCopy.isPending
                  ? 'Checking prepared copy'
                  : saving
                    ? 'Saving cartridge copy'
                    : exporting.isExporting
                      ? 'Exporting preparation receipt'
                      : 'Checking patch'
            }
          />
        )}
        {review && patch && (
          <div className="cartridge-patch-review">
            <h5 tabIndex={-1} ref={reviewHeading}>
              Review patched copy
            </h5>
            <dl className="detail-facts">
              {review.ipsSourceSha256 && (
                <div>
                  <dt>Expected source SHA-256</dt>
                  <dd className="fingerprint">{review.ipsSourceSha256}</dd>
                </div>
              )}
              <div>
                <dt>Matches saved listing</dt>
                <dd>
                  {review.listingTitle} · page {review.pageGameId}
                </dd>
              </div>
              <div>
                <dt>Output RetroAchievements hash</dt>
                <dd className="fingerprint">{review.raHash}</dd>
              </div>
              <div>
                <dt>Output SHA-256 fingerprint</dt>
                <dd className="fingerprint">{review.outputSha256}</dd>
              </div>
            </dl>
            <Button
              type="button"
              size="sm"
              disabled={busy || requiresReview || !!saved}
              focusableWhenDisabled
              onClick={() => {
                if (!queryClient.isMutating({ mutationKey })) {
                  save.mutate({ review, patch: patch.path });
                }
              }}
            >
              Save prepared copy
            </Button>
          </div>
        )}
        <div className="cartridge-patch-status" role="status">
          {message && <p>{message}</p>}
          {saved && <p className="path-text">{displayPath(saved.output)}</p>}
          {openCopy.status && <p>{openCopy.status}</p>}
          {exporting.status && <p>{exporting.status}</p>}
          {exporting.data && <p className="path-text">{displayPath(exporting.data.output)}</p>}
        </div>
        {saved && (saved.openRequest || exportReceipt) && (
          <div className="ra-check-actions">
            {saved.openRequest && (
              <Button
                type="button"
                size="sm"
                disabled={busy}
                focusableWhenDisabled
                onClick={() => {
                  if (saved.openRequest && !queryClient.isMutating({ mutationKey }))
                    openCopy.mutate(saved.openRequest);
                }}
              >
                Open prepared copy
              </Button>
            )}
            {exportReceipt && (
              <Button
                type="button"
                size="sm"
                variant="link"
                disabled={busy}
                focusableWhenDisabled
                onClick={() => {
                  if (!queryClient.isMutating({ mutationKey })) exporting.mutate(saved.copy);
                }}
              >
                {exporting.isExporting ? 'Exporting receipt…' : 'Export receipt'}
              </Button>
            )}
          </div>
        )}
      </form>
    </details>
  );
}
