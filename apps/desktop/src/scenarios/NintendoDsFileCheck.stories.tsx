import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  NES_FAMICOM_SYSTEM_ID,
  NINTENDO_DS_SYSTEM_ID,
  NINTENDO_DSI_SYSTEM_ID,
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

const library = sampleLibrary();
const scanned = library.entries[0];
if (!scanned) throw new Error('This scenario needs a scanned cartridge.');
const entries = ['Orbit.NDS', 'Garden.DSI', 'Trail.IDS', 'Cartridges.ZIP'].map((fileName) => ({
  ...scanned,
  id: fileName,
  fileName,
  relativePath: fileName,
  extension: fileName.split('.')[1] ?? null,
  path: `/example/Games/${fileName}`,
}));
const fixture = createFixtureClient('nintendo-ds-file-check', { ...library, entries }, true);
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

export const ChecksTheSelectedNintendoSystem: Story = {
  args: { client },
  beforeEach: () => {
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit.NDS' }),
    );
    const selector = await canvas.findByRole('combobox', { name: 'Cartridge system' });
    await expect(selector).toHaveValue(String(NINTENDO_DS_SYSTEM_ID));
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(check).toHaveBeenLastCalledWith('Orbit.NDS', NINTENDO_DS_SYSTEM_ID);
    await expect(
      await canvas.findByText(/Choose a cartridge file for Nintendo DS\.$/),
    ).toBeVisible();
    await userEvent.selectOptions(selector, String(NINTENDO_DSI_SYSTEM_ID));
    await expect(
      canvas.queryByText(/Choose a cartridge file for Nintendo DS\.$/),
    ).not.toBeInTheDocument();
    const action = await canvas.findByRole('button', { name: 'Check file' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(check).toHaveBeenLastCalledWith('Orbit.NDS', NINTENDO_DSI_SYSTEM_ID);
    await expect(
      await canvas.findByText(/Choose a cartridge file for Nintendo DSi\.$/),
    ).toBeVisible();
    await expect(action).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));

    for (const filename of ['Garden.DSI', 'Trail.IDS']) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${filename}` }),
      );
      await expect(
        canvas.queryByRole('combobox', { name: 'Cartridge system' }),
      ).not.toBeInTheDocument();
      await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
      await expect(check).toHaveBeenLastCalledWith(filename, NINTENDO_DSI_SYSTEM_ID);
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }

    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Cartridges.ZIP' }),
    );
    await expect(await canvas.findByRole('combobox', { name: 'Cartridge system' })).toHaveValue(
      String(NES_FAMICOM_SYSTEM_ID),
    );
    await expect(canvas.queryByRole('option', { name: /Nintendo DS/ })).not.toBeInTheDocument();
  },
};
