import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { MSX_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The MSX story needs scanned media.');
const media = (
  [
    ['First.MX1', 'MX1'],
    ['Second.MX2', 'MX2'],
    ['Tape.CAS', 'CAS'],
    ['Generic.ROM', 'ROM'],
    ['Generic.RI', 'RI'],
  ] as const
).map(([fileName, extension]) => ({
  ...original,
  id: fileName,
  fileName: fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
}));
const fixture = createFixtureClient('msx-media-check', { ...library, entries: media }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
}));
const client = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
} satisfies ApplicationClient;

export const CheckMsxCartridgeAndCassetteFiles: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const file of media) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${file.fileName}` }),
      );
      const isCassette = file.extension === 'CAS';
      if (file.extension === 'ROM' || file.extension === 'RI') {
        await expect(
          await canvas.findByText(
            'Check a NES/Famicom cartridge image in iNES or NES 2.0 format against saved RetroAchievements data.',
          ),
        ).toBeVisible();
      } else {
        await expect(
          await canvas.findByText(
            `Check this MSX ${isCassette ? 'cassette image' : 'cartridge'} against saved RetroAchievements data.`,
          ),
        ).toBeVisible();
        const action = await canvas.findByRole('button', { name: 'Check file' });
        await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
        action.focus();
        await userEvent.keyboard('{Enter}');
        await expect(
          await canvas.findByText(
            `File format not supported. Choose a ${isCassette ? 'cassette image' : 'cartridge file'} for MSX.`,
          ),
        ).toBeVisible();
        await expect(read).toHaveBeenLastCalledWith(file.id, MSX_SYSTEM_ID);
        await expect(check).toHaveBeenLastCalledWith(file.id, MSX_SYSTEM_ID);
        await expect(action).toHaveFocus();
      }
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await expect(check).toHaveBeenCalledTimes(3);
  },
};
