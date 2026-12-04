import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { type ApplicationClient, createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';

const fileName = 'Synthetic PSP homebrew.pbp';
const copyId = 'sample-psp';
const sourceSha256 = 'e'.repeat(64);
const snapshot = sampleLibrary();
const [sample] = snapshot.entries;
if (!sample) throw new Error('The PSP story needs a sample file.');
snapshot.entries.push({
  ...sample,
  id: copyId,
  fileName,
  relativePath: fileName,
  path: `/example/Games/Handheld/${fileName}`,
  extension: 'pbp',
  sha256: sourceSha256,
});
const baseClient = createFixtureClient('fixture-ppsspp', snapshot, true);
const play = fn<NonNullable<ApplicationClient['ppssppPlay']>['play']>(async () => ({
  state: 'returned',
  receipt: { completed: true, cleanupPending: false },
}));
const client: ApplicationClient = {
  ...baseClient,
  environment: 'fixture',
  ppssppPlay: { play },
  readCapabilities: async () => ({
    ...(await baseClient.readCapabilities()),
    localInventory: true,
    ppssppHomebrewPlay: true,
  }),
};
const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', client },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const PlayPspHomebrewAfterChoosingAnotherZip: Story = {
  beforeEach: () => {
    play.mockReset();
    play.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_emulator_installation',
        message: 'Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const openDetails = async () => {
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
      return canvas.findByRole('button', { name: 'Play PSP homebrew' });
    };
    const button = await openDetails();
    button.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.', {
        selector: '[role="status"]',
      }),
    ).toBeVisible();
    await expect(button).toHaveFocus();

    let returnFromPpsspp = () => {};
    play.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          returnFromPpsspp = () =>
            resolve({
              state: 'returned',
              receipt: { completed: true, cleanupPending: true },
            });
        }),
    );
    let reopened: HTMLElement;
    try {
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText('Choose a ZIP, then close PPSSPP when you finish playing.'),
      ).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      reopened = await openDetails();
      await expect(reopened).toHaveAttribute('aria-disabled', 'true');
      reopened.focus();
    } finally {
      returnFromPpsspp();
    }
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(
      canvas.getByText('RAbbitDen could not confirm cleanup of all temporary session files.'),
    ).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256);
    await expect(reopened).toHaveFocus();
  },
};
