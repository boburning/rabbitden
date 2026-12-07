import type { ScanJob, WorkspaceBackup, WorkspaceRestorePlan } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const archive = '/fixtures/workspace-backup.sqlite3';
const directory = '/fixtures/recovered';
const backup: WorkspaceBackup = {
  path: archive,
  formatVersion: 1,
  schemaVersion: 11,
  createdAt: '2026-12-02T12:00:00Z',
  sourceChannel: 'stable',
  sourcePlatform: 'linux',
  roots: 1,
  files: 12,
  scanAttempts: 2,
};
const ready: WorkspaceRestorePlan = {
  backup,
  databasePath: `${directory}/library.sqlite3`,
  destinationChannel: null,
  status: 'ready',
  fingerprint: 'synthetic-review',
  inventoryComparison: null,
};
const complete: WorkspaceRestorePlan = { ...ready, status: 'restored', fingerprint: null };
type RecoveryClient = NonNullable<ApplicationClient['recovery']>;
const occupied = {
  ...ready,
  status: 'destination_in_use',
  fingerprint: null,
  inventoryComparison: {
    roots: { onlyInBackup: 0, onlyInDestination: 1, changed: 1 },
    files: { onlyInBackup: 2, onlyInDestination: 3, changed: 4 },
    saveSnapshots: { onlyInBackup: 0, onlyInDestination: 1, changed: 0 },
    practicePlans: { onlyInBackup: 0, onlyInDestination: 1, changed: 0 },
    practiceAttempts: { onlyInBackup: 0, onlyInDestination: 2, changed: 1 },
  },
} satisfies WorkspaceRestorePlan;

const reviewChange: RecoveryClient['reviewChange'] = async (request) => ({
  incoming: { ...backup, path: request.archive },
  preserved: { ...backup, path: request.currentBackup },
  databasePath: ready.databasePath,
  destinationChannel: request.destination.kind === 'channel' ? request.destination.channel : null,
  inventoryComparison:
    request.kind === 'replace'
      ? occupied.inventoryComparison
      : {
          ...occupied.inventoryComparison,
          practicePlans: { onlyInBackup: 1, onlyInDestination: 0, changed: 0 },
          practiceAttempts: { onlyInBackup: 2, onlyInDestination: 0, changed: 1 },
        },
  pendingCopyComparison: { onlyInBackup: 1, onlyInDestination: 0, changed: 0 },
  fingerprint: `review-${request.kind}`,
});

const applyChange: RecoveryClient['applyChange'] = async (request) => ({
  databasePath: ready.databasePath,
  preservedBackup: request.currentBackup,
  revision: '3',
});

function fixture(overrides: Partial<RecoveryClient> = {}): ApplicationClient {
  return {
    ...createFixtureClient('recovery-scenario', emptyLibrary),
    environment: 'fixture',
    recovery: {
      selectArchive: async () => archive,
      selectOutput: async () => archive,
      selectDestinationOutput: async () => null,
      selectDirectory: async () => directory,
      backup: async () => backup,
      backupDestination: async () => backup,
      preview: async () => ready,
      restore: async () => complete,
      reviewChange,
      applyChange,
      ...overrides,
    },
  };
}

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/recovery' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const restoreCopy = fn<RecoveryClient['restore']>(async () => complete);

