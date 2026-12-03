import { useId, useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import type {
  WorkspaceInventoryComparison,
  WorkspaceRestorePlan,
  WorkspaceRestoreStatus,
} from '@rabbitden/contracts';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { ScanHistory } from '../components/ScanHistory';
import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatDate, plural } from '../lib/format';

type RecoveryClient = NonNullable<ApplicationClient['recovery']>;
type RestoreDestination = Parameters<RecoveryClient['preview']>[1];

const restoreStatus = {
  ready: 'Ready to restore.',
  restored: 'Workspace restored.',
  destination_in_use: 'The destination already contains workspace files.',
  reserved_destination: 'Choose another folder or select a channel by name.',
  different_platform: 'This backup came from another operating system.',
} satisfies Record<WorkspaceRestoreStatus, string>;

export function WorkspaceRecovery() {
  const { client } = useApplication();

  return (
    <div className="recovery-workspace">
      <header className="page-heading">
        <h1>Workspace recovery</h1>
      </header>
      {client.recovery ? (
        <>
          <BackUpWorkspace client={client.recovery} />
          <RestoreWorkspace client={client.recovery} />
          <ScanHistory />
        </>
      ) : (
        <p>Open the desktop application to back up or restore a workspace.</p>
      )}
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
        <Button
          aria-disabled={backup.isPending}
          onClick={() => {
            if (!backup.isPending) backup.mutate();
          }}
        >
          {backup.isPending ? 'Saving backup…' : 'Save backup'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {backup.error ? (
          <p className="recovery-error">{errorMessage(backup.error)}</p>
        ) : backup.data ? (
          <p>
            Backup saved to <code>{backup.data.path}</code>
          </p>
        ) : null}
      </div>
    </section>
  );
}

function RestoreWorkspace({ client }: { client: RecoveryClient }) {
  const heading = useId();
  const destinationLabel = useId();
  const details = useId();
  const [archive, setArchive] = useState<string | null>(null);
  const [channel, setChannel] = useState<'stable' | 'preview' | null>(null);
  const [directory, setDirectory] = useState<string | null>(null);
  const destination: RestoreDestination | null = channel
    ? { kind: 'channel', channel }
    : directory
      ? { kind: 'directory', path: directory }
      : null;

  const preview = useMutation({
    networkMode: 'always',
    mutationFn: (request: { archive: string; destination: RestoreDestination }) =>
      client.preview(request.archive, request.destination),
  });
  const restore = useMutation({
    networkMode: 'always',
    mutationFn: (request: {
      archive: string;
      destination: RestoreDestination;
      fingerprint: string;
    }) => client.restore(request.archive, request.destination, request.fingerprint),
  });
  const destinationBackup = useMutation({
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
  };
  const picker = useMutation({
    networkMode: 'always',
    mutationFn: (kind: 'archive' | 'directory') =>
      kind === 'archive' ? client.selectArchive() : client.selectDirectory(),
  });
  const busy =
    picker.isPending || preview.isPending || restore.isPending || destinationBackup.isPending;
  const result = restore.isError ? undefined : (restore.data ?? preview.data);
  const canBackUpDestination =
    result?.status === 'destination_in_use' && !!result.inventoryComparison;
  const fingerprint = result?.status === 'ready' ? result.fingerprint : null;
  const failure = picker.error ?? restore.error ?? preview.error ?? destinationBackup.error;

  function choose(kind: 'archive' | 'directory') {
    if (busy) return;
    picker.mutate(kind, {
      onSuccess: (path) => {
        if (!path) return;
        if (kind === 'archive') setArchive(path);
        else setDirectory(path);
        resetReview();
      },
    });
  }

  function review() {
    if (busy || !archive || !destination) return;
    picker.reset();
    restore.reset();
    destinationBackup.reset();
    preview.mutate({ archive, destination });
  }

  function backUpDestination() {
    if (busy || !destination || !result || !canBackUpDestination) return;
    picker.reset();
    destinationBackup.mutate({ destination, databasePath: result.databasePath });
  }

  function apply() {
    if (busy || !archive || !destination || !fingerprint) return;
    picker.reset();
    restore.mutate({ archive, destination, fingerprint });
  }

  return (
    <section className="recovery-section" aria-labelledby={heading}>
      <div className="recovery-section-heading">
        <div>
          <h2 id={heading}>Restore a backup</h2>
          <p>Review the backup and choose an unused workspace.</p>
        </div>
      </div>
      <div className="recovery-fields">
        <div className="recovery-field">
          <Button variant="secondary" aria-disabled={busy} onClick={() => choose('archive')}>
            Choose backup
          </Button>
          {archive && <code>{archive}</code>}
        </div>
        <div className="recovery-field">
          <label htmlFor={destinationLabel}>Restore to</label>
          <NativeSelect
            id={destinationLabel}
            value={channel ?? 'directory'}
            disabled={busy}
            onChange={(event) => {
              const target = event.currentTarget.value;
              setChannel(target === 'stable' || target === 'preview' ? target : null);
              picker.reset();
              resetReview();
            }}
          >
            <NativeSelectOption value="directory">Separate folder</NativeSelectOption>
            <NativeSelectOption value="stable">Stable channel</NativeSelectOption>
            <NativeSelectOption value="preview">Preview channel</NativeSelectOption>
          </NativeSelect>
          {channel === null && (
            <Button variant="secondary" aria-disabled={busy} onClick={() => choose('directory')}>
              Choose folder
            </Button>
          )}
          {channel === null && directory && <code>{directory}</code>}
        </div>
      </div>
      <div className="workspace-recovery-actions">
        <Button
          variant="secondary"
          disabled={!archive || !destination}
          aria-disabled={busy}
          onClick={review}
        >
          {preview.isPending ? 'Checking backup…' : 'Review restore'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {failure ? (
          <p className="recovery-error">{errorMessage(failure)}</p>
        ) : destinationBackup.data ? (
          <p>
            Destination backup saved to <code>{destinationBackup.data.path}</code>
          </p>
        ) : result ? (
          <p>{restoreStatus[result.status]}</p>
        ) : null}
      </div>
      {result && <RestoreDetails id={details} plan={result} />}
      <div className="workspace-recovery-actions">
        {canBackUpDestination && (
          <Button variant="secondary" aria-disabled={busy} onClick={backUpDestination}>
            {destinationBackup.isPending ? 'Saving destination backup…' : 'Back up destination'}
          </Button>
        )}
        <Button
          disabled={!preview.data}
          aria-disabled={busy || fingerprint === null}
          aria-describedby={result ? details : undefined}
          onClick={apply}
        >
          {restore.isPending ? 'Restoring workspace…' : 'Restore workspace'}
        </Button>
      </div>
    </section>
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
          <code>{plan.databasePath}</code>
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
          Choose an unused destination to restore this backup.
        </p>
      )}
      {plan.status === 'restored' && (
        <p>Rescan or rebind the saved folders to confirm current access.</p>
      )}
    </div>
  );
}

function InventoryComparison({ comparison }: { comparison: WorkspaceInventoryComparison }) {
  const differences = [
    ['Only in backup', 'onlyInBackup'],
    ['Only in destination', 'onlyInDestination'],
    ['Changed', 'changed'],
  ] as const;

  return (
    <table className="recovery-comparison">
      <caption>Inventory differences</caption>
      <thead>
        <tr>
          <th scope="col">Difference</th>
          <th scope="col">Folders</th>
          <th scope="col">Files</th>
        </tr>
      </thead>
      <tbody>
        {differences.map(([label, field]) => (
          <tr key={field}>
            <th scope="row">{label}</th>
            <td>{comparison.roots[field].toLocaleString()}</td>
            <td>{comparison.files[field].toLocaleString()}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
