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
    await userEvent.click(
      await canvas.findByRole('button', { name: `View details for ${fileName}` }),
    );
    const button = await canvas.findByRole('button', { name: 'Play PSP homebrew' });
    button.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.'),
    ).toBeVisible();
    await expect(button).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256);
    await expect(button).toHaveFocus();
  },
};