export const ReviewAndRestore: Story = {
  args: { client: fixture({ restore: restoreCopy }) },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: 'Recovery' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    await expect(canvas.getByRole('button', { name: 'Review restore' })).toBeDisabled();
    await userEvent.click(canvas.getByRole('button', { name: 'Save backup' }));
    await expect(await canvas.findByText(/Backup saved to/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Choose backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose folder' }));
    const review = canvas.getByRole('button', { name: 'Review restore' });
    review.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Ready to restore.')).toBeVisible();
    await expect(review).toHaveFocus();
    await expect(canvas.getByText('12 files · 1 folder')).toBeVisible();
    await expect(restoreCopy).not.toHaveBeenCalled();

    await userEvent.tab();
    const apply = canvas.getByRole('button', { name: 'Restore workspace' });
    await expect(apply).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Workspace restored.')).toBeVisible();
    await expect(apply).toHaveFocus();
    await expect(restoreCopy).toHaveBeenCalledWith(
      archive,
      { kind: 'directory', path: directory },
      'synthetic-review',
    );
  },
};

const rejectChanged = fn<RecoveryClient['restore']>(async () => {
  throw new ApplicationError({
    code: 'workspace_restore_changed',
    message: 'The restore preview changed. Review it again.',
  });
});

export const ReviewChanged: Story = {
  args: { client: fixture({ restore: rejectChanged }) },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Choose backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose folder' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await expect(await canvas.findByText('Ready to restore.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Restore workspace' }));
    await expect(
      await canvas.findByText('The restore preview changed. Review it again.'),
    ).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Restore workspace' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    const destination = canvas.getByRole('combobox', { name: 'Restore to' });
    await userEvent.selectOptions(destination, 'preview');
    await expect(
      canvas.queryByText('The restore preview changed. Review it again.'),
    ).not.toBeInTheDocument();
    await expect(canvas.getByRole('button', { name: 'Restore workspace' })).toBeDisabled();
  },
};

const destinationArchive = '/fixtures/destination-backup.sqlite3';
const saveDestinationBackup = fn<RecoveryClient['backupDestination']>(async () => ({
  ...backup,
  path: destinationArchive,
}));
const pickDestinationOutput = fn<RecoveryClient['selectDestinationOutput']>(
  async () => destinationArchive,
);

export const DestinationInUse: Story = {
  beforeEach: () => {
    pickDestinationOutput.mockResolvedValueOnce(null);
  },
  args: {
    client: fixture({
      selectDestinationOutput: pickDestinationOutput,
      backupDestination: saveDestinationBackup,
      preview: async (_archive, target) => ({
        ...ready,
        status: 'destination_in_use',
        fingerprint: null,
        inventoryComparison:
          target.kind === 'channel' && target.channel === 'stable'
            ? {
                roots: { onlyInBackup: 0, onlyInDestination: 1, changed: 1 },
                files: { onlyInBackup: 2, onlyInDestination: 3, changed: 4 },
                saveSnapshots: { onlyInBackup: 0, onlyInDestination: 0, changed: 0 },
                practicePlans: { onlyInBackup: 0, onlyInDestination: 0, changed: 0 },
                practiceAttempts: { onlyInBackup: 0, onlyInDestination: 0, changed: 0 },
              }
            : null,
      }),
    }),
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Choose backup' }));
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Restore to' }), 'stable');
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await expect(
      await canvas.findByText('The destination already contains workspace files.'),
    ).toBeVisible();
    await expect(canvas.getByRole('table', { name: 'Inventory differences' })).toBeVisible();
    await expect(canvas.queryByRole('table', { name: 'Save snapshot differences' })).toBeNull();
    await expect(canvas.queryByRole('table', { name: 'Practice plan differences' })).toBeNull();
    await expect(canvas.queryByRole('table', { name: 'Practice attempt differences' })).toBeNull();
    await expect(canvas.getByRole('rowheader', { name: 'Only in destination' })).toBeVisible();
    await expect(canvas.getByRole('row', { name: 'Changed 1 4' })).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Restore workspace' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    const saveDestination = canvas.getByRole('button', { name: 'Back up destination' });
    saveDestination.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(saveDestination).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(saveDestinationBackup).not.toHaveBeenCalled();
    await expect(saveDestination).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Destination backup saved to/)).toBeVisible();
    await expect(saveDestinationBackup).toHaveBeenCalledWith(
      { kind: 'channel', channel: 'stable' },
      ready.databasePath,
      destinationArchive,
    );
    await expect(saveDestination).toHaveFocus();
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Restore to' }), 'preview');
    await expect(canvas.queryByRole('table', { name: 'Inventory differences' })).toBeNull();
    await expect(canvas.queryByText(/Destination backup saved to/)).toBeNull();
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await expect(await canvas.findByText(/Inventory comparison is unavailable/)).toBeVisible();
  },
};

const appliedChange = fn<RecoveryClient['applyChange']>(applyChange);

