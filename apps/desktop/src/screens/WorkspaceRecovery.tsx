import type {
  InventoryDifferenceCounts,
  WorkspaceInventoryComparison,
  WorkspaceRestorePlan,
  WorkspaceRestoreStatus,
} from '@rabbitden/contracts';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { SaveHandoff } from '../components/SaveHandoff';
import { ScanHistory } from '../components/ScanHistory';
import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { displayPath, formatDate, plural } from '../lib/format';
import { refreshWorkspaceEvidence } from '../lib/library-queries';
import { PortableFolderTransfer } from './PortableFolderTransfer';
import { WorkspaceDiagnostics } from './WorkspaceDiagnostics';

type RecoveryClient = NonNullable<ApplicationClient['recovery']>;
type RestoreDestination = Parameters<RecoveryClient['preview']>[1];
type ChangeRequest = Parameters<RecoveryClient['reviewChange']>[0];
type ChangeReview = Awaited<ReturnType<RecoveryClient['reviewChange']>>;

const restoreStatus = {
  ready: 'Ready to restore.',
  restored: 'Workspace restored.',
  destination_in_use: 'The destination already contains workspace files.',
  reserved_destination: 'Choose another folder or select a channel by name.',
  different_platform: 'This backup came from another operating system.',
} satisfies Record<WorkspaceRestoreStatus, string>;

export function WorkspaceRecovery() {
  const { client, data } = useApplication();
  const queryClient = useQueryClient();
  const available = !data.androidLibrary && (client.environment !== 'native' || data.canScan);
  const recovery = available ? client.recovery : null;
  const portable = available ? client.portable : null;
  const saveHandoff = available ? client.saveHandoff : null;
  const diagnostics = !data.androidLibrary ? client.diagnostics : undefined;

  return (
    <div className="recovery-workspace">
      <header className="page-heading">
        <h1 tabIndex={-1}>Workspace recovery</h1>
      </header>
      {recovery && (
        <>
          <BackUpWorkspace client={recovery} />
          <RestoreWorkspace
            client={recovery}
            onWorkspaceChanged={() => refreshWorkspaceEvidence(queryClient, client)}
          />
        </>
      )}
      {saveHandoff && <SaveHandoff client={saveHandoff} />}
      {portable && <PortableFolderTransfer client={portable} clientId={client.id} />}
      {diagnostics && (
        <WorkspaceDiagnostics key={client.id} client={diagnostics} clientId={client.id} />
      )}
      {recovery || portable ? (
        <ScanHistory />
      ) : !diagnostics ? (
        <p>Open the desktop application to back up or restore a workspace.</p>
      ) : null}
    </div>
  );
}

