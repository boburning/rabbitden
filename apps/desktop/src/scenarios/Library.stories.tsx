import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, within } from 'storybook/test';
import { onlineManager } from '@tanstack/react-query';
import { ApplicationScenario } from './ApplicationScenario';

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
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(await canvas.findByText('Signal Lost.bin')).toBeVisible();
    await expect(canvas.queryByText('Moonlit Meadow.gbc')).not.toBeInTheDocument();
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
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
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
  },
};
