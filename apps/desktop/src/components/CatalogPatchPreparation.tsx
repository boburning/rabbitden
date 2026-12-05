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

import { errorMessage } from '../lib/errors';
import { folderName, formatDate } from '../lib/format';
import { type CatalogPatchPreparationClient, refreshCopyEvidence } from '../lib/library-queries';

type ReviewResult = NonNullable<Awaited<ReturnType<CatalogPatchPreparationClient['review']>>>;
type ReadyReview = Extract<ReviewResult, { state: 'ready' }>;
type SaveResult = NonNullable<Awaited<ReturnType<CatalogPatchPreparationClient['save']>>>;
type OpenResult = Awaited<ReturnType<CatalogPatchPreparationClient['open']>>;
type SaveOutcome = { result: SaveResult | null | undefined; error: Error | null };
type ReviewPage = { pageId: number; captureSha256: string | undefined };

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
      return 'Several targets are listed. Use RADen to choose a target hash.';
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
    case 'invalid_output_extension':
      return `Choose a filename that ends in .${result.expected}.`;
    case 'invalid_output_extensions':
      return `Use one of these extensions for the output filename. ${result.allowed.map((extension) => `.${extension}`).join(', ')}.`;
  }
}

function openMessage(result: OpenResult) {
  switch (result?.state) {
    case 'opened':
      return null;
    case 'outside_library_folder':
      return 'This copy is outside the source’s Library folder. Add its folder to Library and check the file.';
    case 'source_changed':
      return 'The source copy changed in Library. Select it again and review the patch.';
    case 'output_changed':
      return 'The prepared file has changed. Check its location or prepare a new copy.';
    case 'listing_changed':
      return 'The saved listing changed. Review the patch again before opening the file.';
    case 'read_limit_exceeded':
      return 'The prepared file exceeds the read limit.';
    case 'location_occupied':
      return 'Library already tracks a different copy at this location. Check that copy in Library.';
    case undefined:
      return 'Opening a prepared copy is unavailable on this device.';
  }
}

export function CatalogPatchPreparation({
  clientId,
  copyId,
  sourceSha256,
  systemId,
  service,
  suggestedListing,
  refreshListing,
  onOpened,
}: {
  clientId: string;
  copyId: string;
  sourceSha256: string;
  systemId: number;
  service: CatalogPatchPreparationClient;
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
  const [reviewInvalidated, setReviewInvalidated] = useState(false);
  const automaticListing = pageOverride === undefined ? suggestedListing : undefined;
  const page = pageOverride ?? automaticListing?.pageGameId.toString() ?? '';
  const target = { pageId: Number(page), captureSha256: automaticListing?.captureSha256 };
  const disclosure = useRef<HTMLDetailsElement>(null);
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const findButton = useRef<HTMLButtonElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const setSaveButton = useCallback((button: HTMLButtonElement | null) => {
    if (!button && document.activeElement === saveButton.current && findButton.current?.isConnected)
      findButton.current.focus();
    saveButton.current = button;
  }, []);
  const receiptHeading = useRef<HTMLHeadingElement>(null);
  const clearOutcome = () => cache.setQueryData(outcomeKey, null);
  const check = useMutation({
    mutationKey: key,
    mutationFn: ({ pageId }: ReviewPage) => service.review(copyId, sourceSha256, systemId, pageId),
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
    },
    networkMode: 'always',
    retry: false,
  });
  const openCopy = useMutation({
    mutationKey: [...key, 'open'],
    mutationFn: service.open,
    onSuccess: (result) => {
      if (result?.state !== 'opened') return;
      if (disclosure.current?.isConnected && disclosure.current.open) {
        onOpened(result.entry);
      }
      return refreshCopyEvidence(cache, clientId);
    },
    networkMode: 'always',
    retry: false,
  });
  const openStatus = openCopy.isError
    ? errorMessage(openCopy.error)
    : openCopy.isSuccess
      ? openMessage(openCopy.data)
      : null;
  const currentCheck =
    check.variables?.pageId === target.pageId &&
    check.variables.captureSha256 === target.captureSha256;
  const invalidateReview =
    check.variables !== undefined &&
    (!currentCheck || listingCaptureChanged(check.data, check.variables.captureSha256));
  const checked = invalidateReview ? undefined : check.data;
  const review = checked?.state === 'ready' ? checked : null;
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

  useLayoutEffect(() => {
    if (invalidateReview) {
      resetCheck();
      setReviewInvalidated(true);
    }
  }, [invalidateReview, resetCheck]);

  useEffect(() => {
    if (review && disclosure.current?.open) {
      reviewHeading.current?.focus({ preventScroll: true });
      reviewHeading.current?.scrollIntoView({ block: 'nearest' });
    }
  }, [check.submittedAt, review]);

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
          if (cache.isMutating({ mutationKey: key })) return;
          clearOutcome();
          openCopy.reset();
          setReviewInvalidated(false);
          check.mutate(target);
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
                : 'Checking saved listings'
          }
        />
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
              <dd title={saved.output}>{folderName(saved.output)}</dd>
            </div>
            <div>
              <dt>Verified RetroAchievements hash</dt>
              <dd className="fingerprint">{saved.raHash}</dd>
            </div>
          </dl>
        )}
        {openStatus && <p>{openStatus}</p>}
      </div>
      {saved && !saved.directorySyncError && (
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
    </details>
  );
}
