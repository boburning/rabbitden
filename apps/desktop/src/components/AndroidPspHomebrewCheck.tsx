import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { Button } from './ui/button';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Result = Awaited<ReturnType<Inventory['checkPspHomebrew']>>;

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
  const result = available ? check.data : undefined;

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
          if (available && !queryClient.isMutating({ mutationKey })) check.mutate();
        }}
      >
        Check PSP package
      </Button>
      <div role="status">
        {check.isPending && <p>Checking this PSP package…</p>}
        {check.isError && <p>{errorMessage(check.error)}</p>}
        {result && <p>{checkMessage(result)}</p>}
      </div>
      {result?.state === 'verified' && (
        <dl className="detail-facts">
          <div>
            <dt>Checked SHA-256</dt>
            <dd className="fingerprint">{result.sha256}</dd>
          </div>
        </dl>
      )}
      <Button type="button" size="sm" variant="link" onClick={onClose}>
        Close package check
      </Button>
    </section>
  );
}
