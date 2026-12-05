import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { errorMessage } from '../lib/errors';
import { Button } from './ui/button';
import { Input } from './ui/input';

export function SavedPageImport<Receipt>({
  clientId,
  importPage,
  onImported,
  summary,
  instructions,
  captureLabel,
  action,
  waiting,
  report,
}: {
  clientId: string;
  importPage: (capturedAt: string) => Promise<Receipt | null>;
  onImported: (result: Receipt) => Promise<void>;
  summary: string;
  instructions: string;
  captureLabel: string;
  action: string;
  waiting: string;
  report: (result: Receipt) => string;
}) {
  const timeLabel = useId();
  const cache = useQueryClient();
  const [time, setTime] = useState('');
  const mutationKey = ['import-public-capture', clientId] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const ingest = useMutation({
    mutationKey,
    mutationFn: (capturedAt: string) => importPage(capturedAt),
    networkMode: 'always',
    retry: false,
    onSuccess: async (receipt) => {
      if (receipt !== null) await onImported(receipt);
    },
  });

  return (
    <details className="catalog-import">
      <summary>{summary}</summary>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!time || cache.isMutating({ mutationKey, exact: true })) return;
          ingest.mutate(time.length === 16 ? `${time}:00Z` : `${time}Z`);
        }}
      >
        <p>{instructions}</p>
        <div className="catalog-field">
          <label htmlFor={timeLabel}>{captureLabel}</label>
          <Input
            id={timeLabel}
            type="datetime-local"
            value={time}
            required
            onChange={(event) => setTime(event.currentTarget.value)}
          />
        </div>
        <Button type="submit" variant="secondary" disabled={pending} focusableWhenDisabled>
          {action}
        </Button>
        <div role="status">
          {ingest.isPending && <p>{waiting}</p>}
          {!ingest.isPending && ingest.data != null && <p>{report(ingest.data)}</p>}
        </div>
        {!ingest.isPending && ingest.error && (
          <p className="recovery-error" role="alert">
            {errorMessage(ingest.error)}
          </p>
        )}
      </form>
    </details>
  );
}
