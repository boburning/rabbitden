import type { LibraryEntry, RaListingMatch } from '@rabbitden/contracts';
import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';

import { errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate } from '../lib/format';
import {
  type CatalogPatchPreparationClient,
  type ExportPreparedCopyReceiptClient,
  refreshPreparedCopyHistory,
  usePreparedCopyOpening,
  usePreparedCopyReceiptExport,
} from '../lib/library-queries';

type ReviewResult = NonNullable<Awaited<ReturnType<CatalogPatchPreparationClient['review']>>>;
type ReadyReview = Extract<ReviewResult, { state: 'ready' }>;
type SaveResult = NonNullable<Awaited<ReturnType<CatalogPatchPreparationClient['save']>>>;
type SaveOutcome = { result: SaveResult | null | undefined; error: Error | null };
type ReviewPage = {
  pageId: number;
  captureSha256: string | undefined;
  targetRaHash?: string;
};

function listingCaptureChanged(
  result: ReviewResult | null | undefined,
  expectedCapture: string | undefined,
) {
  return (
    expectedCapture !== undefined &&
    result?.state === 'ready' &&
    result.review.listingCaptureSha256 !== expectedCapture
  );
}

function copyRefusal(reason: string) {
  if (reason === 'copy_changed')
    return 'The source file changed. Rescan its folder and review the patch again.';
  if (reason === 'copy_unavailable')
    return 'The source file is unavailable. Check its folder and scan again.';
  return 'The app could not read a supported cartridge from the source file.';
}

function preparationMessage(result: ReviewResult | SaveResult) {
  switch (result.state) {
    case 'ready':
      return null;
    case 'prepared':
      return result.copy.directorySyncError
        ? 'The app could not finish syncing the destination folder.'
        : 'The source and its saves are kept. The prepared copy has its own saves.';
    case 'copy_rejected':
      return copyRefusal(result.reason.state);
    case 'patch_not_listed':
      return 'The saved catalog has no downloadable patch for this game page.';
    case 'patch_selection_required':
      return null;
    case 'patch_target_unavailable':
      return 'This patch target is unavailable. Find listed patches again.';
    case 'listing_unverified':
    case 'patch_listings_unverified':
      return 'The target does not match a saved Supported Game Hashes listing. Check the saved listing and review again.';
    case 'patch_reference_changed':
      return 'The saved patch listing changed. Review the patch again.';
    case 'patch_download_failed':
      if (result.reason === 'rate_limited') return 'RAPatches limited downloads. Try again later.';
      if (result.reason === 'too_large')
        return 'The RAPatches archive exceeds the download size limit.';
      return 'Could not download the patch from RAPatches. Check the listing and try again.';
    case 'patch_target_mismatch':
      return 'The patched copy did not produce the listed RetroAchievements hash.';
    case 'patch_rejected':
      return result.reason;
    case 'output_exists':
      return 'A file already exists at that destination. Choose a new filename.';
    case 'destination_recorded':
      return 'An earlier preparation uses this location. Choose a different filename or folder.';
    case 'invalid_output_extension':
      return `Choose a filename that ends in .${result.expected}.`;
    case 'invalid_output_extensions':
      return `Use one of these extensions for the output filename. ${result.allowed.map((extension) => `.${extension}`).join(', ')}.`;
  }
}

