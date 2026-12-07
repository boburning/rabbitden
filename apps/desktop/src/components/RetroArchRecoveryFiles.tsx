import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useId, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath } from '../lib/format';
import type { RetroArchRecoveryKind, RetroArchSetupClient } from '../lib/library-queries';
import { CopyText } from './CopyText';

export function RetroArchRecoveryFiles({
  service,
  copyId,
  sourceSha256,
  kind,
  queryKey,
  playKey,
  saveFileKey,
  active = true,
  reportedPath,
  allowExport,
  exportDisabled,
  onCheckpointKept,
}: {
  service: RetroArchSetupClient;
  copyId: string;
  sourceSha256: string;
  kind: RetroArchRecoveryKind;
  queryKey: readonly unknown[];
  playKey: readonly unknown[];
  saveFileKey: readonly unknown[];
  active?: boolean;
  reportedPath: string | null;
  allowExport: boolean;
  exportDisabled: boolean;
  onCheckpointKept?: (() => Promise<void>) | undefined;
}) {
  const summary = useRef<HTMLElement>(null);
  const [engaged, setEngaged] = useState(false);
  const checkpoint = kind === 'checkpoint';
  const queryClient = useQueryClient();
  const recovery = useQuery({
    queryKey,
    queryFn: () => service.readRecovery(copyId, sourceSha256, kind),
    enabled: active,
    networkMode: 'always',
    retry: false,
  });
  const refreshChangedRecovery = (error: Error) => {
    if (
      error instanceof ApplicationError &&
      (error.code === 'invalid_save_snapshot' || error.code === 'filesystem_error')
    ) {
      void queryClient.invalidateQueries({ queryKey, exact: true });
    }
  };
  const exportFile = useMutation({
    mutationKey: [...saveFileKey, 'export-recovery'],
    mutationFn: (request: Parameters<RetroArchSetupClient['exportRecovery']>) =>
      service.exportRecovery(...request),
    networkMode: 'always',
    retry: false,
    onError: refreshChangedRecovery,
  });
  const keepCheckpoint = useMutation({
    mutationKey: [...saveFileKey, 'keep-recovery-checkpoint'],
    mutationFn: (request: Parameters<RetroArchSetupClient['keepRecoveredCheckpoint']>) =>
      service.keepRecoveredCheckpoint(...request),
    networkMode: 'always',
    retry: false,
    onSuccess: (saved) => (saved ? onCheckpointKept?.() : undefined),
    onError: refreshChangedRecovery,
  });
  const { truncated, changed, unreadable } = recovery.data ?? {};
  const files = recovery.isError ? [] : (recovery.data?.files ?? []);
  const completeRead = recovery.data && !recovery.isError && !recovery.isFetching && !truncated;
  const absentPath =
    reportedPath && !files.some((file) => file.path === reportedPath) ? reportedPath : null;
  const awaitingVerification = completeRead ? null : absentPath;
  const reportedFileUnavailable = completeRead && absentPath;
  const currentExport =
    exportFile.variables?.[0] === copyId && exportFile.variables[1] === sourceSha256
      ? exportFile
      : null;
  const currentKeep =
    keepCheckpoint.variables?.[0] === copyId && keepCheckpoint.variables[1] === sourceSha256
      ? keepCheckpoint
      : null;
  let exportMessage: string | null = null;
  if (currentExport?.isPending) {
    exportMessage = checkpoint
      ? 'Exporting the recovery checkpoint…'
      : 'Exporting the recovery save…';
  } else if (
    currentExport?.error instanceof ApplicationError &&
    currentExport.error.code === 'backup_destination_in_use'
  ) {
    exportMessage = 'Choose a new file. The selected destination is in use.';
  } else if (currentExport?.error) exportMessage = errorMessage(currentExport.error);
  else if (currentExport?.data) {
    exportMessage = `Exported to ${displayPath(currentExport.data.output)}.`;
    if (currentExport.data.directorySyncError) {
      exportMessage += ' Could not confirm the folder update.';
    }
  }
  const hasNotice =
    awaitingVerification ||
    reportedFileUnavailable ||
    truncated ||
    changed ||
    unreadable ||
    recovery.isError;
  const operationAvailable = () =>
    !queryClient.isMutating({ mutationKey: playKey }) &&
    !queryClient.isMutating({ mutationKey: saveFileKey });
  if (!files.length && !hasNotice && !engaged) {
    if (!checkpoint || !active) return null;
    if (recovery.isLoading) return <p role="status">Checking for recovery files…</p>;
    if (recovery.isSuccess) return <p role="status">No recovery files found for this copy.</p>;
    return null;
  }

  return (
    <details
      className="ra-session-receipt"
      onToggle={(event) => {
        if (event.currentTarget.open) setEngaged(true);
      }}
    >
      <summary ref={summary} onFocus={() => setEngaged(true)}>
        {checkpoint ? 'Checkpoint recovery files' : 'Save recovery files'}
      </summary>
      {files.length > 0 && (
        <ul className="ra-recovery-files">
          {files.map(({ path, checkpointRecordSha256 }) => (
            <RecoveryFile
              key={path}
              path={path}
              summary={summary}
              exportDisabled={exportDisabled}
              exportLabel={checkpoint ? 'Export recovery checkpoint' : 'Export recovery save'}
              onKeep={
                onCheckpointKept && checkpointRecordSha256
                  ? () => {
                      if (operationAvailable()) {
                        keepCheckpoint.mutate([copyId, sourceSha256, path, checkpointRecordSha256]);
                      }
                    }
                  : undefined
              }
              onExport={
                allowExport
                  ? (path) => {
                      if (operationAvailable()) {
                        exportFile.mutate([copyId, sourceSha256, kind, path]);
                      }
                    }
                  : undefined
              }
            />
          ))}
        </ul>
      )}
      <div role="status">
        {exportMessage && <p className="ra-recovery-result">{exportMessage}</p>}
        {currentKeep?.isPending && <p>Keeping the recovered checkpoint…</p>}
        {currentKeep?.error && <p>{errorMessage(currentKeep.error)}</p>}
        {currentKeep?.isSuccess && (
          <p>
            {currentKeep.data
              ? 'Kept the checkpoint in Save history.'
              : 'Could not keep this checkpoint on this device.'}
          </p>
        )}
        {reportedFileUnavailable && (
          <p>The latest session file could not be verified for export.</p>
        )}
        {Boolean(changed) && <p>Some files failed their saved fingerprint check.</p>}
        {Boolean(unreadable) && <p>Some recovery files could not be read.</p>}
        {recovery.isError && (
          <p>
            {checkpoint
              ? 'Couldn’t read the recovery files. Open Checkpoint again to retry.'
              : 'Couldn’t read the recovery files. Open File details again to retry.'}
          </p>
        )}
        {truncated && <p>More recovery files may be available in the channel cache.</p>}
        {awaitingVerification && (
          <>
            <p>Latest session path, awaiting verification</p>
            <p className="path-text">{displayPath(awaitingVerification)}</p>
          </>
        )}
        {!files.length && !hasNotice && <p>No recovery files found for this copy.</p>}
      </div>
    </details>
  );
}

