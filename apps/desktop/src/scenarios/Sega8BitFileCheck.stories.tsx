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
const sourceSha256 = original.sha256;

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
const achievements: AchievementsClient = {
  check,
  read,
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
        await canvas.findByText(
          `File format not supported. Choose a cartridge file for ${system}.`,
        ),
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

const capturedAt = '2026-12-03T12:00:00Z';
function listedCartridge(copyId: string, systemId: number) {
  const pageGameId = systemId === MASTER_SYSTEM_ID ? 910000011 : 910000015;
  return {
    copyId,
    systemId,
    state: 'listed_compatible' as const,
    observation: {
      raHash:
        systemId === MASTER_SYSTEM_ID
          ? 'db5403050c176b2fdd42bd3e866a5d3f'
          : 'b41129fe747ad9fbec7e4d3434cf9ba5',
      fileSha256: sourceSha256,
      engineVersion: 'fixture',
      readerVersion: 'fixture',
      validatorVersion: 'fixture',
      observedAt: capturedAt,
    },
    listing: {
      pageGameId,
      title: 'Synthetic cartridge',
      sourceUrl: `https://retroachievements.org/game/${pageGameId}/hashes`,
      capturedAt,
      captureSha256: 'b'.repeat(64),
      labels: [],
    },
  };
}

type VerifiedCopy = NonNullable<ApplicationClient['verifiedMasterSystemCopy']>;
function fixtureSave(systemId: number, extension: 'sms' | 'gg') {
  return fn<VerifiedCopy['save']>(async (copyId, sourceSha256) => {
    const { observation, listing } = listedCartridge(copyId, systemId);
    return {
      state: 'prepared',
      copy: {
        copyId,
        systemId,
        sourceSha256,
        output: `/example/Games/Verified.${extension}`,
        outputSha256: sourceSha256,
        outputBytes: 32768,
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
const saveMasterSystem = fixtureSave(MASTER_SYSTEM_ID, 'sms');
const saveGameGear = fixtureSave(GAME_GEAR_SYSTEM_ID, 'gg');
const openCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesSeparateCartridgesForBothSystems: Story = {
  args: {
    client: {
      ...client,
      id: 'sega-8-bit-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedMasterSystemAndGameGearCopy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) => ({
          identity: listedCartridge(copyId, systemId),
          ownership: { state: 'unknown' },
        }),
      },
      verifiedMasterSystemCopy: { save: saveMasterSystem, open: openCopy },
      verifiedGameGearCopy: { save: saveGameGear, open: openCopy },
    },
  },
  beforeEach: () => {
    saveMasterSystem.mockClear();
    saveGameGear.mockClear();
    openCopy.mockClear();
    saveMasterSystem.mockResolvedValueOnce(null);
  },
  play: async ({ canvas, userEvent }) => {
    for (const { fileName, extension, system, systemId } of cases) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      const save = await canvas.findByRole('button', { name: `Save separate ${system} copy` });
      const expectedSave = systemId === MASTER_SYSTEM_ID ? saveMasterSystem : saveGameGear;
      if (systemId === MASTER_SYSTEM_ID) {
        await userEvent.click(save);
        await waitFor(() => expect(save).not.toHaveAttribute('aria-disabled', 'true'));
        await expect(
          canvas.queryByRole('button', { name: 'Open prepared copy' }),
        ).not.toBeInTheDocument();
      }
      await userEvent.click(save);
      const output = `/example/Games/Verified.${extension}`;
      await expect(await canvas.findByText(output)).toBeVisible();
      const { listing, observation } = listedCartridge(fileName, systemId);
      await expect(expectedSave).toHaveBeenLastCalledWith(
        fileName,
        observation.fileSha256,
        listing.pageGameId,
        listing.captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(openCopy).toHaveBeenLastCalledWith(
        expect.objectContaining({ systemId, output }),
      );
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
