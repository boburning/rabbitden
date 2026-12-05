import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatBytes } from '../lib/format';
import { Button } from './ui/button';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Result = Awaited<ReturnType<Inventory['checkPspHomebrew']>>;
type ExportResult = Awaited<ReturnType<Inventory['exportPsp']>>;
type HandoffResult = Awaited<ReturnType<Inventory['openPspInPpsspp']>>;

function checkMessage(result: Result): string {
  switch (result.state) {
    case 'verified':
      return 'PSP homebrew package verified.';
    case 'copy_unavailable':
      return 'File unavailable. Rescan its folder, or reconnect it if access was lost.';
    case 'copy_changed':
      return 'File or folder changed. Rescan its folder before checking again.';
    case 'read_limit_exceeded':
      return 'This package exceeds the 16 MiB read limit.';
    case 'unsupported_package':
      return 'Choose a PBP with a PSP ELF32 executable and an empty data archive.';
  }
}

function exportMessage(result: ExportResult) {
  switch (result.state) {
    case 'cancelled':
      return null;
    case 'busy':
      return 'Another copy is still being prepared. Try again shortly.';
    case 'copy_unavailable':
      return 'File unavailable. Rescan its folder, or reconnect it if access was lost.';
    case 'copy_changed':
    case 'listing_changed':
      return 'The package changed. Check the PSP package again before saving.';
    case 'preparation_failed':
      return 'Could not prepare the package. Try again.';
    case 'destination_unavailable':
      return 'Could not save the copy. Choose a writable folder and try again.';
    case 'destination_unverified':
      return 'Could not verify the copy. Check the destination folder before trying again.';
    case 'exported':
      return `Saved verified copy ${result.displayName} (${formatBytes(result.sizeBytes)}).`;
  }
}

function handoffMessage(result: HandoffResult) {
  switch (result.state) {
    case 'busy':
      return 'A PSP package is still being prepared. Try again shortly.';
    case 'copy_unavailable':
      return 'File unavailable. Rescan its folder, or reconnect it if access was lost.';
    case 'copy_changed':
      return 'The package changed. Check the PSP package again before opening it.';
    case 'preparation_failed':
      return 'Could not prepare the package. Try again.';
    case 'emulator_unavailable':
    case 'emulator_unqualified':
      return 'Install the official PPSSPP 1.20.4 Android APK to open this package.';
    case 'handoff_failed':
      return 'Could not open PPSSPP. Open it from Android, then try again.';
    case 'handoff_requested':
      return 'Sent the verified package to PPSSPP.';
  }
}

export function AndroidPspHomebrewCheck({
  id,
  clientId,
  rootId,
  documentId,
  fileName,
  inventory,
  available,
  onChecked,
  onClose,
}: {
  id: string;
  clientId: string;
  rootId: string;
  documentId: number[];
  fileName: string;
  inventory: Inventory;
  available: boolean;
  onChecked: () => Promise<void>;
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const heading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    heading.current?.focus();
  }, []);
  const mutationKey = ['read-android-document', clientId] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const check = useMutation({
    mutationKey,
    mutationFn: () => inventory.checkPspHomebrew(rootId, documentId),
    networkMode: 'always',
    retry: false,
    onSuccess: async (result) => {
      if (result.state === 'verified') await onChecked();
    },
  });
  const saveCopy = useMutation({
    mutationKey,
    mutationFn: (sourceSha256: string) => inventory.exportPsp({ rootId, documentId, sourceSha256 }),
    networkMode: 'always',
    retry: false,
  });
  const handoff = useMutation({
    mutationKey,
    mutationFn: (sourceSha256: string) =>
      inventory.openPspInPpsspp({ rootId, documentId, sourceSha256 }),
    networkMode: 'always',
    retry: false,
  });
  const result = check.data;
  const copyChanged =
    saveCopy.data?.state === 'copy_changed' ||
    saveCopy.data?.state === 'copy_unavailable' ||
    saveCopy.data?.state === 'listing_changed' ||
    handoff.data?.state === 'copy_changed' ||
    handoff.data?.state === 'copy_unavailable';
  const savedMessage = saveCopy.data ? exportMessage(saveCopy.data) : null;

  return (
    <section
      id={id}
      className="android-file-action android-psp-check"
      aria-label="PSP package check"
    >
      <h2 ref={heading} tabIndex={-1}>
        PSP package check
      </h2>
      <p className="path-text">{fileName}</p>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        disabled={!available || busy}
        focusableWhenDisabled
        onClick={() => {
          if (available && !queryClient.isMutating({ mutationKey })) {
            saveCopy.reset();
            handoff.reset();
            check.mutate();
          }
        }}
      >
        Check PSP package
      </Button>
      <div role="status">
        {check.isPending && <p>Checking this PSP package…</p>}
        {check.isError && <p>{errorMessage(check.error)}</p>}
        {available && !copyChanged && result && <p>{checkMessage(result)}</p>}
      </div>
      {result?.state === 'verified' && (
        <>
          {available && !copyChanged && (
            <dl className="detail-facts">
              <div>
                <dt>Checked SHA-256</dt>
                <dd className="fingerprint">{result.sha256}</dd>
              </div>
            </dl>
          )}
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={!available || busy || copyChanged}
            focusableWhenDisabled
            onClick={() => {
              if (available && !copyChanged && !queryClient.isMutating({ mutationKey })) {
                handoff.reset();
                saveCopy.mutate(result.sha256);
              }
            }}
          >
            Save separate PSP copy
          </Button>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={!available || busy || copyChanged}
            focusableWhenDisabled
            onClick={() => {
              if (available && !copyChanged && !queryClient.isMutating({ mutationKey })) {
                saveCopy.reset();
                handoff.mutate(result.sha256);
              }
            }}
          >
            Open in PPSSPP
          </Button>
        </>
      )}
      <div role="status">
        {saveCopy.isPending && <p>Saving a separate PSP package…</p>}
        {saveCopy.isError && <p>{errorMessage(saveCopy.error)}</p>}
        {savedMessage && <p>{savedMessage}</p>}
        {handoff.isPending && <p>Preparing the PSP package for PPSSPP…</p>}
        {handoff.isError && <p>{errorMessage(handoff.error)}</p>}
        {handoff.data && <p>{handoffMessage(handoff.data)}</p>}
      </div>
      <Button type="button" size="sm" variant="link" onClick={onClose}>
        Close package check
      </Button>
    </section>
  );
}
