import type { Meta, StoryObj } from '@storybook/react-vite';
import { onlineManager } from '@tanstack/react-query';
import { expect, fn, waitFor, within } from 'storybook/test';

import { ApplicationError } from '../lib/errors';
import { ApplicationScenario } from './ApplicationScenario';
import { createLibraryScenario, createScanActivityScenario } from './library-scenarios';

const meta = { title: 'Screens/Library', component: ApplicationScenario } satisfies Meta<
  typeof ApplicationScenario
>;
export default meta;
type Story = StoryObj<typeof meta>;

function scanActivityFixture(value: unknown) {
  if (
    !value ||
    typeof value !== 'object' ||
    !('id' in value) ||
    value.id !== 'scenario-managed-scan' ||
    !('finishWithoutEvent' in value) ||
    typeof value.finishWithoutEvent !== 'function' ||
    !('failActiveScan' in value) ||
    typeof value.failActiveScan !== 'function'
  )
    throw new Error('The story requires its managed scan fixture.');
  // Storybook erases loader result types; the id and controls identify our own fixture factory.
  return value as ReturnType<typeof createScanActivityScenario>;
}

export const PagedInventory: Story = {
  args: { scenario: 'paged' },
  play: async ({ canvas, userEvent }) => {
    const table = await canvas.findByRole('table');
    await expect(within(table).getAllByRole('row')).toHaveLength(51);
    await expect(canvas.queryByText('Synthetic 52.gbc')).not.toBeInTheDocument();
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic 52.gbc')).toBeVisible();
    await expect(canvas.getByText('2 files on page 2')).toBeVisible();
    await expect(next).toHaveFocus();
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByText('Synthetic 01.gbc')).toBeVisible();
    const search = canvas.getByRole('searchbox', { name: 'Search files' });
    await userEvent.type(search, 'Synthetic 52');
    await expect(await canvas.findByText('Synthetic 52.gbc')).toBeVisible();
    await expect(canvas.queryByText('Synthetic 01.gbc')).not.toBeInTheDocument();
    await expect(search).toHaveFocus();
  },
};

