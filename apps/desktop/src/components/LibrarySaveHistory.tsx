import { useQueries } from '@tanstack/react-query';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { displayPath, formatBytes, formatDate } from '../lib/format';
import {
  applicationKeys,
  type SaveHistoryClient,
  type SaveHistoryEntry,
} from '../lib/library-queries';

const copyStatus = {
  current: null,
  missing: 'The recorded file is missing from its folder.',
  earlier_version: 'Kept for an earlier version of this file.',
  unavailable: 'The recorded file is unavailable.',
} satisfies Record<SaveHistoryEntry['copyState'], string | null>;

type HistoryPage = { before: string | null; newer: (string | null)[] };

export function LibrarySaveHistory({
  clientId,
  service,
  opening,
  openError,
  onReview,
}: {
  clientId: string;
  service: SaveHistoryClient;
  opening: string | undefined;
  openError: Error | null;
  onReview: (entry: SaveHistoryEntry, control: HTMLButtonElement) => void;
}) {
  const [open, setOpen] = useState(false);
  const summary = useRef<HTMLElement>(null);
  const [page, setPage] = useState<HistoryPage>({ before: null, newer: [] });
  const [pending, setPending] = useState<HistoryPage | null>(null);
  const queryPage = (before: string | null) => ({
    queryKey: [...applicationKeys.saveHistory(clientId), before],
    queryFn: () => service.list(before),
    networkMode: 'always' as const,
    enabled: open,
    retry: false,
    gcTime: 0,
  });
  // Keep the current page active until the requested page succeeds.
  const [history, request] = useQueries({
    queries: [queryPage(page.before), ...(pending ? [queryPage(pending.before)] : [])],
  });
  if (!history) throw new Error('The active save history query is missing.');
  if (pending && request?.isSuccess && !request.isFetching) {
    setPage(pending);
    setPending(null);
  }
  const records = history.data?.entries ?? [];
  const unavailable = history.data === null;
  const older = history.data?.nextBefore;
  const browsing = request?.isFetching ?? false;

  function goTo(target: HistoryPage) {
    if (pending?.before === target.before && request?.isError) {
      void request.refetch();
    } else {
      setPending(target);
    }
  }

  return (
    <details className="detail-section" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary ref={summary}>Save history</summary>
      {open && (
        <div className="ra-save-history">
          {history.isPending && <p role="status">Opening save history…</p>}
          {history.isError && (
            <>
              <p role="alert">Could not read save history. {errorMessage(history.error)}</p>
              <Button
                type="button"
                variant="secondary"
                onClick={(event) => {
                  if (document.activeElement === event.currentTarget) summary.current?.focus();
                  void history.refetch();
                }}
              >
                Retry save history
              </Button>
            </>
          )}
          {unavailable && <p>Save history is unavailable on this device.</p>}
          {history.isSuccess && !unavailable && records.length === 0 && <p>No saves kept yet.</p>}
          {records.length > 0 && (
            <ol className="detail-history-list" aria-label="Saved versions">
              {records.map((record) => {
                const { snapshot, copyState, copyFileName, copyPath } = record;
                const label = copyFileName ?? snapshot.fileName;
                const date = formatDate(snapshot.capturedAt, 'medium');
                const location = copyPath ? displayPath(copyPath) : null;
                const status = copyStatus[copyState];
                const kind =
                  snapshot.context?.format === 'srm'
                    ? 'Cartridge save'
                    : snapshot.context?.format === 'retroarch_state_auto'
                      ? 'Checkpoint'
                      : snapshot.context
                        ? 'Recorded save'
                        : 'Manual save';
                return (
                  <li key={snapshot.id}>
                    <strong>{label}</strong>
                    <p>
                      {kind} · {snapshot.fileName} ·{' '}
                      <time dateTime={snapshot.capturedAt}>{date}</time>
                      {' · '}
                      {formatBytes(snapshot.sizeBytes)}
                    </p>
                    {location && <p className="path-text">{location}</p>}
                    <p>Saved version {snapshot.copySha256.slice(0, 8)}</p>
                    {status && <p>{status}</p>}
                    {(copyState === 'current' || copyState === 'missing') && (
                      <Button
                        type="button"
                        variant="secondary"
                        aria-label={`Review saved copy of ${label}, saved ${date}${location ? `, from ${location}` : ''}`}
                        disabled={opening === snapshot.id}
                        focusableWhenDisabled
                        onClick={(event) => onReview(record, event.currentTarget)}
                      >
                        {opening === snapshot.id ? 'Opening…' : 'Review saved copy'}
                      </Button>
                    )}
                  </li>
                );
              })}
            </ol>
          )}
          {openError && <p role="alert">{errorMessage(openError)}</p>}
          {browsing && <p role="status">Opening the save history page…</p>}
          {request?.isError && (
            <p role="alert">Could not load that save history page. {errorMessage(request.error)}</p>
          )}
          {(older || page.newer.length > 0) && (
            <nav className="library-pagination" aria-label="Save history pages">
              <Button
                type="button"
                variant="secondary"
                disabled={browsing || page.newer.length === 0}
                focusableWhenDisabled
                onClick={() =>
                  goTo({
                    before: page.newer.at(-1) ?? null,
                    newer: page.newer.slice(0, -1),
                  })
                }
              >
                Newer saves
              </Button>
              <Button
                type="button"
                variant="secondary"
                disabled={browsing || !older}
                focusableWhenDisabled
                onClick={() => {
                  if (older) goTo({ before: older, newer: [...page.newer, page.before] });
                }}
              >
                Earlier saves
              </Button>
            </nav>
          )}
        </div>
      )}
    </details>
  );
}
