import { useMutation, useQueries } from '@tanstack/react-query';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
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

function recordedSaveLabel(entry: SaveHistoryEntry) {
  const { snapshot, copyFileName } = entry;
  const label = copyFileName ? `${snapshot.fileName} for ${copyFileName}` : snapshot.fileName;
  const date = formatDate(snapshot.capturedAt, 'medium');
  return `${label}, saved ${date}`;
}

function sameSavedRecord(
  expected: SaveHistoryEntry['snapshot'],
  verified: SaveHistoryEntry['snapshot'],
) {
  return (
    verified.id === expected.id &&
    verified.copyId === expected.copyId &&
    verified.copySha256 === expected.copySha256 &&
    verified.sha256 === expected.sha256 &&
    verified.sizeBytes === expected.sizeBytes
  );
}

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
  const [selected, setSelected] = useState<SaveHistoryEntry[] | null>(null);
  const compare = useMutation({
    networkMode: 'always',
    mutationFn: async ([first, second]: [SaveHistoryEntry, SaveHistoryEntry]) => {
      const result = await service.compare?.(first.snapshot.id, second.snapshot.id);
      if (
        result &&
        (!sameSavedRecord(first.snapshot, result.first) ||
          !sameSavedRecord(second.snapshot, result.second))
      ) {
        throw new ApplicationError({
          code: 'library_changed',
          message: 'The saved records changed. Reload them and choose the saves again.',
        });
      }
      return result;
    },
  });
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
  const comparisonChanged =
    compare.error instanceof ApplicationError && compare.error.code === 'library_changed';

  function goTo(target: HistoryPage) {
    if (pending?.before === target.before && request?.isError) {
      void request.refetch();
    } else {
      setPending(target);
    }
  }

  function selectForComparison(entry: SaveHistoryEntry, checked: boolean) {
    if (selected === null || compare.isPending) return;
    compare.reset();
    setSelected(
      checked
        ? [...selected, entry]
        : selected.filter(({ snapshot }) => snapshot.id !== entry.snapshot.id),
    );
  }

  return (
    <details className="detail-section" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary ref={summary}>Save history</summary>
      {open && (
        <div className="ra-save-history">
          {history.isPending && <p role="status">Opening save history…</p>}
          {(history.isError || comparisonChanged) && (
            <>
              {history.isError && (
                <p role="alert">Could not read save history. {errorMessage(history.error)}</p>
              )}
              <Button
                type="button"
                variant="secondary"
                onClick={(event) => {
                  if (document.activeElement === event.currentTarget) summary.current?.focus();
                  if (comparisonChanged) {
                    compare.reset();
                    setSelected([]);
                  }
                  void history.refetch();
                }}
              >
                {comparisonChanged ? 'Reload saved records' : 'Retry save history'}
              </Button>
            </>
          )}
          {unavailable && <p>Save history is unavailable on this device.</p>}
          {history.isSuccess && !unavailable && records.length === 0 && <p>No saves kept yet.</p>}
          {service.compare && (selected !== null || records.length > 0) && (
            <Button
              type="button"
              variant="secondary"
              aria-expanded={selected !== null}
              disabled={compare.isPending}
              focusableWhenDisabled
              onClick={() => {
                compare.reset();
                setSelected(selected === null ? [] : null);
              }}
            >
              {selected === null ? 'Compare saves' : 'Close comparison'}
            </Button>
          )}
          {selected !== null && (
            <div className="ra-save-history">
              <p>
                Choose two saves to compare their bytes. You can choose saves from different pages.
              </p>
              {selected.length > 0 && (
                <ul className="detail-history-list save-comparison-selection">
                  {selected.map((entry) => (
                    <li key={entry.snapshot.id}>
                      <strong>{recordedSaveLabel(entry)}</strong>
                      <p>
                        Version {entry.snapshot.copySha256.slice(0, 8)} · Record {entry.snapshot.id}
                      </p>
                      {entry.copyPath && <p className="path-text">{displayPath(entry.copyPath)}</p>}
                    </li>
                  ))}
                </ul>
              )}
              <div className="library-pagination">
                <Button
                  type="button"
                  variant="secondary"
                  disabled={selected.length !== 2 || compare.isPending || history.isFetching}
                  focusableWhenDisabled
                  onClick={() => {
                    const [first, second] = selected;
                    if (first && second && !compare.isPending) compare.mutate([first, second]);
                  }}
                >
                  Compare selected saves
                </Button>
                <Button
                  type="button"
                  variant="link"
                  disabled={selected.length === 0 || compare.isPending}
                  focusableWhenDisabled
                  onClick={() => {
                    compare.reset();
                    setSelected([]);
                  }}
                >
                  Clear selection
                </Button>
              </div>
              <div role="status">
                {compare.isPending && <p>Checking both saved files…</p>}
                {compare.isSuccess && !compare.data && (
                  <p>Save comparison is unavailable on this device.</p>
                )}
                {compare.data && (
                  <>
                    <p>
                      {compare.data.bytesMatch
                        ? 'The saved bytes match.'
                        : 'The saved bytes differ.'}
                    </p>
                    <p>
                      {compare.data.sameCopyVersion
                        ? 'Both saves record the same copy and version.'
                        : 'The saves record different copies or file versions.'}
                    </p>
                  </>
                )}
              </div>
              {compare.isError && (
                <p role="alert">Could not compare the saved files. {errorMessage(compare.error)}</p>
              )}
            </div>
          )}
          {records.length > 0 && (
            <ol className="detail-history-list" aria-label="Saved versions">
              {records.map((record) => {
                const { snapshot, copyState, copyFileName, copyPath } = record;
                const label = copyFileName ?? snapshot.fileName;
                const date = formatDate(snapshot.capturedAt, 'medium');
                const location = copyPath ? displayPath(copyPath) : null;
                const status = copyStatus[copyState];
                const checked =
                  selected?.some((entry) => entry.snapshot.id === snapshot.id) ?? false;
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
                    {selected !== null && (
                      <>
                        <p className="path-text">Record {snapshot.id}</p>
                        <label className="ra-save-choice">
                          <input
                            type="checkbox"
                            aria-label={`Select for comparison, ${recordedSaveLabel(record)}, version ${snapshot.copySha256.slice(0, 8)}, record ${snapshot.id}${location ? `, from ${location}` : ''}`}
                            checked={checked}
                            disabled={
                              compare.isPending ||
                              history.isFetching ||
                              (selected.length === 2 && !checked)
                            }
                            onChange={(event) =>
                              selectForComparison(record, event.currentTarget.checked)
                            }
                          />
                          Select for comparison
                        </label>
                      </>
                    )}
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