function BackUpWorkspace({ client }: { client: RecoveryClient }) {
  const backup = useMutation({
    networkMode: 'always',
    mutationFn: async () => {
      const path = await client.selectOutput();
      return path ? client.backup(path) : null;
    },
  });

  return (
    <section className="recovery-section" aria-labelledby="backup-heading">
      <div className="recovery-section-heading">
        <div>
          <h2 id="backup-heading">Back up this workspace</h2>
          <p>Save the local inventory, folder paths, and scan history in a single file.</p>
        </div>
        <Button disabled={backup.isPending} focusableWhenDisabled onClick={() => backup.mutate()}>
          {backup.isPending ? 'Saving backup…' : 'Save backup'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {backup.error ? (
          <p className="recovery-error">{errorMessage(backup.error)}</p>
        ) : backup.data ? (
          <p>
            Backup saved to <code>{displayPath(backup.data.path)}</code>
          </p>
        ) : null}
      </div>
    </section>
  );
}

function RestoreWorkspace({
  client,
  onWorkspaceChanged,
}: {
  client: RecoveryClient;
  onWorkspaceChanged: () => Promise<void>;
}) {
  const heading = useId();
  const destinationLabel = useId();
  const details = useId();
  const changeDetails = useId();
  const queryClient = useQueryClient();
  const mutationKey = ['workspace-recovery-form', heading] as const;
  const submittedReview = useRef<object | null>(null);
  const [mode, setMode] = useState<'restore' | 'undo'>('restore');
  const [archive, setArchive] = useState<string | null>(null);
  const [currentBackup, setCurrentBackup] = useState<string | null>(null);
  const [channel, setChannel] = useState<'stable' | 'preview' | null>(null);
  const [directory, setDirectory] = useState<string | null>(null);
  const destination: RestoreDestination | null = channel
    ? { kind: 'channel', channel }
    : directory
      ? { kind: 'directory', path: directory }
      : null;

  const preview = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: (request: { archive: string; destination: RestoreDestination }) =>
      client.preview(request.archive, request.destination),
  });
  const restore = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: (request: {
      archive: string;
      destination: RestoreDestination;
      fingerprint: string;
    }) => client.restore(request.archive, request.destination, request.fingerprint),
    onSuccess: onWorkspaceChanged,
  });
  const changeReview = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: client.reviewChange,
  });
  const changeApply = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: ({ request, fingerprint }: { request: ChangeRequest; fingerprint: string }) =>
      client.applyChange(request, fingerprint),
    onSuccess: () => {
      preview.reset();
      return onWorkspaceChanged();
    },
  });
  const destinationBackup = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: async (request: { destination: RestoreDestination; databasePath: string }) => {
      const path = await client.selectDestinationOutput();
      return path
        ? client.backupDestination(request.destination, request.databasePath, path)
        : null;
    },
  });
  const resetReview = () => {
    preview.reset();
    restore.reset();
    destinationBackup.reset();
    changeReview.reset();
    changeApply.reset();
  };
  const isUndo = mode === 'undo';
  const canReview = Boolean(archive && destination && (!isUndo || currentBackup));
  const archiveLabel = isUndo ? 'Choose previous backup' : 'Choose backup';
  const currentBackupLabel = isUndo ? 'Choose installed backup' : 'Choose destination backup';
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: (kind: 'archive' | 'directory' | 'currentBackup') => {
      if (kind === 'directory') return client.selectDirectory();
      if (kind === 'archive' && !isUndo) return client.selectArchive();
      return client.selectArchive(kind === 'archive' ? archiveLabel : currentBackupLabel);
    },
  });
  const busy =
    picker.isPending ||
    preview.isPending ||
    restore.isPending ||
    destinationBackup.isPending ||
    changeReview.isPending ||
    changeApply.isPending;
  const result = restore.isError ? undefined : (restore.data ?? preview.data);
  const canBackUpDestination =
    result?.status === 'destination_in_use' && !!result.inventoryComparison;
  const fingerprint = result?.status === 'ready' ? result.fingerprint : null;
  const showChangeDetails = !changeApply.isSuccess && !changeApply.isError;
  const failure =
    picker.error ??
    changeApply.error ??
    changeReview.error ??
    restore.error ??
    preview.error ??
    destinationBackup.error;
  const isBusy = () => busy || queryClient.isMutating({ mutationKey }) > 0;

  function choose(kind: 'archive' | 'directory' | 'currentBackup') {
    if (isBusy()) return;
    picker.mutate(kind, {
      onSuccess: (path) => {
        if (!path) return;
        if (kind === 'currentBackup') {
          setCurrentBackup(path);
          destinationBackup.reset();
          changeReview.reset();
          changeApply.reset();
          return;
        }
        if (kind === 'archive') setArchive(path);
        else setDirectory(path);
        setCurrentBackup(null);
        resetReview();
      },
    });
  }

  function switchMode() {
    if (isBusy()) return;
    const applied = changeApply.isSuccess ? changeApply.variables?.request : null;
    setMode(isUndo ? 'restore' : 'undo');
    setArchive(applied?.kind === 'replace' ? applied.currentBackup : null);
    setCurrentBackup(applied?.kind === 'replace' ? applied.archive : null);
    picker.reset();
    resetReview();
  }

  function review() {
    if (isBusy() || !archive || !destination) return;
    picker.reset();
    restore.reset();
    destinationBackup.reset();
    changeReview.reset();
    changeApply.reset();
    preview.mutate({ archive, destination });
  }

  function backUpDestination() {
    if (isBusy() || !destination || !result || !canBackUpDestination) return;
    picker.reset();
    changeReview.reset();
    changeApply.reset();
    destinationBackup.mutate(
      { destination, databasePath: result.databasePath },
      {
        onSuccess: (backup) => {
          if (backup) setCurrentBackup(backup.path);
        },
      },
    );
  }

  function apply() {
    const reviewed = preview.variables;
    if (
      isBusy() ||
      !archive ||
      !destination ||
      !fingerprint ||
      !reviewed ||
      submittedReview.current === reviewed
    )
      return;
    submittedReview.current = reviewed;
    picker.reset();
    restore.mutate({ archive, destination, fingerprint });
  }

  function reviewChange() {
    if (isBusy() || !archive || !destination || !currentBackup) return;
    picker.reset();
    changeApply.reset();
    changeReview.mutate({
      kind: isUndo ? 'undo' : 'replace',
      archive,
      currentBackup,
      destination,
    });
  }

  function applyChange() {
    if (
      isBusy() ||
      !changeReview.data ||
      !changeReview.variables ||
      submittedReview.current === changeReview.variables ||
      changeApply.isSuccess ||
      changeApply.isError
    )
      return;
    submittedReview.current = changeReview.variables;
    picker.reset();
    changeApply.mutate({
      request: changeReview.variables,
      fingerprint: changeReview.data.fingerprint,
    });
  }

  return (
    <section className="recovery-section" aria-labelledby={heading}>
      <div className="recovery-section-heading">
        <div>
          <h2 id={heading}>{isUndo ? 'Undo a replacement' : 'Restore a backup'}</h2>
          <p>
            {isUndo
              ? 'Select the two backups used in the replacement.'
              : 'Review the backup before changing a workspace.'}
          </p>
        </div>
        <Button variant="secondary" disabled={busy} focusableWhenDisabled onClick={switchMode}>
          {isUndo ? 'Back to restore' : 'Undo a replacement'}
        </Button>
      </div>
      <div className="recovery-fields">
        <div className="recovery-field">
          <Button
            variant="secondary"
            disabled={busy}
            focusableWhenDisabled
            onClick={() => choose('archive')}
          >
            {archiveLabel}
          </Button>
          {archive && <code>{displayPath(archive)}</code>}
        </div>
        <div className="recovery-field">
          <label htmlFor={destinationLabel}>{isUndo ? 'Workspace' : 'Restore to'}</label>
          <NativeSelect
            id={destinationLabel}
            value={channel ?? 'directory'}
            disabled={busy}
            onChange={(event) => {
              if (isBusy()) return;
              const target = event.currentTarget.value;
              setChannel(target === 'stable' || target === 'preview' ? target : null);
              setCurrentBackup(null);
              picker.reset();
              resetReview();
            }}
          >
            <option value="directory">Separate folder</option>
            <option value="stable">Stable channel</option>
            <option value="preview">Preview channel</option>
          </NativeSelect>
          {channel === null && (
            <Button
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => choose('directory')}
            >
              Choose folder
            </Button>
          )}
          {channel === null && directory && <code>{displayPath(directory)}</code>}
        </div>
        {isUndo && (
          <div className="recovery-field">
            <Button
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => choose('currentBackup')}
            >
              {currentBackupLabel}
            </Button>
            {currentBackup && <code>{displayPath(currentBackup)}</code>}
          </div>
        )}
      </div>
      <div className="workspace-recovery-actions">
        <Button
          variant="secondary"
          disabled={!canReview || busy}
          focusableWhenDisabled={canReview}
          onClick={isUndo ? reviewChange : review}
        >
          {preview.isPending || (isUndo && changeReview.isPending)
            ? 'Checking backups…'
            : isUndo
              ? 'Review undo'
              : 'Review restore'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {failure ? (
          <p className="recovery-error">{errorMessage(failure)}</p>
        ) : changeApply.data ? (
          <p>{isUndo ? 'Replacement undone.' : 'Workspace replaced.'}</p>
        ) : changeReview.data ? (
          <p>{isUndo ? 'Ready to undo.' : 'Ready to replace.'}</p>
        ) : destinationBackup.data ? (
          <p>
            Destination backup saved to <code>{displayPath(destinationBackup.data.path)}</code>
          </p>
        ) : result ? (
          <p>{restoreStatus[result.status]}</p>
        ) : null}
      </div>
      {result && !changeReview.data && <RestoreDetails id={details} plan={result} />}
      {!isUndo && (
        <div className="workspace-recovery-actions">
          {canBackUpDestination && (
            <Button
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={backUpDestination}
            >
              {destinationBackup.isPending ? 'Saving destination backup…' : 'Back up destination'}
            </Button>
          )}
          {!changeReview.data && (
            <Button
              disabled={!preview.data || busy || fingerprint === null}
              focusableWhenDisabled={!!preview.data}
              aria-describedby={result ? details : undefined}
              onClick={apply}
            >
              {restore.isPending ? 'Restoring workspace…' : 'Restore workspace'}
            </Button>
          )}
        </div>
      )}
      {canBackUpDestination && (
        <div className="workspace-recovery-actions">
          <Button
            variant="secondary"
            disabled={busy}
            focusableWhenDisabled
            onClick={() => choose('currentBackup')}
          >
            {currentBackupLabel}
          </Button>
          {currentBackup && <code>{displayPath(currentBackup)}</code>}
          {currentBackup && (
            <Button
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={reviewChange}
            >
              {changeReview.isPending ? 'Checking backups…' : 'Review replacement'}
            </Button>
          )}
        </div>
      )}
      {changeReview.data && (
        <>
          {showChangeDetails && <ChangeDetails id={changeDetails} plan={changeReview.data} />}
          <div className="workspace-recovery-actions">
            <Button
              disabled={busy || changeApply.isSuccess || changeApply.isError}
              focusableWhenDisabled
              aria-describedby={showChangeDetails ? changeDetails : undefined}
              onClick={applyChange}
            >
              {changeApply.isPending
                ? 'Updating workspace…'
                : isUndo
                  ? 'Undo replacement'
                  : 'Replace workspace'}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

function ChangeDetails({ id, plan }: { id: string; plan: ChangeReview }) {
  return (
    <div className="recovery-details">
      <dl id={id}>
        <dt>Workspace</dt>
        <dd>
          <code>{displayPath(plan.databasePath)}</code>
        </dd>
        <dt>Restore from</dt>
        <dd>
          <code>{displayPath(plan.incoming.path)}</code>
        </dd>
        <dt>Current backup</dt>
        <dd>
          <code>{displayPath(plan.preserved.path)}</code>
        </dd>
      </dl>
      <InventoryComparison
        comparison={plan.inventoryComparison}
        pending={plan.pendingCopyComparison}
      />
      <p>This action replaces the workspace records. Check the paths above before continuing.</p>
    </div>
  );
}

function RestoreDetails({ id, plan }: { id: string; plan: WorkspaceRestorePlan }) {
  return (
    <div className="recovery-details">
      <dl id={id}>
        <dt>Backup created</dt>
        <dd>{formatDate(plan.backup.createdAt)}</dd>
        <dt>Destination</dt>
        <dd>
          <code>{displayPath(plan.databasePath)}</code>
        </dd>
        <dt>Backup contents</dt>
        <dd>
          {plural(plan.backup.files, 'file')} · {plural(plan.backup.roots, 'folder')}
        </dd>
      </dl>
      {plan.inventoryComparison && <InventoryComparison comparison={plan.inventoryComparison} />}
      {plan.status === 'destination_in_use' && (
        <p>
          {plan.inventoryComparison ? '' : 'Inventory comparison is unavailable. '}
          Choose an unused destination to keep both workspaces.
        </p>
      )}
      {plan.status === 'restored' && (
        <p>Rescan or rebind the saved folders to confirm current access.</p>
      )}
    </div>
  );
}

const differenceRows = [
  ['Only in backup', 'onlyInBackup'],
  ['Only in destination', 'onlyInDestination'],
  ['Changed', 'changed'],
] as const;

function RecordDifferenceTable({
  caption,
  counts,
}: {
  caption: string;
  counts: InventoryDifferenceCounts;
}) {
  const rows = differenceRows.filter(([, field]) => counts[field] > 0);
  if (rows.length === 0) return null;

  return (
    <table className="recovery-comparison">
      <caption>{caption}</caption>
      <tbody>
        {rows.map(([label, field]) => (
          <tr key={field}>
            <th scope="row">{label}</th>
            <td>{counts[field].toLocaleString()}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function InventoryComparison({
  comparison,
  pending,
}: {
  comparison: WorkspaceInventoryComparison;
  pending?: InventoryDifferenceCounts;
}) {
  return (
    <>
      <RecordDifferenceTable
        caption="Save snapshot differences"
        counts={comparison.saveSnapshots}
      />
      <RecordDifferenceTable
        caption="Practice plan differences"
        counts={comparison.practicePlans}
      />
      <RecordDifferenceTable
        caption="Practice attempt differences"
        counts={comparison.practiceAttempts}
      />
      <table className="recovery-comparison">
        <caption>Inventory differences</caption>
        <thead>
          <tr>
            <th scope="col">Difference</th>
            <th scope="col">Folders</th>
            <th scope="col">Files</th>
            {pending && <th scope="col">Pending copies</th>}
          </tr>
        </thead>
        <tbody>
          {differenceRows.map(([label, field]) => (
            <tr key={field}>
              <th scope="row">{label}</th>
              <td>{comparison.roots[field].toLocaleString()}</td>
              <td>{comparison.files[field].toLocaleString()}</td>
              {pending && <td>{pending[field].toLocaleString()}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}
