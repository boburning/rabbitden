import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, waitFor } from 'storybook/test';
import { RouteRecoveryScenario } from './RouteRecoveryScenario';

const meta = { component: RouteRecoveryScenario } satisfies Meta<typeof RouteRecoveryScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const RenderFailureRetry: Story = {
  args: { failure: 'render' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Couldn’t open this workspace',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(canvas.getByRole('button', { name: 'Try again' })).toBeEnabled());
    await expect(canvas.getByRole('alert')).toHaveTextContent('Couldn’t open this workspace');
    await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
    await expect(await canvas.findByRole('heading', { name: 'Workspace recovered' })).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const LoadFailureNavigation: Story = {
  args: { failure: 'loader' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Couldn’t open this workspace',
    );
    await userEvent.click(canvas.getByRole('link', { name: 'Open library' }));
    await expect(
      await canvas.findByRole('heading', { name: 'Library recovery destination' }),
    ).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const LoadFailureRetry: Story = {
  args: { failure: 'loader' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Couldn’t open this workspace',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
    await expect(await canvas.findByRole('heading', { name: 'Workspace recovered' })).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};
