import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  NES_FAMICOM_SYSTEM_ID,
  SEGA_32X_SYSTEM_ID,
  SG_1000_SYSTEM_ID,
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

const cases = [
  { name: 'Orbit.32X', extension: '32X', systemId: SEGA_32X_SYSTEM_ID, system: 'Sega 32X' },
  { name: 'Trail.SG', extension: 'SG', systemId: SG_1000_SYSTEM_ID, system: 'SG-1000' },
] as const;
const files = [...cases, { name: 'Unidentified.bin', extension: 'bin' }];
const library = sampleLibrary();
const scanned = library.entries[0];
if (!scanned) throw new Error('This scenario needs a scanned cartridge.');
const sourceSha256 = scanned.sha256;
const entries = files.map(({ name, extension }) => ({
  ...scanned,
  id: name,
  fileName: name,
  relativePath: name,
  extension,
  path: `/example/Games/${name}`,
}));
const fixture = createFixtureClient('sega-cartridge-file-check', { ...library, entries }, true);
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

export const UsesDistinctSystemsForRawCartridges: Story = {
  args: { client },
  beforeEach: () => {
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const { name, systemId, system } of cases) {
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
      await canvas.findByRole('button', { name: 'View details for Unidentified.bin' }),
    );
    await expect(await canvas.findByText(/^Check a NES\/Famicom cartridge image/)).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(check).toHaveBeenLastCalledWith('Unidentified.bin', NES_FAMICOM_SYSTEM_ID);
  },
};

const capturedAt = '2026-12-05T12:00:00Z';
const captureSha256 = 'b'.repeat(64);
const hashes = {
  [SEGA_32X_SYSTEM_ID]: 'd5818f4a56dca8adf5db6c7e0f0c892e',
  [SG_1000_SYSTEM_ID]: '90b763c7bbf9589bd38591e632aca039',
};
type CartridgeSystem = keyof typeof hashes;
type VerifiedCopy = NonNullable<ApplicationClient['verifiedSega32XCopy']>;

function listedCartridge(copyId: string, systemId: CartridgeSystem) {
  const pageGameId = 910000000 + systemId;
  return {
    copyId,
    systemId,
    state: 'listed_compatible' as const,
    observation: {
      raHash: hashes[systemId],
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
      captureSha256,
      labels: [],
    },
  };
}

function fixtureSave(systemId: CartridgeSystem, extension: '32x' | 'sg') {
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
        outputBytes: systemId === SEGA_32X_SYSTEM_ID ? 8192 : 48 * 1024,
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
const save32x = fixtureSave(SEGA_32X_SYSTEM_ID, '32x');
const saveSg1000 = fixtureSave(SG_1000_SYSTEM_ID, 'sg');
const openCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesOneVerifiedCopyForTheSelectedSystem: Story = {
  args: {
    client: {
      ...client,
      id: 'sega-cartridge-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedSega32xAndSg1000Copy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) =>
          systemId === SEGA_32X_SYSTEM_ID || systemId === SG_1000_SYSTEM_ID
            ? { identity: listedCartridge(copyId, systemId), ownership: { state: 'unknown' } }
            : achievements.read(copyId, systemId),
      },
      verifiedSega32XCopy: { save: save32x, open: openCopy },
      verifiedSg1000Copy: { save: saveSg1000, open: openCopy },
    },
  },
  beforeEach: () => {
    save32x.mockClear();
    saveSg1000.mockClear();
    openCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const { name, extension, system, systemId } of cases) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${name}` }),
      );
      await userEvent.click(
        await canvas.findByRole('button', { name: `Save separate ${system} copy` }),
      );
      const output = `/example/Games/Verified.${extension.toLowerCase()}`;
      await expect(await canvas.findByText(output)).toBeVisible();
      const { listing, observation } = listedCartridge(name, systemId);
      const save = systemId === SEGA_32X_SYSTEM_ID ? save32x : saveSg1000;
      await expect(save).toHaveBeenLastCalledWith(
        name,
        observation.fileSha256,
        listing.pageGameId,
        listing.captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(openCopy).toHaveBeenLastCalledWith(
        expect.objectContaining({ systemId, output, outputSha256: observation.fileSha256 }),
      );
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