function RecoveryFile({
  path,
  summary,
  exportDisabled,
  exportLabel,
  onExport,
  onKeep,
}: {
  path: string;
  summary: RefObject<HTMLElement | null>;
  exportDisabled: boolean;
  exportLabel: string;
  onExport: ((path: string) => void) | undefined;
  onKeep: (() => void) | undefined;
}) {
  const pathId = useId();
  const row = useRef<HTMLLIElement>(null);
  const keepAction = useCallback(
    (button: HTMLButtonElement | null) => {
      if (!button) return;
      return () => {
        if (document.activeElement === button) summary.current?.focus();
      };
    },
    [summary],
  );
  useLayoutEffect(() => {
    const item = row.current;
    const target = summary.current;
    return () => {
      if (target?.isConnected && item?.contains(document.activeElement)) target.focus();
    };
  }, [summary]);
  return (
    <li ref={row}>
      <div className="ra-recovery-path">
        <span className="path-text" id={pathId}>
          {displayPath(path)}
        </span>
        <CopyText value={displayPath(path)} label="recovery file path" />
      </div>
      {(onKeep || onExport) && (
        <div className="flex flex-wrap gap-2">
          {onKeep && (
            <Button
              ref={keepAction}
              type="button"
              size="sm"
              aria-describedby={pathId}
              disabled={exportDisabled}
              focusableWhenDisabled
              onClick={onKeep}
            >
              Keep checkpoint in Save history
            </Button>
          )}
          {onExport && (
            <Button
              type="button"
              size="sm"
              variant="secondary"
              aria-describedby={pathId}
              disabled={exportDisabled}
              focusableWhenDisabled
              onClick={() => onExport(path)}
            >
              {exportLabel}
            </Button>
          )}
        </div>
      )}
    </li>
  );
}
