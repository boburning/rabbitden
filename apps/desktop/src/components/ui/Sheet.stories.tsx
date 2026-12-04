import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, waitFor, within } from 'storybook/test';

import { Button } from './button';
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetTitle,
  SheetTrigger,
} from './sheet';

const meta = {
  component: Sheet,
  parameters: { layout: 'centered' },
  render: () => (
    <Sheet>
      <SheetTrigger render={<Button aria-label="Open navigation" />}>Open navigation</SheetTrigger>
      <SheetContent side="left">
        <SheetTitle>Library navigation</SheetTitle>
        <SheetDescription>Browse your library and saved folders.</SheetDescription>
        <SheetClose render={<Button variant="secondary" aria-label="Back to library" />}>
          Back to library
        </SheetClose>
      </SheetContent>
    </Sheet>
  ),
} satisfies Meta<typeof Sheet>;
export default meta;
type Story = StoryObj<typeof meta>;

export const KeyboardNavigation: Story = {
  play: async ({ canvas, canvasElement, userEvent }) => {
    const trigger = canvas.getByRole('button', { name: 'Open navigation' });
    const body = within(canvasElement.ownerDocument.body);
    trigger.focus();
    await userEvent.keyboard('{Enter}');

    const dialog = await body.findByRole('dialog', { name: 'Library navigation' });
    await expect(dialog).toHaveAccessibleDescription('Browse your library and saved folders.');
    const back = body.getByRole('button', { name: 'Back to library' });
    const close = body.getByRole('button', { name: 'Close' });
    await waitFor(() => expect(back).toHaveFocus());
    await userEvent.keyboard('{Shift>}{Tab}{/Shift}');
    await waitFor(() => expect(close).toHaveFocus());
    await userEvent.keyboard('{Tab}');
    await waitFor(() => expect(back).toHaveFocus());

    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(body.queryByRole('dialog')).not.toBeInTheDocument());
    await waitFor(() => expect(trigger).toHaveFocus());

    // Leave the portal open for the addon's accessibility check after play.
    await userEvent.keyboard('{Enter}');
    await expect(await body.findByRole('dialog', { name: 'Library navigation' })).toBeVisible();
  },
};