export const ReplaceAndUndo: Story = {
  args: {
    client: fixture({
      preview: async () => occupied,
      selectDestinationOutput: async () => destinationArchive,
      backupDestination: async () => ({ ...backup, path: destinationArchive }),
      applyChange: appliedChange,
    }),
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Choose backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose folder' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Back up destination' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Review replacement' }));
    await expect(await canvas.findByText('Ready to replace.')).toBeVisible();
    const snapshotDifferences = within(
      canvas.getByRole('table', { name: 'Save snapshot differences' }),
    );
    await expect(
      snapshotDifferences.getByRole('row', { name: 'Only in destination 1' }),
    ).toBeVisible();
    await expect(snapshotDifferences.queryByRole('rowheader', { name: 'Changed' })).toBeNull();
    const planDifferences = () =>
      within(canvas.getByRole('table', { name: 'Practice plan differences' }));
    const attemptDifferences = () =>
      within(canvas.getByRole('table', { name: 'Practice attempt differences' }));
    await expect(
      planDifferences().getByRole('row', { name: 'Only in destination 1' }),
    ).toBeVisible();
    await expect(
      attemptDifferences().getByRole('row', { name: 'Only in destination 2' }),
    ).toBeVisible();
    await expect(attemptDifferences().getByRole('row', { name: 'Changed 1' })).toBeVisible();
    await expect(canvas.getByRole('columnheader', { name: 'Pending copies' })).toBeVisible();
    await expect(appliedChange).not.toHaveBeenCalled();

    const replace = canvas.getByRole('button', { name: 'Replace workspace' });
    replace.focus();
    replace.click();
    replace.click();
    await expect(await canvas.findByText('Workspace replaced.')).toBeVisible();
    await expect(replace).toHaveFocus();
    await expect(replace).toHaveAttribute('aria-disabled', 'true');
    await expect(appliedChange).toHaveBeenCalledTimes(1);
    await expect(appliedChange).toHaveBeenCalledWith(
      {
        kind: 'replace',
        archive,
        currentBackup: destinationArchive,
        destination: { kind: 'directory', path: directory },
      },
      'review-replace',
    );

    await userEvent.click(canvas.getByRole('button', { name: 'Undo a replacement' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review undo' }));
    await expect(await canvas.findByText('Ready to undo.')).toBeVisible();
    await expect(planDifferences().getByRole('row', { name: 'Only in backup 1' })).toBeVisible();
    await expect(attemptDifferences().getByRole('row', { name: 'Only in backup 2' })).toBeVisible();
    const undo = canvas.getByRole('button', { name: 'Undo replacement' });
    undo.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Replacement undone.')).toBeVisible();
    await expect(undo).toHaveFocus();
    await expect(appliedChange).toHaveBeenCalledWith(
      {
        kind: 'undo',
        archive: destinationArchive,
        currentBackup: archive,
        destination: { kind: 'directory', path: directory },
      },
      'review-undo',
    );
  },
};

const refuseUndo = fn<RecoveryClient['applyChange']>(async () => {
  throw new ApplicationError({
    code: 'workspace_restore_unavailable',
    message:
      'The workspace changed after replacement. Restore the previous backup to a separate workspace.',
  });
});

export const UndoConflictsWithLaterWork: Story = {
  args: {
    client: fixture({
      selectArchive: async (title) =>
        title === 'Choose previous backup' ? destinationArchive : archive,
      applyChange: refuseUndo,
    }),
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Undo a replacement' }));
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Workspace' }), 'preview');
    await userEvent.click(canvas.getByRole('button', { name: 'Choose previous backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose installed backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review undo' }));
    await expect(await canvas.findByText('Ready to undo.')).toBeVisible();
    const undo = canvas.getByRole('button', { name: 'Undo replacement' });
    undo.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/The workspace changed after replacement/)).toBeVisible();
    await expect(undo).toHaveFocus();
    await expect(undo).toHaveAttribute('aria-disabled', 'true');
    await userEvent.keyboard('{Enter}');
    await expect(refuseUndo).toHaveBeenCalledTimes(1);
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Workspace' }), 'stable');
    await expect(canvas.getByRole('button', { name: 'Review undo' })).toBeDisabled();
    await expect(
      canvas.queryByRole('button', { name: 'Undo replacement' }),
    ).not.toBeInTheDocument();
  },
};

const pickAgain = fn<RecoveryClient['selectArchive']>(async () => {
  throw new Error('The backup picker could not open.');
});

export const DestinationChangedAfterReview: Story = {
  beforeEach: () => {
    pickAgain.mockResolvedValueOnce(archive);
  },
  args: {
    client: fixture({
      selectArchive: pickAgain,
      restore: async () => {
        throw new ApplicationError({
          code: 'workspace_restore_unavailable',
          message: 'The destination now contains workspace files.',
        });
      },
    }),
  },
  play: async ({ canvas, userEvent }) => {
    const choose = await canvas.findByRole('button', { name: 'Choose backup' });
    await userEvent.click(choose);
    await userEvent.click(canvas.getByRole('button', { name: 'Choose folder' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await expect(await canvas.findByText('Ready to restore.')).toBeVisible();
    const apply = canvas.getByRole('button', { name: 'Restore workspace' });
    apply.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('The destination now contains workspace files.'),
    ).toBeVisible();
    await expect(apply).toHaveFocus();
    await expect(apply).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(choose);
    await expect(await canvas.findByText('The backup picker could not open.')).toBeVisible();
    await expect(
      canvas.queryByText('The destination now contains workspace files.'),
    ).not.toBeInTheDocument();
    await expect(apply).toHaveAttribute('aria-disabled', 'true');
  },
};

export const BrowserPreview: Story = {
  args: { client: createFixtureClient('recovery-preview', emptyLibrary) },
  play: async ({ canvas }) => {
    await expect(
      canvas.getByText('Open the desktop application to back up or restore a workspace.'),
    ).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Save backup' })).not.toBeInTheDocument();
  },
};

const latestAttempt: ScanJob = {
  id: 'latest-job',
  rootPath: '/fixtures/newer',
  rebindRootId: null,
  refreshRootId: null,
  retryOf: null,
  state: 'completed',
  cancelRequested: false,
  filesExamined: 2,
  startedAt: '2026-12-02T12:00:00Z',
  updatedAt: '2026-12-02T12:00:02Z',
  errorCode: null,
};
const olderAttempt: ScanJob = {
  ...latestAttempt,
  id: 'older-job',
  rootPath: '/fixtures/older',
  state: 'interrupted',
  startedAt: '2026-12-01T12:00:00Z',
  updatedAt: '2026-12-01T12:00:02Z',
};

let releaseOldWorkspaceHistory: () => void;
const readReplacingHistory = fn<ApplicationClient['readScanJobPage']>(async () => ({
  jobs: [latestAttempt],
  nextCursor: null,
}));

export const WorkspaceChangeRetiresPendingHistory: Story = {
  beforeEach: () => {
    readReplacingHistory.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          releaseOldWorkspaceHistory = () => resolve({ jobs: [olderAttempt], nextCursor: null });
        }),
    );
    return () => releaseOldWorkspaceHistory?.();
  },
  args: {
    client: {
      ...fixture({
        selectArchive: async (title) =>
          title === 'Choose previous backup' ? destinationArchive : archive,
      }),
      readScanActivity: async () => ({ latest: latestAttempt, lastCompletedAt: null }),
      readScanJobPage: readReplacingHistory,
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Scan history'));
    await waitFor(() => expect(readReplacingHistory).toHaveBeenCalledTimes(1));
    await userEvent.click(canvas.getByRole('button', { name: 'Undo a replacement' }));
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Workspace' }), 'stable');
    await userEvent.click(canvas.getByRole('button', { name: 'Choose previous backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose installed backup' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Review undo' }));
    await expect(await canvas.findByText('Ready to undo.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Undo replacement' }));
    await expect(await canvas.findByText('Replacement undone.')).toBeVisible();
    await expect(await canvas.findByText('/fixtures/newer')).toBeVisible();
    await expect(readReplacingHistory).toHaveBeenCalledTimes(2);
    releaseOldWorkspaceHistory();
    await expect(canvas.queryByText('/fixtures/older')).not.toBeInTheDocument();
  },
};

const retryOlder = fn<ApplicationClient['retryScan']>(async () => {
  throw new ApplicationError({
    code: 'filesystem_error',
    message: 'The saved folder is unavailable.',
  });
});

export const RetryAnOlderAttempt: Story = {
  args: {
    client: {
      ...fixture(),
      readCapabilities: async () => ({
        ...(await fixture().readCapabilities()),
        localInventory: true,
        androidLibrary: false,
      }),
      readScanActivity: async () => ({ latest: latestAttempt, lastCompletedAt: null }),
      readScanJobPage: async ({ cursor }) =>
        cursor
          ? { jobs: [olderAttempt], nextCursor: null }
          : { jobs: [latestAttempt], nextCursor: 'older-page' },
      retryScan: retryOlder,
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Scan history'));
    await expect(await canvas.findByText('/fixtures/newer')).toBeVisible();
    const older = canvas.getByRole('button', { name: 'Older attempts' });
    older.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('/fixtures/older')).toBeVisible();
    await expect(older).toHaveFocus();
    await expect(older).toHaveAttribute('aria-disabled', 'true');
    const newest = canvas.getByRole('button', { name: 'Newest attempts' });
    newest.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('/fixtures/newer')).toBeVisible();
    await expect(newest).toHaveFocus();
    await expect(newest).toHaveAttribute('aria-disabled', 'true');
    older.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('/fixtures/older')).toBeVisible();
    const retry = canvas.getByRole('button', { name: 'Retry scan' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(retryOlder).toHaveBeenCalledWith(olderAttempt.id);
    await expect(await canvas.findByText('The saved folder is unavailable.')).toBeVisible();
  },
};

let observedState: ScanJob['state'];
function observedAttempt(): ScanJob {
  return { ...latestAttempt, rootPath: '/fixtures/external', state: observedState };
}

export const ReconcileHistoryWithoutAnEvent: Story = {
  beforeEach: () => {
    observedState = 'running';
  },
  args: {
    client: {
      ...fixture(),
      readScanActivity: async () => ({ latest: observedAttempt(), lastCompletedAt: null }),
      readScanJobPage: async () => ({ jobs: [observedAttempt()], nextCursor: null }),
    },
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('button', { name: 'Cancel scan' })).toBeVisible();
    await userEvent.click(await canvas.findByText('Scan history'));
    await expect(await canvas.findByText(/^Scanning ·/)).toBeVisible();
    observedState = 'interrupted';
    await expect(await canvas.findByText(/^Interrupted ·/)).toBeVisible();
  },
};

let finishFirstHistoryRead: () => void;
const deferredHistory = fn<ApplicationClient['readScanJobPage']>(async () => ({
  jobs: [observedAttempt()],
  nextCursor: null,
}));

export const ReconcileDuringFirstHistoryRead: Story = {
  beforeEach: () => {
    observedState = 'running';
    deferredHistory.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          const firstRead = { jobs: [observedAttempt()], nextCursor: null };
          finishFirstHistoryRead = () => resolve(firstRead);
        }),
    );
  },
  args: {
    client: {
      ...fixture(),
      readScanActivity: async () => ({ latest: observedAttempt(), lastCompletedAt: null }),
      readScanJobPage: deferredHistory,
    },
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('button', { name: 'Cancel scan' })).toBeVisible();
    await userEvent.click(await canvas.findByText('Scan history'));
    try {
      await waitFor(() => expect(deferredHistory).toHaveBeenCalledTimes(1));
      observedState = 'interrupted';
      await expect(await canvas.findByText(/^Interrupted ·/)).toBeVisible();
    } finally {
      finishFirstHistoryRead?.();
    }
    await expect(canvas.queryByText(/^Scanning ·/)).not.toBeInTheDocument();
  },
};

