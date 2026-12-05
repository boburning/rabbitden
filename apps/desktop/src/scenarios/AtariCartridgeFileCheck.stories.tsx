import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  ATARI_2600_SYSTEM_ID,
  ATARI_7800_SYSTEM_ID,
  ATARI_JAGUAR_SYSTEM_ID,
  ATARI_LYNX_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
} from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type AchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;

const cartridges = [
  { name: 'Orbit.A26', extension: 'A26', systemId: ATARI_2600_SYSTEM_ID, system: 'Atari 2600' },
  { name: 'Garden.A78', extension: 'A78', systemId: ATARI_7800_SYSTEM_ID, system: 'Atari 7800' },
  { name: 'Harbor.LNX', extension: 'LNX', systemId: ATARI_LYNX_SYSTEM_ID, system: 'Atari Lynx' },
  { name: 'Trail.JAG', extension: 'JAG', systemId: ATARI_JAGUAR_SYSTEM_ID, system: 'Atari Jaguar' },
  {
    name: 'Alternate.J64',
    extension: 'J64',
    systemId: ATARI_JAGUAR_SYSTEM_ID,
    system: 'Atari Jaguar',
  },
] as const;
const files = [
  ...cartridges,
  { name: 'Unidentified.ROM', extension: 'ROM' },
  { name: 'Missing.LNX', extension: 'LNX' },
];
const library = sampleLibrary();
const scanned = library.entries[0];
if (!scanned) throw new Error('This scenario needs a scanned cartridge.');
const entries = files.map(({ name, extension }) => ({
  ...scanned,
  id: name,
  fileName: name,
  relativePath: name,
  extension,
  path: `/example/Games/${name}`,
  availability: name === 'Missing.LNX' ? ('missing' as const) : ('present' as const),
}));
const fixture = createFixtureClient('atari-cartridge-file-check', { ...library, entries }, true);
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
  locateCartridge: async () => null,
  retroAchievements: {
    check,
    read: async (copyId, systemId) => ({
      identity: { copyId, systemId, state: 'unobserved', observation: null },
      ownership: { state: 'hash_unavailable' },
    }),
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

export const SelectsTheAtariSystemFromItsDedicatedSuffix: Story = {
  args: { client },
  beforeEach: () => {
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const { name, systemId, system } of cartridges) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${name}` }),
      );
      const action = await canvas.findByRole('button', { name: 'Check file' });
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText(
          `File format not supported. Choose a cartridge file for ${system}.`,
        ),
      ).toBeVisible();
      await expect(check).toHaveBeenLastCalledWith(name, systemId);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Unidentified.ROM' }),
    );
    await expect(await canvas.findByText(/^Check a NES\/Famicom cartridge image/)).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(check).toHaveBeenLastCalledWith('Unidentified.ROM', NES_FAMICOM_SYSTEM_ID);
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));

    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Missing.LNX' }),
    );
    await expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument();
    await expect(await canvas.findByRole('button', { name: 'Check file' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  },
};
