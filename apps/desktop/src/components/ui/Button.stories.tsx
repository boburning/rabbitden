import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { Button } from './button';

const meta = {
  title: 'Primitives/Button',
  component: Button,
  args: { children: 'Add folder' },
  parameters: { layout: 'centered' },
} satisfies Meta<typeof Button>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Primary: Story = {};
export const Unavailable: Story = { args: { disabled: true } };

const launch = fn();

export const FocusableUnavailable: Story = {
  render: () => (
    <div className="recovery-workspace">
      <Button>Ready to play</Button>
      <Button disabled focusableWhenDisabled onClick={launch}>
        Play
      </Button>
    </div>
  ),
  beforeEach: () => launch.mockClear(),
  play: async ({ canvas, userEvent }) => {
    const available = canvas.getByRole('button', { name: 'Ready to play' });
    const unavailable = canvas.getByRole('button', { name: 'Play' });
    await expect(unavailable).toHaveAttribute('aria-disabled', 'true');
    const inactiveFill = getComputedStyle(unavailable).backgroundColor;
    await expect(inactiveFill).not.toBe(getComputedStyle(available).backgroundColor);
    await expect(getComputedStyle(unavailable).cursor).toBe('not-allowed');
    available.focus();
    await userEvent.tab();
    await expect(unavailable).toHaveFocus();
    await expect(getComputedStyle(unavailable).outlineStyle).toBe('solid');
    await expect(getComputedStyle(unavailable).opacity).toBe('1');
    await userEvent.keyboard('{Enter} ');
    await expect(launch).not.toHaveBeenCalled();
  },
};