const recoverHistory = fn<ApplicationClient['readScanJobPage']>(async () => ({
  jobs: [],
  nextCursor: null,
}));

export const ReloadScanHistory: Story = {
  beforeEach: () => {
    recoverHistory.mockRejectedValueOnce(new Error('Scan history is temporarily unavailable.'));
  },
  args: {
    client: {
      ...fixture(),
      readScanJobPage: recoverHistory,
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Scan history'));
    await expect(await canvas.findByText('Scan history is temporarily unavailable.')).toBeVisible();
    const reload = canvas.getByRole('button', { name: 'Reload scan history' });
    reload.focus();
    await userEvent.keyboard('{Enter}');
    const empty = await canvas.findByText('No scan attempts yet.');
    await expect(empty).toBeVisible();
    await expect(empty).toHaveFocus();
  },
};

type SaveHandoffClient = NonNullable<ApplicationClient['saveHandoff']>;
const saveReceipt = '/receive/Transferred.receipt.json';
const changedSave = '/receive/Changed.srm';
const receivedSave = '/receive/Received.srm';
const keptSave = '/receive/Separate copy.srm';
const match = {
  snapshotId: 'a'.repeat(32),
  sizeBytes: 8192,
  sha256: 'b'.repeat(64),
  bytesMatch: true,
};
const selectReceivedSave = fn<SaveHandoffClient['selectSave']>(async () => receivedSave);
const verifySave = fn<SaveHandoffClient['verify']>(async (_receipt, source) => ({
  ...match,
  bytesMatch: source === receivedSave,
}));
const keepSave = fn<SaveHandoffClient['keepCopy']>(async () => ({
  snapshotId: match.snapshotId,
  sizeBytes: match.sizeBytes,
  sha256: match.sha256,
  output: keptSave,
  directorySyncError: null,
}));

export const ReviewAndKeepAReceivedSave: Story = {
  args: {
    client: {
      ...fixture(),
      saveHandoff: {
        selectReceipt: async () => saveReceipt,
        selectSave: selectReceivedSave,
        verify: verifySave,
        keepCopy: keepSave,
      },
    },
  },
  beforeEach: () => {
    selectReceivedSave.mockClear();
    verifySave.mockClear();
    keepSave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const verify = await canvas.findByRole('button', { name: 'Verify received save' });
    const keep = canvas.getByRole('button', { name: 'Keep a separate save copy' });
    const pickSave = canvas.getByRole('button', { name: 'Choose received save' });
    await expect(verify).toHaveAttribute('aria-disabled', 'true');
    await expect(keep).toHaveAttribute('aria-disabled', 'true');
    selectReceivedSave.mockResolvedValueOnce(changedSave);
    await userEvent.click(canvas.getByRole('button', { name: 'Choose save receipt' }));
    await expect(await canvas.findByText('Transferred.receipt.json')).toBeVisible();
    await userEvent.click(pickSave);
    await expect(await canvas.findByText('Changed.srm')).toBeVisible();
    await userEvent.click(verify);
    await expect(await canvas.findByText(/The save differs from the receipt/)).toBeVisible();
    await expect(keep).toHaveAttribute('aria-disabled', 'true');
    await expect(keepSave).not.toHaveBeenCalled();

    await userEvent.click(pickSave);
    await expect(await canvas.findByText('Received.srm')).toBeVisible();
    let finishReview: (() => void) | undefined;
    verifySave.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishReview = () => resolve(match);
        }),
    );
    await userEvent.click(verify);
    try {
      pickSave.focus();
      await expect(verify).toHaveTextContent('Verifying save…');
    } finally {
      finishReview?.();
    }
    await canvas.findByText(/matches the receipt byte for byte/);
    await expect(pickSave).toHaveFocus();

    await userEvent.click(verify);
    const review = await canvas.findByText(/matches the receipt byte for byte/);
    await expect(review).toHaveFocus();
    await expect(verifySave).toHaveBeenLastCalledWith(saveReceipt, receivedSave);

    keepSave.mockResolvedValueOnce(null);
    await userEvent.tab();
    await expect(keep).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(keep).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.queryByText(/Kept a verified copy/)).not.toBeInTheDocument();

    keepSave.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_save_snapshot',
        message: 'The received save or receipt changed. Verify them again',
      }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/The received save or receipt changed/)).toBeVisible();
    await expect(keep).toHaveAttribute('aria-disabled', 'true');

    await userEvent.click(verify);
    await expect(await canvas.findByText(/matches the receipt byte for byte/)).toBeVisible();
    await userEvent.click(keep);
    const result = await canvas.findByText(/Kept a verified copy at/);
    await expect(result).toHaveFocus();
    await expect(canvas.getByText(keptSave)).toBeVisible();
    await expect(keepSave).toHaveBeenLastCalledWith(saveReceipt, receivedSave, match);
  },
};