export function CatalogPatchPreparation({
  clientId,
  copyId,
  sourceSha256,
  systemId,
  service,
  exportReceipt,
  suggestedListing,
  refreshListing,
  onOpened,
}: {
  clientId: string;
  copyId: string;
  sourceSha256: string;
  systemId: number;
  service: CatalogPatchPreparationClient;
  exportReceipt: ExportPreparedCopyReceiptClient | undefined;
  suggestedListing: RaListingMatch | undefined;
  refreshListing: (() => void) | undefined;
  onOpened: (entry: LibraryEntry) => void;
}) {
  const id = useId();
  const cache = useQueryClient();
  const key = ['catalog-patch', clientId, copyId, sourceSha256] as const;
  const saveKey = [...key, 'save'] as const;
  const outcomeKey = [...key, 'outcome'] as const;
  const busy = useIsMutating({ mutationKey: key }) > 0;
  const saving = useIsMutating({ mutationKey: saveKey, exact: true }) > 0;
  const outcome = useQuery<SaveOutcome | null>({ queryKey: outcomeKey, queryFn: skipToken });
  const [open, setOpen] = useState(saving || !!outcome.data);
  const [pageOverride, setPageOverride] = useState<string>();
  const [selectedTargetHash, setSelectedTargetHash] = useState('');
  const [reviewInvalidated, setReviewInvalidated] = useState(false);
  const automaticListing = pageOverride === undefined ? suggestedListing : undefined;
  const page = pageOverride ?? automaticListing?.pageGameId.toString() ?? '';
  const target = { pageId: Number(page), captureSha256: automaticListing?.captureSha256 };
  const disclosure = useRef<HTMLDetailsElement>(null);
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const findButton = useRef<HTMLButtonElement>(null);
  const targetSelect = useRef<HTMLSelectElement>(null);
  const targetPicker = useRef<HTMLDivElement>(null);
  const reviewFocusOrigin = useRef<Element | null>(null);
  const setTargetPicker = useCallback((picker: HTMLDivElement | null) => {
    const active = document.activeElement;
    if (!picker && targetPicker.current?.contains(active) && findButton.current?.isConnected) {
      findButton.current.focus();
      if (reviewFocusOrigin.current === active) reviewFocusOrigin.current = findButton.current;
    }
    targetPicker.current = picker;
  }, []);
  const saveButton = useRef<HTMLButtonElement>(null);
  const setSaveButton = useCallback((button: HTMLButtonElement | null) => {
    if (!button && document.activeElement === saveButton.current && findButton.current?.isConnected)
      findButton.current.focus();
    saveButton.current = button;
  }, []);
  const receiptHeading = useRef<HTMLHeadingElement>(null);
  const exporting = usePreparedCopyReceiptExport(key, exportReceipt);
  const clearOutcome = () => {
    cache.setQueryData(outcomeKey, null);
    exporting.reset();
  };
  const check = useMutation({
    mutationKey: key,
    mutationFn: ({ pageId, targetRaHash }: ReviewPage) =>
      service.review(
        copyId,
        sourceSha256,
        systemId,
        pageId,
        ...(targetRaHash !== undefined ? ([targetRaHash] as const) : ([] as const)),
      ),
    onSuccess: (result, request) => {
      if (listingCaptureChanged(result, request.captureSha256)) refreshListing?.();
    },
    networkMode: 'always',
    retry: false,
  });
  const save = useMutation({
    mutationKey: saveKey,
    mutationFn: ({ review, outputExtensions }: ReadyReview) =>
      service.save(review, outputExtensions),
    onSettled: (result, error) => {
      if (result || error) cache.setQueryData<SaveOutcome>(outcomeKey, { result, error });
      if (result?.state === 'prepared') void refreshPreparedCopyHistory(cache, clientId, copyId);
    },
    networkMode: 'always',
    retry: false,
  });
  const openCopy = usePreparedCopyOpening(clientId, key, service.open, (entry) => {
    if (disclosure.current?.isConnected && disclosure.current.open) onOpened(entry);
  });
  const currentCheck =
    check.variables?.pageId === target.pageId &&
    check.variables.captureSha256 === target.captureSha256;
  const invalidateReview =
    check.variables !== undefined &&
    (!currentCheck || listingCaptureChanged(check.data, check.variables.captureSha256));
  const checked = invalidateReview ? undefined : check.data;
  const review = checked?.state === 'ready' ? checked : null;
  const targetHashes =
    checked?.state === 'patch_selection_required' ? checked.targetRaHashes : undefined;
  const savedResult = saving ? null : outcome.data?.result;
  const result = savedResult ?? checked;
  const error = (saving ? null : outcome.data?.error) ?? (invalidateReview ? null : check.error);
  const message = error
    ? errorMessage(error)
    : result
      ? preparationMessage(result)
      : reviewInvalidated || invalidateReview
        ? 'The verified listing changed. Find the patch again.'
        : null;
  const saved = savedResult?.state === 'prepared' ? savedResult.copy : null;
  const needsReview =
    savedResult?.state === 'copy_rejected' ||
    savedResult?.state === 'listing_unverified' ||
    savedResult?.state === 'patch_reference_changed';
  const resetCheck = check.reset;

  function findPatch(targetRaHash?: string) {
    if (cache.isMutating({ mutationKey: key })) return;
    reviewFocusOrigin.current = document.activeElement;
    clearOutcome();
    openCopy.reset();
    setReviewInvalidated(false);
    if (targetRaHash === undefined) {
      setSelectedTargetHash('');
      check.mutate(target);
    } else {
      check.mutate({ ...target, targetRaHash });
    }
  }

  useLayoutEffect(() => {
    if (invalidateReview) {
      resetCheck();
      setReviewInvalidated(true);
    }
  }, [invalidateReview, resetCheck]);

  useEffect(() => {
    const next = targetHashes ? targetSelect.current : review ? reviewHeading.current : null;
    if (next && disclosure.current?.open && document.activeElement === reviewFocusOrigin.current) {
      reviewFocusOrigin.current = null;
      next.focus({ preventScroll: true });
      next.scrollIntoView({ block: 'nearest' });
    }
  }, [check.submittedAt, review, targetHashes]);

  useEffect(() => {
    if (saved && disclosure.current?.open && document.activeElement === saveButton.current) {
      receiptHeading.current?.focus({ preventScroll: true });
      receiptHeading.current?.scrollIntoView({ block: 'nearest' });
    }
  }, [saved]);

  return (
    <details
      ref={disclosure}
      className="cartridge-patch"
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Prepare a listed patch</summary>
      <form
        className="cartridge-patch-form"
        onSubmit={(event) => {
          event.preventDefault();
          findPatch();
        }}
      >
        <label htmlFor={id}>RetroAchievements game page ID</label>
        <p id={`${id}-hint`}>
          {automaticListing
            ? 'This copy’s verified listing supplies the page ID. Enter another game page ID to review a different listing.'
            : 'Use the number in the game page address. Import its Supported Game Hashes listing first.'}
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
            setPageOverride(event.currentTarget.value);
            setSelectedTargetHash('');
            check.reset();
            setReviewInvalidated(false);
            clearOutcome();
            openCopy.reset();
          }}
        />
        <Button
          ref={findButton}
          type="submit"
          size="sm"
          variant="secondary"
          disabled={busy}
          focusableWhenDisabled
        >
          Find listed patch
        </Button>
      </form>
      {busy && (
        <IndeterminateProgress
          label={
            openCopy.isPending
              ? 'Checking prepared copy'
              : saving
                ? 'Preparing cartridge copy'
                : exporting.isExporting
                  ? 'Exporting preparation receipt'
                  : 'Checking saved listings'
          }
        />
      )}
      {targetHashes && (
        <div ref={setTargetPicker} className="cartridge-patch-review cartridge-patch-target">
          <label htmlFor={`${id}-target`}>Patch target hash</label>
          <NativeSelect
            ref={targetSelect}
            id={`${id}-target`}
            value={selectedTargetHash}
            disabled={busy}
            onChange={(event) => setSelectedTargetHash(event.currentTarget.value)}
          >
            <option value="">Choose a target hash</option>
            {targetHashes.map((hash) => (
              <option key={hash} value={hash}>
                {hash}
              </option>
            ))}
          </NativeSelect>
          {selectedTargetHash && (
            <p className="fingerprint cartridge-patch-selected-target" aria-hidden="true">
              {selectedTargetHash}
            </p>
          )}
          <Button
            type="button"
            size="sm"
            disabled={busy || !targetHashes.includes(selectedTargetHash)}
            focusableWhenDisabled
            onClick={() => findPatch(selectedTargetHash)}
          >
            Review selected target
          </Button>
        </div>
      )}
      {review && (
        <div className="cartridge-patch-review">
          <h5 ref={reviewHeading} tabIndex={-1}>
            Review listed patch
          </h5>
          <dl className="detail-facts">
            <div>
              <dt>Listed game</dt>
              <dd>{review.listing.title}</dd>
            </div>
            <div>
              <dt>Target RetroAchievements hash</dt>
              <dd className="fingerprint">{review.review.targetRaHash}</dd>
            </div>
            <div>
              <dt>Patch source</dt>
              <dd>
                {review.patchListing === 'supported_game_files'
                  ? 'Supported Game Files'
                  : 'Supported Game Hashes'}{' '}
                · {formatDate(review.patchSource.capturedAt)}
              </dd>
            </div>
          </dl>
          <p>
            The app will download from RAPatches and save a separate copy if the result matches this
            hash.
          </p>
          <Button
            ref={setSaveButton}
            type="button"
            size="sm"
            disabled={busy || needsReview || !!saved}
            focusableWhenDisabled
            onClick={() => {
              if (!cache.isMutating({ mutationKey: key })) save.mutate(review);
            }}
          >
            Download patch and save copy
          </Button>
        </div>
      )}
      <div role="status" className="cartridge-patch-status">
        {saved && (
          <h5 ref={receiptHeading} tabIndex={-1}>
            Verified copy saved
          </h5>
        )}
        {message && <p>{message}</p>}
        {saved && (
          <dl className="detail-facts">
            <div>
              <dt>Saved file</dt>
              <dd title={displayPath(saved.output)}>{folderName(saved.output)}</dd>
            </div>
            <div>
              <dt>Verified RetroAchievements hash</dt>
              <dd className="fingerprint">{saved.raHash}</dd>
            </div>
          </dl>
        )}
        {openCopy.status && <p>{openCopy.status}</p>}
        {exporting.status && <p>{exporting.status}</p>}
        {exporting.data && <p className="path-text">{displayPath(exporting.data.output)}</p>}
      </div>
      {saved && (!saved.directorySyncError || exportReceipt) && (
        <div className="ra-check-actions">
          {!saved.directorySyncError && (
            <Button
              type="button"
              size="sm"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                if (!cache.isMutating({ mutationKey: key })) openCopy.mutate(saved);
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
                if (!cache.isMutating({ mutationKey: key })) exporting.mutate(saved);
              }}
            >
              {exporting.isExporting ? 'Exporting receipt…' : 'Export receipt'}
            </Button>
          )}
        </div>
      )}
    </details>
  );
}