export const PageRetryPreservesFocus: Story = {
  args: { scenario: 'page-recovery' },
  play: async ({ canvas, userEvent }) => {
    const retry = await canvas.findByRole('button', { name: 'Retry page' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByRole('region', { name: 'Library results' })).toHaveFocus();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

const rejectRedirectedRoot = fn(async (_rootId: string) => {
  throw new ApplicationError({
    code: 'root_binding_changed',
    message:
      'The saved folder location changed. Review its current location before scanning again.',
  });
});

export const RedirectedFolderKeepsItsInventory: Story = {
  args: {
    scenario: 'offline',
    client: { ...createLibraryScenario('offline'), refreshRoot: rejectRedirectedRoot },
  },
  play: async ({ canvas, userEvent }) => {
    const folder = await canvas.findByRole('group', { name: '/example/Games/Handheld' });
    const rescan = within(folder).getByRole('button', { name: 'Rescan' });
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await waitFor(() => expect(rescan).toBeEnabled());
    rescan.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The saved folder location changed.',
    );
    await expect(rejectRedirectedRoot).toHaveBeenCalledWith('handheld');
    await expect(rescan).toHaveFocus();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(canvas.queryByText('Inventory updated')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Last scan details' }));
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
  },
};

export const OfflineInventory: Story = {
  args: { scenario: 'offline' },
  beforeEach: () => {
    const online = onlineManager.isOnline();
    onlineManager.setOnline(false);
    return () => onlineManager.setOnline(online);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(
      await canvas.findByRole('complementary', { name: 'Selected file details' }),
    ).toHaveTextContent('Moonlit Meadow.gbc');
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(await canvas.findByText('1 file')).toBeVisible();
    await expect(await canvas.findByText('Signal Lost.bin')).toBeVisible();
    await expect(canvas.queryByText('Moonlit Meadow.gbc')).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('complementary', { name: 'Selected file details' }),
    ).not.toBeInTheDocument();

    const libraryLink = canvas.getByRole('link', { name: /^Library/ });
    const consoleLink = canvas.getByRole('link', { name: /^Console/ });
    await userEvent.click(consoleLink);
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(consoleLink).toHaveClass('active');
    await expect(consoleLink).toHaveAttribute('aria-current', 'page');
    await expect(libraryLink).toHaveClass('active');
    await expect(canvas.getByRole('link', { name: /^Handheld/ })).not.toHaveClass('active');

    const roadmapLink = canvas.getByRole('link', { name: 'What’s next' });
    await userEvent.click(roadmapLink);
    await expect(await canvas.findByRole('heading', { name: 'What’s next' })).toBeVisible();
    await expect(roadmapLink).toHaveClass('active');
    await expect(libraryLink).not.toHaveClass('active');
    await expect(consoleLink).not.toHaveClass('active');
  },
};

export const ReadFailure: Story = {
  args: { scenario: 'read-error' },
  play: async ({ canvas }) => {
    const alert = await canvas.findByRole('alert');
    await expect(alert).toHaveTextContent(
      'The local library could not be opened. Your files are unchanged.',
    );
    await expect(canvas.getByRole('button', { name: 'Reload library' })).toBeEnabled();
    await expect(canvas.queryByRole('table')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Add your first folder')).not.toBeInTheDocument();
    await expect(
      canvas.queryByText('Add folders to keep a local record of your files.'),
    ).not.toBeInTheDocument();
    await expect(canvas.getAllByRole('alert')).toHaveLength(1);
  },
};

export const ReadFailureRecovery: Story = {
  args: { scenario: 'read-recovery' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load your library');
    await userEvent.click(canvas.getByRole('button', { name: 'Reload library' }));
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const RefreshFailureRetainsInventory: Story = {
  args: { scenario: 'refresh-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    const warning = await canvas.findByRole('alert');
    await expect(warning).toHaveTextContent('Couldn’t refresh your library');
    await expect(warning).toHaveTextContent('Showing the last loaded inventory.');
    await expect(canvas.getByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(canvas.getAllByRole('alert')).toHaveLength(1);
    await userEvent.click(canvas.getByRole('button', { name: 'Reload library' }));
    await waitFor(() => expect(canvas.queryByRole('alert')).not.toBeInTheDocument());
    await expect(canvas.getByRole('table')).toBeVisible();
  },
};

export const ReadRetryPreservesOperationFailure: Story = {
  args: { scenario: 'scan-read-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('The scan could not save its results.')).toBeVisible();
    const warning = canvas
      .getAllByRole('alert')
      .find((alert) => within(alert).queryByText('Couldn’t refresh your library'));
    if (!warning) throw new Error('The failed read must keep the previous inventory visible.');
    await userEvent.click(within(warning).getByRole('button', { name: 'Reload library' }));
    await expect(await canvas.findByText(/The local library is still unavailable/)).toBeVisible();
    await expect(canvas.getByText('The scan could not save its results.')).toBeVisible();
    await expect(canvas.getByRole('table')).toBeVisible();
  },
};

export const PersistedScanRetryAfterReadFailure: Story = {
  args: { scenario: 'persisted-scan-recovery' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load your library');
    const retry = await canvas.findByRole('button', { name: 'Retry scan' });
    await waitFor(() => expect(retry).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(retry);
    await expect(await canvas.findByRole('heading', { level: 1, name: 'Handheld' })).toBeVisible();
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const RetainedPartialScan: Story = {
  args: { scenario: 'partial' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await expect(canvas.getByText(/Previously recorded files stay in the library/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Dismiss scan result' }));
    await expect(canvas.queryByText('Scan finished with issues')).not.toBeInTheDocument();
    await userEvent.click(
      canvas.getByRole('button', { name: 'Latest scan incomplete · View details' }),
    );
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await userEvent.click(canvas.getByText('Review 1 issue'));
    await expect(
      await canvas.findByText(
        'The file could not be read. Its previous observation has been retained.',
      ),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Dismiss scan result' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByRole('heading', { name: 'Handheld', level: 1 })).toBeVisible();
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await expect(canvas.queryByText('Signal Lost.bin')).not.toBeInTheDocument();
  },
};

export const CancelAndRetryScan: Story = {
  args: { scenario: 'scan-recovery' },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    const cancel = canvas.getByRole('button', { name: 'Cancel scan' });
    cancel.focus();
    await userEvent.keyboard('{Enter}');
    const retry = await canvas.findByRole('button', { name: 'Retry scan' });
    await expect(retry).toBeEnabled();
    await expect(cancel).not.toBeInTheDocument();
    await expect(retry).not.toHaveFocus();
    await expect(canvas.getByRole('main')).toHaveFocus();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { level: 1, name: 'Handheld' })).toBeVisible();
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const CancellationRecordingFailure: Story = {
  args: { scenario: 'cancel-recording-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Cancel scan' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The scan was cancelled, but its final status could not be saved.',
    );
    await expect(canvas.getByRole('table')).toBeVisible();
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(
      canvas.getByRole('complementary', { name: 'Selected file details' }),
    ).toHaveTextContent('Moonlit Meadow.gbc');
    await expect(canvas.getByRole('alert')).toHaveTextContent('final status could not be saved');
  },
};

export const RecoveredProgressWithoutEvent: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario(true) })],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={scanActivityFixture(loaded.fixture)} />
  ),
  play: async ({ canvas, loaded }) => {
    const fixture = scanActivityFixture(loaded.fixture);
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    const cancel = canvas.getByRole('button', { name: 'Cancel scan' });
    cancel.focus();
    await expect(cancel).toHaveFocus();
    fixture.finishWithoutEvent();
    // With no event, the one-second job poll must run before the report can load.
    await expect(await canvas.findByText(/3 files read/, {}, { timeout: 3000 })).toBeVisible();
    await expect(cancel).not.toBeInTheDocument();
    await expect(canvas.getByRole('main')).toHaveFocus();
  },
};

export const RetryAfterFailedScan: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario() })],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={scanActivityFixture(loaded.fixture)} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = scanActivityFixture(loaded.fixture);
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    fixture.failActiveScan();
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Fixture publication failed.');
    await userEvent.click(await canvas.findByRole('button', { name: 'Retry scan' }));
    await expect(await canvas.findByText(/3 files read/)).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};