type DiagnosticClient = NonNullable<ApplicationClient['diagnostics']>;
const reviewDiagnostics = fn<DiagnosticClient['preview']>();
const saveDiagnostics = fn<DiagnosticClient['save']>();
const diagnosticsFile = '/fixtures/diagnostic-report.json';

export const ReviewOnlySelectedDiagnosticFieldsBeforeSaving: Story = {
  args: {
    client: {
      ...createFixtureClient('recovery-diagnostics', emptyLibrary),
      diagnostics: { preview: reviewDiagnostics, save: saveDiagnostics },
    },
  },
  beforeEach: () => {
    reviewDiagnostics.mockReset();
    reviewDiagnostics
      .mockResolvedValueOnce({
        contents: '{\n  "formatVersion": 1,\n  "inventory": { "workspaceAvailable": false }\n}\n',
        fingerprint: 'missing-workspace',
      })
      .mockResolvedValueOnce({
        contents: '{\n  "formatVersion": 1,\n  "inventory": { "workspaceAvailable": true }\n}\n',
        fingerprint: 'available-workspace',
      });
    saveDiagnostics.mockReset();
    saveDiagnostics
      .mockResolvedValueOnce(null)
      .mockRejectedValueOnce(
        new ApplicationError({
          code: 'diagnostic_preview_changed',
          message: 'The diagnostic preview changed. Review it again before exporting',
          recordingCode: null,
        }),
      )
      .mockResolvedValueOnce(diagnosticsFile);
  },
  play: async ({ canvas, userEvent }) => {
    const build = await canvas.findByRole('checkbox', { name: 'Build and platform' });
    await expect(build).toBeChecked();
    await userEvent.click(build);
    const review = canvas.getByRole('button', { name: 'Review diagnostic report' });
    await expect(review).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(canvas.getByRole('checkbox', { name: 'Library counts' }));
    await userEvent.click(review);
    const region = await canvas.findByRole('region', { name: 'Report contents' });
    await expect(region).toHaveTextContent('"workspaceAvailable": false');
    await expect(region).not.toHaveTextContent('"runtime"');
    await expect(region).not.toHaveTextContent('"scanJobs"');
    await expect(canvas.getByRole('heading', { name: 'Report contents' })).toHaveFocus();

    const save = canvas.getByRole('button', { name: 'Save diagnostic report…' });
    await userEvent.click(save);
    await expect(saveDiagnostics).toHaveBeenCalledWith(
      {
        runtime: false,
        inventory: true,
        scanJobs: false,
      },
      'missing-workspace',
    );
    await expect(canvas.queryByText(/Report saved to/)).not.toBeInTheDocument();
    await expect(save).not.toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(save);
    await expect(await canvas.findByText(/Review it again before exporting/)).toBeVisible();
    await expect(canvas.queryByRole('region', { name: 'Report contents' })).not.toBeInTheDocument();
    await expect(review).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('region', { name: 'Report contents' })).toHaveTextContent(
      '"workspaceAvailable": true',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Save diagnostic report…' }));
    const savedPath = await canvas.findByText(diagnosticsFile);
    await expect(savedPath).toBeVisible();
    await expect(savedPath.parentElement).toHaveFocus();
    await expect(saveDiagnostics).toHaveBeenLastCalledWith(
      {
        runtime: false,
        inventory: true,
        scanJobs: false,
      },
      'available-workspace',
    );
  },
};

const slowDiagnosticPreview = fn<DiagnosticClient['preview']>();

export const DiagnosticReviewKeepsFocusWhenThePlayerMovesAway: Story = {
  args: {
    client: {
      ...createFixtureClient('recovery-background-diagnostics', emptyLibrary),
      diagnostics: { preview: slowDiagnosticPreview, save: async () => null },
    },
  },
  play: async ({ canvas, userEvent }) => {
    let resolvePreview = () => {};
    slowDiagnosticPreview.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolvePreview = () =>
            resolve({ contents: '{"formatVersion":1}', fingerprint: 'review' });
        }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Review diagnostic report' }));
    await expect(await canvas.findByText('Preparing the report…')).toBeVisible();
    const library = canvas.getByRole('link', { name: 'Library' });
    library.focus();
    resolvePreview();
    await expect(await canvas.findByRole('region', { name: 'Report contents' })).toBeVisible();
    await expect(library).toHaveFocus();
  },
};
