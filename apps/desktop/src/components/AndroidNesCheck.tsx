import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useLayoutEffect, useRef } from 'react';

import { Button } from '@/components/ui/button';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { describeSavedRaIdentity, formatBytes, formatDate } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Result = Awaited<ReturnType<Inventory['checkNes']>>;
type ExportResult = Awaited<ReturnType<Inventory['exportNes']>>;

function checkMessage(result: Result): string {
  switch (result.state) {
    case 'checked':
      return 'File check saved.';
    case 'copy_unavailable':
      return 'File unavailable. Reconnect its folder before checking again.';
    case 'copy_changed':
      return 'File or folder changed. Choose the folder again before checking.';
    case 'read_limit_exceeded':
      return 'This file exceeds the Android cartridge read limit.';
    case 'rejected_cartridge':
      return 'Couldn’t read a complete NES/Famicom cartridge in iNES or NES 2.0 format.';
  }
}

function exportMessage(result: ExportResult) {
  switch (result.state) {
    case 'cancelled':
      return null;
    case 'busy':
      return 'Another cartridge copy is still being prepared. Try again shortly.';
    case 'copy_unavailable':
      return 'File unavailable. Reconnect its folder before saving a copy.';
    case 'copy_changed':
      return 'The cartridge changed. Check the file again before saving a copy.';
    case 'listing_changed':
      return 'The imported listing changed. Reopen the file check before saving a copy.';
    case 'preparation_failed':
      return 'Could not prepare the cartridge. Try again.';
    case 'destination_unavailable':
      return 'Could not save the copy. Choose a writable folder and try again.';
    case 'destination_unverified':
      return 'Could not verify the copy. Check the destination folder before trying again.';
    case 'exported':
      return `Saved verified copy ${result.displayName} (${formatBytes(result.sizeBytes)}).`;
  }
}

export function AndroidNesCheck({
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
  const savedKey = [
    ...applicationKeys.raChecks(clientId),
    'android-nes',
    rootId,
    documentId,
  ] as const;
  const mutationKey = ['read-android-document', clientId] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const saved = useQuery({
    queryKey: savedKey,
    queryFn: () => inventory.readNesCheck(rootId, documentId),
    networkMode: 'always',
    retry: false,
  });
  const check = useMutation({
    mutationKey,
    mutationFn: () => inventory.checkNes(rootId, documentId),
    networkMode: 'always',
    onSuccess: async (result) => {
      if (result.state === 'checked') {
        await Promise.all([
          queryClient.invalidateQueries({ queryKey: savedKey, exact: true }),
          onChecked(),
        ]);
      }
    },
  });
  const exportCopy = useMutation({
    mutationKey,
    mutationFn: (request: Parameters<Inventory['exportNes']>[0]) => inventory.exportNes(request),
    networkMode: 'always',
    retry: false,
  });
  const identity = saved.data;
  const observation = identity?.observation;
  const listing = identity?.state === 'listed_compatible' ? identity.listing : null;
  const exportFeedback = exportCopy.data ? exportMessage(exportCopy.data) : null;
  return (
    <section id={id} className="android-file-action" aria-label="RetroAchievements file check">
      <h2 ref={heading} tabIndex={-1}>
        RetroAchievements file check
      </h2>
      <p className="path-text">{fileName}</p>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        disabled={!available || busy || saved.isPending}
        focusableWhenDisabled
        onClick={() => {
          if (available && !queryClient.isMutating({ mutationKey })) check.mutate();
        }}
      >
        Check file
      </Button>
      <div role="status">
        {check.isPending && <p>Checking this cartridge…</p>}
        {check.isError && <p>{errorMessage(check.error)}</p>}
        {check.data && <p>{checkMessage(check.data)}</p>}
        {saved.isPending ? (
          <p>Opening the saved check…</p>
        ) : saved.isError ? (
          <p>{errorMessage(saved.error)}</p>
        ) : (
          <p>{identity ? describeSavedRaIdentity(identity) : 'No saved file check'}</p>
        )}
      </div>
      {listing && <p>{listing.title}</p>}
      {listing && observation && (
        <>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={!available || busy}
            focusableWhenDisabled
            onClick={() => {
              if (!available || queryClient.isMutating({ mutationKey })) return;
              exportCopy.mutate({
                rootId,
                documentId,
                sourceSha256: observation.fileSha256,
                captureSha256: listing.captureSha256,
                pageGameId: listing.pageGameId,
              });
            }}
          >
            Save separate copy
          </Button>
          <div role="status">
            {exportCopy.isPending && <p>Choosing a folder or verifying the copy…</p>}
            {exportCopy.isError && <p>{errorMessage(exportCopy.error)}</p>}
            {exportFeedback && <p>{exportFeedback}</p>}
          </div>
        </>
      )}
      <Button type="button" size="sm" variant="link" onClick={onClose}>
        Close file check
      </Button>
      {saved.isError && (
        <Button type="button" size="sm" variant="link" onClick={() => void saved.refetch()}>
          Reload saved check
        </Button>
      )}
      {observation && (
        <dl className="detail-facts">
          <div>
            <dt>Last checked</dt>
            <dd>{formatDate(observation.observedAt)}</dd>
          </div>
          <div>
            <dt>Saved RetroAchievements hash</dt>
            <dd className="fingerprint">{observation.raHash}</dd>
          </div>
          <div>
            <dt>Checked file fingerprint</dt>
            <dd className="fingerprint">{observation.fileSha256}</dd>
          </div>
        </dl>
      )}
    </section>
  );
}
