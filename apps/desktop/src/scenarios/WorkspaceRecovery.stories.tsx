import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';
import type { WorkspaceBackup, WorkspaceRestorePlan } from '@rabbitden/contracts';
import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const archive = '/fixtures/workspace-backup.sqlite3';
const directory = '/fixtures/recovered';
const backup: WorkspaceBackup = {
  path: archive,
  formatVersion: 1,
  schemaVersion: 5,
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
};
const complete: WorkspaceRestorePlan = { ...ready, status: 'restored', fingerprint: null };
type RecoveryClient = NonNullable<ApplicationClient['recovery']>;

function fixture(overrides: Partial<RecoveryClient> = {}): ApplicationClient {
  return {
    ...createFixtureClient('recovery-scenario', emptyLibrary),
    environment: 'fixture',
    recovery: {
      selectArchive: async () => archive,
      selectOutput: async () => archive,
      selectDirectory: async () => directory,
      backup: async () => backup,
      preview: async () => ready,
      restore: async () => complete,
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

export const DestinationInUse: Story = {
  args: {
    client: fixture({
      preview: async () => ({ ...ready, status: 'destination_in_use', fingerprint: null }),
    }),
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Choose backup' }));
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Restore to' }), 'stable');
    await userEvent.click(canvas.getByRole('button', { name: 'Review restore' }));
    await expect(
      await canvas.findByText('The destination already contains workspace files.'),
    ).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Restore workspace' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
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
