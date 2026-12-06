import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  CHANNEL_F_SYSTEM_ID,
  COLECOVISION_SYSTEM_ID,
  MEGA_DUCK_SYSTEM_ID,
  NEO_GEO_CARTRIDGE_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  PC_ENGINE_SYSTEM_ID,
  PC_8800_SYSTEM_ID,
  SUPERVISION_SYSTEM_ID,
  VECTREX_SYSTEM_ID,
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
type Achievements = NonNullable<ApplicationClient['retroAchievements']>;

const library = sampleLibrary();
const sample = library.entries[0];
if (!sample) throw new Error('The scenario requires a sample cartridge.');
const cases = [
  ['Orbit.PCE', PC_ENGINE_SYSTEM_ID, 'PC Engine'],
  ['Garden.DUCK', MEGA_DUCK_SYSTEM_ID, 'Mega Duck'],
  ['Trail.NEO', NEO_GEO_CARTRIDGE_SYSTEM_ID, 'Neo Geo'],
  ['Harbor.COL', COLECOVISION_SYSTEM_ID, 'ColecoVision'],
  ['Garden.CV', COLECOVISION_SYSTEM_ID, 'ColecoVision'],
  ['Orbits.VEC', VECTREX_SYSTEM_ID, 'Vectrex'],
  ['Flight.CHF', CHANNEL_F_SYSTEM_ID, 'Fairchild Channel F'],
  ['Forest.SV', SUPERVISION_SYSTEM_ID, 'Watara Supervision'],
  ['Volumes.D88', PC_8800_SYSTEM_ID, 'PC-8000 / PC-8800'],
] as const;
const genericFiles = ['Ambiguous.BIN', 'Ambiguous.ROM'];
const entries = [...cases.map(([name]) => name), ...genericFiles].map((fileName) => ({
  ...sample,
  id: fileName,
  fileName,
  relativePath: fileName,
  extension: fileName.split('.')[1] ?? null,
  path: '/example/Games/' + fileName,
}));
const fixture = createFixtureClient(
  'dedicated-desktop-cartridge-checks',
  { ...library, entries },
  true,
);
const check = fn<Achievements['check']>(async (copyId, systemId) => ({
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

export const ChecksDedicatedCartridgeFiles: Story = {
  args: { client },
  beforeEach: () => {
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const [fileName, systemId, system] of cases) {
      await userEvent.click(
        await canvas.findByRole('button', { name: 'View details for ' + fileName }),
      );
      await expect(
        canvas.queryByRole('combobox', { name: 'Cartridge system' }),
      ).not.toBeInTheDocument();
      const button = await canvas.findByRole('button', { name: 'Check file' });
      button.focus();
      await userEvent.keyboard('{Enter}');
      await expect(check).toHaveBeenLastCalledWith(fileName, systemId);
      const media = systemId === PC_8800_SYSTEM_ID ? 'disk image' : 'cartridge file';
      await expect(
        await canvas.findByText(new RegExp('Choose a ' + media + ' for ' + system)),
      ).toBeVisible();
      await expect(button).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    for (const fileName of genericFiles) {
      await userEvent.click(
        await canvas.findByRole('button', { name: 'View details for ' + fileName }),
      );
      await expect(await canvas.findByRole('heading', { name: fileName })).toBeVisible();
      await expect(
        canvas.queryByRole('combobox', { name: 'Cartridge system' }),
      ).not.toBeInTheDocument();
      await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
      await expect(check).toHaveBeenLastCalledWith(fileName, NES_FAMICOM_SYSTEM_ID);
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
