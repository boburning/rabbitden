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
const sourceSha256 = scanned.sha256;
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
  retroAchievements: achievements,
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

type VerifiedCopy = NonNullable<ApplicationClient['verifiedNintendoDsCopy']>;
type NintendoSystem = typeof NINTENDO_DS_SYSTEM_ID | typeof NINTENDO_DSI_SYSTEM_ID;
const checkedAt = '2026-01-01T00:00:00Z';

function verifiedNintendoCartridge(copyId: string, systemId: NintendoSystem) {
  const pageGameId = 794000 + systemId;
  return {
    copyId,
    systemId,
    state: 'listed_compatible' as const,
    observation: {
      raHash: '74f7359b7aaf96d49263ee6fdcf13608',
      fileSha256: sourceSha256,
      engineVersion: 'fixture',
      readerVersion: 'fixture',
      validatorVersion: 'fixture',
      observedAt: checkedAt,
    },
    listing: {
      pageGameId,
      title: 'Synthetic dual-mode cartridge',
      sourceUrl: 'https://retroachievements.org/game/' + pageGameId + '/hashes',
      capturedAt: checkedAt,
      captureSha256: String(systemId).repeat(32),
      labels: [],
    },
  };
}

function saveCopy(systemId: NintendoSystem, extension: 'nds' | 'dsi') {
  return fn<VerifiedCopy['save']>(async (copyId, sourceSha256) => {
    const { observation, listing } = verifiedNintendoCartridge(copyId, systemId);
    return {
      state: 'prepared',
      copy: {
        copyId,
        systemId,
        sourceSha256,
        output: '/example/Games/Verified.' + extension,
        outputSha256: sourceSha256,
        outputBytes: 532,
        directorySyncError: null,
        raHash: observation.raHash,
        engineVersion: observation.engineVersion,
        readerVersion: observation.readerVersion,
        validatorVersion: observation.validatorVersion,
        listing,
      },
    };
  });
}

const saveDs = saveCopy(NINTENDO_DS_SYSTEM_ID, 'nds');
const saveDsi = saveCopy(NINTENDO_DSI_SYSTEM_ID, 'dsi');
const openCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));
const exportReceipt = fn<NonNullable<ApplicationClient['exportPreparedCopyReceipt']>>(
  async (copy) => ({ output: copy.output + '.receipt.json', directorySyncError: null }),
);

export const SavesTheSelectedNintendoSystem = {
  args: {
    client: {
      ...client,
      id: 'nintendo-ds-dsi-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedNintendoDsCopy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) =>
          systemId === NINTENDO_DS_SYSTEM_ID || systemId === NINTENDO_DSI_SYSTEM_ID
            ? {
                identity: verifiedNintendoCartridge(copyId, systemId),
                ownership: { state: 'unknown' },
              }
            : achievements.read(copyId, systemId),
      },
      verifiedNintendoDsCopy: { save: saveDs, open: openCopy },
      verifiedNintendoDsiCopy: { save: saveDsi, open: openCopy },
      exportPreparedCopyReceipt: exportReceipt,
    },
  },
  beforeEach: () => {
    saveDs.mockClear();
    saveDsi.mockClear();
    openCopy.mockClear();
    exportReceipt.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit.NDS' }),
    );
    const selector = await canvas.findByRole('combobox', { name: 'Cartridge system' });
    for (const [systemId, system, extension, save] of [
      [NINTENDO_DS_SYSTEM_ID, 'Nintendo DS', 'nds', saveDs],
      [NINTENDO_DSI_SYSTEM_ID, 'Nintendo DSi', 'dsi', saveDsi],
    ] as const) {
      await userEvent.selectOptions(selector, String(systemId));
      const { listing } = verifiedNintendoCartridge('Orbit.NDS', systemId);
      await userEvent.click(
        await canvas.findByRole('button', { name: 'Save separate ' + system + ' copy' }),
      );
      const output = '/example/Games/Verified.' + extension;
      await expect(await canvas.findByText(output)).toBeVisible();
      await expect(save).toHaveBeenLastCalledWith(
        'Orbit.NDS',
        scanned.sha256,
        listing.pageGameId,
        listing.captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Export receipt' }));
      await expect(await canvas.findByText(output + '.receipt.json')).toBeVisible();
      await expect(exportReceipt).toHaveBeenLastCalledWith(
        expect.objectContaining({ output, systemId, outputSha256: scanned.sha256, listing }),
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(openCopy).toHaveBeenLastCalledWith(
        expect.objectContaining({ output, systemId, outputSha256: scanned.sha256, listing }),
      );
    }
  },
} satisfies Story;
