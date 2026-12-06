import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  NEO_GEO_POCKET_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  WONDERSWAN_SYSTEM_ID,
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
  {
    name: 'Orbit.NGP',
    extension: 'NGP',
    systemId: NEO_GEO_POCKET_SYSTEM_ID,
    system: 'Neo Geo Pocket / Color',
  },
  {
    name: 'Garden.NGC',
    extension: 'NGC',
    systemId: NEO_GEO_POCKET_SYSTEM_ID,
    system: 'Neo Geo Pocket / Color',
  },
  {
    name: 'Alternate.NGPC',
    extension: 'NGPC',
    systemId: NEO_GEO_POCKET_SYSTEM_ID,
    system: 'Neo Geo Pocket / Color',
  },
  { name: 'Harbor.WS', extension: 'WS', systemId: WONDERSWAN_SYSTEM_ID, system: 'WonderSwan' },
  { name: 'Trail.WSC', extension: 'WSC', systemId: WONDERSWAN_SYSTEM_ID, system: 'WonderSwan' },
] as const;
const files = [
  ...cartridges,
  { name: 'Unidentified.NPC', extension: 'NPC' },
  { name: 'Missing.WSC', extension: 'WSC' },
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
  availability: name === 'Missing.WSC' ? ('missing' as const) : ('present' as const),
}));
const fixture = createFixtureClient('handheld-cartridge-file-check', { ...library, entries }, true);
const check = fn<AchievementsClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
}));
const achievements: AchievementsClient = {
  check,
  read: async (copyId, systemId) => ({
    identity: { copyId, systemId, state: 'unobserved', observation: null },
    ownership: { state: 'hash_unavailable' },
  }),
  readSavedGame: async () => null,
  readProgress: async () => null,
  readAchievementDates: unavailableAchievementDates,
  refreshProgress: async () => {},
};
const client: ApplicationClient = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  locateCartridge: async () => null,
  retroAchievements: achievements,
};

export const SelectsTheHandheldSystemFromItsDedicatedSuffix: Story = {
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
      await canvas.findByRole('button', { name: 'View details for Unidentified.NPC' }),
    );
    await expect(await canvas.findByText(/^Check a NES\/Famicom cartridge image/)).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(check).toHaveBeenLastCalledWith('Unidentified.NPC', NES_FAMICOM_SYSTEM_ID);
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));

    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Missing.WSC' }),
    );
    await expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument();
    await expect(await canvas.findByRole('button', { name: 'Check file' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  },
};
