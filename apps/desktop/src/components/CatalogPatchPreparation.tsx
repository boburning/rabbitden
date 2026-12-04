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

import type { ApplicationClient } from '../lib/application-client';
import { errorMessage } from '../lib/errors';
import { folderName, formatDate } from '../lib/format';

type CatalogPatchClient = NonNullable<ApplicationClient['catalogPatchPreparation']>;
type ReviewResult = NonNullable<Awaited<ReturnType<CatalogPatchClient['review']>>>;
type ReadyReview = Extract<ReviewResult, { state: 'ready' }>;
type SaveResult = NonNullable<Awaited<ReturnType<CatalogPatchClient['save']>>>;
type SaveOutcome = { result: SaveResult | null | undefined; error: Error | null };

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
        : 'Scan its folder to add it to Library.';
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

export function CatalogPatchPreparation({
  clientId,
  copyId,
  sourceSha256,
  systemId,
  service,
}: {
  clientId: string;
  copyId: string;
  sourceSha256: string;
  systemId: number;
  service: CatalogPatchClient;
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
  const [page, setPage] = useState('');
  const disclosure = useRef<HTMLDetailsElement>(null);
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const receiptHeading = useRef<HTMLHeadingElement>(null);
  const clearOutcome = () => cache.setQueryData(outcomeKey, null);
  const check = useMutation({
    mutationKey: key,
    mutationFn: (pageId: number) => service.review(copyId, sourceSha256, systemId, pageId),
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
  const review = check.data?.state === 'ready' ? check.data : null;
  const savedResult = saving ? null : outcome.data?.result;
  const result = savedResult ?? check.data;
  const error = (saving ? null : outcome.data?.error) ?? check.error;
  const message = error ? errorMessage(error) : result ? preparationMessage(result) : null;
  const saved = savedResult?.state === 'prepared' ? savedResult.copy : null;
  const needsReview =
    savedResult?.state === 'copy_rejected' ||
    savedResult?.state === 'listing_unverified' ||
    savedResult?.state === 'patch_reference_changed';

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
          check.mutate(Number(page));
        }}
      >
        <label htmlFor={id}>RetroAchievements game page ID</label>
        <p id={`${id}-hint`}>
          Use the number in the game page address. Import its Supported Game Hashes listing first.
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
            clearOutcome();
          }}
        />
        <Button type="submit" size="sm" variant="secondary" disabled={busy} focusableWhenDisabled>
          Find listed patch
        </Button>
      </form>
      {busy && (
        <IndeterminateProgress
          label={saving ? 'Preparing cartridge copy' : 'Checking saved listings'}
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
            ref={saveButton}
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
      </div>
    </details>
  );
}
