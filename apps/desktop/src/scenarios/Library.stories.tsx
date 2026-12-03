import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { onlineManager } from '@tanstack/react-query';
import { ApplicationScenario } from './ApplicationScenario';
import { createScanActivityScenario } from './library-scenarios';

const meta = { title: 'Screens/Library', component: ApplicationScenario } satisfies Meta<
  typeof ApplicationScenario
>;
export default meta;
type Story = StoryObj<typeof meta>;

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
    await expect(await canvas.findByRole('heading', { name: 'Growing the den' })).toBeVisible();
    await expect(roadmapLink).toHaveClass('active');
    await expect(libraryLink).not.toHaveClass('active');
    await expect(consoleLink).not.toHaveClass('active');
  },
};

export const ReadFailure: Story = {
  args: { scenario: 'read-error' },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const alert = await canvas.findByRole('alert');
    await expect(alert).toHaveTextContent(
      'The local library could not be opened. Your files are unchanged.',
    );
    await expect(canvas.getByRole('button', { name: 'Reload library' })).toBeEnabled();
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
      canvas.getByText('The file could not be read. Its previous observation has been retained.'),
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

export const RecoveredProgressWithoutEvent: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario(true) })],
  render: (args, { loaded }) => <ApplicationScenario {...args} client={loaded.fixture} />,
  play: async ({ canvas, loaded }) => {
    const fixture: ReturnType<typeof createScanActivityScenario> = loaded.fixture;
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    const cancel = canvas.getByRole('button', { name: 'Cancel scan' });
    cancel.focus();
    await expect(cancel).toHaveFocus();
    fixture.finishWithoutEvent();
    await expect(await canvas.findByText(/3 files read/)).toBeVisible();
    await expect(cancel).not.toBeInTheDocument();
    await expect(canvas.getByRole('main')).toHaveFocus();
  },
};

export const RetryAfterFailedScan: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario() })],
  render: (args, { loaded }) => <ApplicationScenario {...args} client={loaded.fixture} />,
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture: ReturnType<typeof createScanActivityScenario> = loaded.fixture;
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    fixture.failActiveScan();
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Fixture publication failed.');
    await userEvent.click(await canvas.findByRole('button', { name: 'Retry scan' }));
    await expect(await canvas.findByText(/3 files read/)).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};
