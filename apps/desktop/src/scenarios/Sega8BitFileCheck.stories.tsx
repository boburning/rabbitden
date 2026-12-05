import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { GAME_GEAR_SYSTEM_ID, MASTER_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Sega cartridge story needs a scanned file.');

const cases = [
  { fileName: 'Harbor.SMS', extension: 'sms', systemId: MASTER_SYSTEM_ID, system: 'Master System' },
  { fileName: 'Garden.GG', extension: 'gg', systemId: GAME_GEAR_SYSTEM_ID, system: 'Game Gear' },
] as const;
const entries = cases.map(({ fileName, extension }) => ({
  ...original,
  id: fileName,
  extension,
  fileName,
  relativePath: fileName,
  path: `/example/Games/${fileName}`,
}));
const fixture = createFixtureClient('sega-8-bit-cartridges', { ...library, entries }, true);
type AchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<AchievementsClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<AchievementsClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
}));
const client: ApplicationClient = {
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
};

export const ChecksEachCartridgeWithItsOwnSystem: Story = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const { fileName, systemId, system } of cases) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText(`File format not supported. Choose a ${system} cartridge file.`),
      ).toBeVisible();
      await expect(read).toHaveBeenCalledWith(fileName, systemId);
      await expect(check).toHaveBeenLastCalledWith(fileName, systemId);
      await expect(action).toHaveFocus();
      await expect(
        canvas.queryByRole('button', { name: /^Play|^Save separate/ }),
      ).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
