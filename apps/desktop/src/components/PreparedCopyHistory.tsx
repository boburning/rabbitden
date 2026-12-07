import type { LibraryEntry } from '@rabbitden/contracts';
import { keepPreviousData, useIsMutating, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate } from '../lib/format';
import {
  applicationKeys,
  type PreparedCopyHistoryClient,
  usePreparedCopyOpening,
} from '../lib/library-queries';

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
  const page = history.data;
  const next = page?.nextBefore;
  const navigating = history.isFetching;
  const changePage = (cursor: Cursor) => {
    opening.reset();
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
              {page.copies.map((copy) => (
                <li key={copy.output}>
                  <strong className="path-text">{folderName(copy.output)}</strong>
                  <p>
                    {copy.listingTitle} · {formatDate(copy.recordedAt)}
                  </p>
                  <p className="path-text">{displayPath(copy.output)}</p>
                  {copy.sourceSha256 === entry.sha256 ? (
                    <Button
                      type="button"
                      variant="secondary"
                      aria-label={`Open prepared copy ${displayPath(copy.output)}`}
                      disabled={busy || history.isPlaceholderData}
                      focusableWhenDisabled
                      onClick={() => {
                        if (!cache.isMutating({ mutationKey })) opening.mutate(copy.output);
                      }}
                    >
                      Open prepared copy
                    </Button>
                  ) : (
                    <p>Prepared for an earlier source version.</p>
                  )}
                  <div role="status">
                    {opening.variables === copy.output &&
                      (opening.isPending ? 'Checking prepared copy…' : opening.status)}
                  </div>
                </li>
              ))}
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
