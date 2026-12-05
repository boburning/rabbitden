import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { Button } from './ui/button';
import { Input } from './ui/input';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Receipt = Awaited<ReturnType<Inventory['importHashPage']>>;

function importMessage(receipt: Receipt) {
  switch (receipt.state) {
    case 'copy_unavailable':
      return 'File unavailable. Reconnect its folder before importing again.';
    case 'copy_changed':
      return 'File or folder changed. Choose the folder again before importing.';
    case 'refused':
      return receipt.reason;
    case 'imported':
      return receipt.updated
        ? `Imported supported hashes for RA game ${receipt.pageGameId}.`
        : `Supported hashes for RA game ${receipt.pageGameId} are already saved.`;
  }
}

export function AndroidHashPageImport({
  id,
  clientId,
  rootId,
  documentId,
  fileName,
  inventory,
  available,
  onImported,
  onClose,
}: {
  id: string;
  clientId: string;
  rootId: string;
  documentId: number[];
  fileName: string;
  inventory: Inventory;
  available: boolean;
  onImported: () => Promise<void>;
  onClose: () => void;
}) {
  const queryClient = useQueryClient();
  const heading = useRef<HTMLHeadingElement>(null);
  const timeId = useId();
  const timeHelpId = useId();
  const [time, setTime] = useState('');
  useLayoutEffect(() => {
    heading.current?.focus();
  }, []);
  const mutationKey = ['read-android-document', clientId] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const ingest = useMutation({
    mutationKey,
    mutationFn: (capturedAt: string) => inventory.importHashPage(rootId, documentId, capturedAt),
    networkMode: 'always',
    retry: false,
    onSuccess: async (receipt) => {
      if (receipt.state === 'imported') await onImported();
    },
  });

  return (
    <section id={id} className="android-file-action" aria-label="Import saved supported hashes">
      <h2 id={`${id}-title`} ref={heading} tabIndex={-1}>
        Import saved supported hashes
      </h2>
      <p className="path-text">{fileName}</p>
      <p>Use the complete Supported Game Hashes page saved while signed out.</p>
      <form
        aria-labelledby={`${id}-title`}
        onSubmit={(event) => {
          event.preventDefault();
          if (available && !queryClient.isMutating({ mutationKey })) {
            ingest.mutate(`${time.replace(' ', 'T')}:00Z`);
          }
        }}
      >
        <div className="catalog-field">
          <label htmlFor={timeId}>Capture date and time (UTC)</label>
          <Input
            id={timeId}
            name="capturedAt"
            type="text"
            required
            pattern="[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}"
            enterKeyHint="done"
            autoCapitalize="none"
            autoComplete="off"
            spellCheck={false}
            maxLength={16}
            aria-describedby={timeHelpId}
            value={time}
            onChange={(event) => setTime(event.currentTarget.value)}
          />
          <p id={timeHelpId} className="android-capture-time-help">
            Use YYYY-MM-DD HH:MM, for example 2026-01-01 14:30.
          </p>
        </div>
        <Button
          type="submit"
          size="sm"
          variant="secondary"
          disabled={!available || busy}
          focusableWhenDisabled
        >
          Import saved page
        </Button>
        <div role="status">
          {ingest.isPending && <p>Reading the saved hash page…</p>}
          {ingest.data && <p>{importMessage(ingest.data)}</p>}
        </div>
        {ingest.isError && <p role="alert">{errorMessage(ingest.error)}</p>}
      </form>
      <Button type="button" size="sm" variant="link" onClick={onClose}>
        Close hash import
      </Button>
    </section>
  );
}
