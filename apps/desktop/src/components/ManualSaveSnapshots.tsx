import {
  useInfiniteQuery,
  useIsMutating,
  useMutation,
  useQueryClient,
} from '@tanstack/react-query';
import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath, formatBytes, formatDate } from '../lib/format';
import { applicationKeys, refreshSaveHistory, type ManualSaveClient } from '../lib/library-queries';

export function ManualSaveSnapshots({
  clientId,
  copyId,
  copySha256,
  service,
  initiallyOpen = false,
}: {
  clientId: string;
  copyId: string;
  copySha256: string;
  service: ManualSaveClient;
  initiallyOpen?: boolean;
}) {
  const [open, setOpen] = useState(initiallyOpen);
  const queryClient = useQueryClient();
  const queryKey = applicationKeys.manualSaveSnapshots(clientId, copyId);
  const mutationKey = [...queryKey, 'change'] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const available = () => queryClient.isMutating({ mutationKey }) === 0;
  const history = useInfiniteQuery({
    queryKey,
    queryFn: ({ pageParam }) => service.list(copyId, pageParam),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextBefore ?? undefined,
    enabled: open,
    networkMode: 'always',
    retry: false,
  });
  const keep = useMutation({
    mutationKey,
    mutationFn: () => service.keep(copyId, copySha256),
    onSuccess: async (snapshot) => {
      if (!snapshot) return;
      const options = { queryKey, exact: true };
      await queryClient.cancelQueries(options);
      await Promise.all([
        queryClient.invalidateQueries(options),
        refreshSaveHistory(queryClient, clientId),
      ]);
    },
    networkMode: 'always',
    retry: false,
  });
  const exportCopy = useMutation({
    mutationKey,
    mutationFn: ({ id, fileName }: { id: string; fileName: string }) =>
      service.exportCopy(copyId, id, fileName),
    networkMode: 'always',
    retry: false,
  });
  const snapshots = history.data?.pages.flatMap((page) => page.snapshots) ?? [];
  const failure = keep.error ?? exportCopy.error;

  return (
    <details
      className="detail-section"
      open={open}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Save snapshots</summary>
      {open && (
        <div className="ra-save-history">
          <p>Emulator compatibility is unknown.</p>
          <Button
            type="button"
            variant="secondary"
            disabled={busy}
            focusableWhenDisabled
            onClick={() => {
              if (!available()) return;
              exportCopy.reset();
              keep.mutate();
            }}
          >
            Keep a save file
          </Button>
          {keep.isPending && <p role="status">Keeping a save snapshot…</p>}
          {keep.data && <p role="status">Kept {keep.data.fileName}.</p>}
          {exportCopy.isPending && <p role="status">Exporting a save copy…</p>}
          {exportCopy.data && (
            <p className="path-text" role="status">
              Exported to {displayPath(exportCopy.data.output)}.
              {exportCopy.data.directorySyncError && ' The folder could not be synced.'}
            </p>
          )}
          {failure && (
            <p role="alert">
              {failure instanceof ApplicationError && failure.code === 'library_changed'
                ? 'The library copy changed. Refresh Library and choose the save file again.'
                : errorMessage(failure)}
            </p>
          )}
          {history.isPending && <p role="status">Loading save snapshots…</p>}
          {history.isError && (
            <>
              <p role="status">Could not load save snapshots. {errorMessage(history.error)}</p>
              <Button type="button" variant="secondary" onClick={() => void history.refetch()}>
                Reload save snapshots
              </Button>
            </>
          )}
          {history.isSuccess && snapshots.length === 0 && <p>No manual save snapshots yet.</p>}
          {snapshots.length > 0 && (
            <ul className="detail-history-list" aria-label="Manual save snapshots">
              {snapshots.map((snapshot) => (
                <li key={snapshot.id}>
                  <strong className="path-text">{snapshot.fileName}</strong>
                  <p>
                    <time dateTime={snapshot.capturedAt}>{formatDate(snapshot.capturedAt)}</time>
                    {' · '}
                    {formatBytes(snapshot.sizeBytes)}
                  </p>
                  {snapshot.copySha256 !== copySha256 && <p>Kept for an earlier file version.</p>}
                  <Button
                    type="button"
                    variant="secondary"
                    aria-label={`Export a copy of ${snapshot.fileName}, kept ${formatDate(snapshot.capturedAt)}`}
                    disabled={busy}
                    focusableWhenDisabled
                    onClick={() => {
                      if (!available()) return;
                      keep.reset();
                      exportCopy.mutate(snapshot);
                    }}
                  >
                    Export a copy
                  </Button>
                </li>
              ))}
            </ul>
          )}
          {history.hasNextPage && (
            <Button
              type="button"
              variant="secondary"
              disabled={history.isFetching}
              focusableWhenDisabled
              onClick={() => void history.fetchNextPage()}
            >
              Show older snapshots
            </Button>
          )}
        </div>
      )}
    </details>
  );
}
