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
const sourceSha256 = scanned.sha256;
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
    await expect(
      await canvas.findByRole('button', { name: 'Locate file' }),
    ).toHaveAccessibleDescription('Choose the matching .lnx file inside its Library folder.');
    await expect(await canvas.findByRole('button', { name: 'Check file' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  },
};

const capturedAt = '2026-12-05T12:00:00Z';
const captureSha256 = 'b'.repeat(64);
const formats = {
  [ATARI_2600_SYSTEM_ID]: {
    extension: 'a26',
    bytes: 2048,
    hash: '2beb5fe27ab9d9a46c780205cd9e0ed5',
  },
  [ATARI_7800_SYSTEM_ID]: {
    extension: 'a78',
    bytes: 128 + 16384,
    hash: '2d1097ba543b867831ec3f5d27e77082',
  },
  [ATARI_LYNX_SYSTEM_ID]: {
    extension: 'lnx',
    bytes: 64 + 8192,
    hash: 'fe3e7bed36541ddb0458a75a8e923063',
  },
  [ATARI_JAGUAR_SYSTEM_ID]: {
    extension: 'jag',
    bytes: 8194,
    hash: '6c40ea77621e4d8910adcc8befd754a0',
  },
};
type AtariSystem = keyof typeof formats;
type VerifiedCopy = NonNullable<ApplicationClient['verifiedAtari2600Copy']>;

function listedCartridge(copyId: string, systemId: AtariSystem) {
  const pageGameId = 910000000 + systemId;
  return {
    copyId,
    systemId,
    state: 'listed_compatible' as const,
    observation: {
      raHash: formats[systemId].hash,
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
function verifiedPath(copyId: string, systemId: AtariSystem) {
  return `/example/Games/Verified ${copyId.replace(/\.[^.]+$/, '')}.${formats[systemId].extension}`;
}
function fixtureSave(systemId: AtariSystem) {
  return fn<VerifiedCopy['save']>(async (copyId, sourceSha256) => {
    const { observation, listing } = listedCartridge(copyId, systemId);
    return {
      state: 'prepared',
      copy: {
        copyId,
        systemId,
        sourceSha256,
        output: verifiedPath(copyId, systemId),
        outputSha256: sourceSha256,
        outputBytes: formats[systemId].bytes,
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
const save = {
  [ATARI_2600_SYSTEM_ID]: fixtureSave(ATARI_2600_SYSTEM_ID),
  [ATARI_7800_SYSTEM_ID]: fixtureSave(ATARI_7800_SYSTEM_ID),
  [ATARI_LYNX_SYSTEM_ID]: fixtureSave(ATARI_LYNX_SYSTEM_ID),
  [ATARI_JAGUAR_SYSTEM_ID]: fixtureSave(ATARI_JAGUAR_SYSTEM_ID),
};
const openCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesSeparateVerifiedAtariCartridges: Story = {
  args: {
    client: {
      ...client,
      id: 'atari-cartridge-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedAtariCopy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) =>
          systemId === ATARI_2600_SYSTEM_ID ||
          systemId === ATARI_7800_SYSTEM_ID ||
          systemId === ATARI_LYNX_SYSTEM_ID ||
          systemId === ATARI_JAGUAR_SYSTEM_ID
            ? { identity: listedCartridge(copyId, systemId), ownership: { state: 'unknown' } }
            : achievements.read(copyId, systemId),
      },
      verifiedAtari2600Copy: { save: save[ATARI_2600_SYSTEM_ID], open: openCopy },
      verifiedAtari7800Copy: { save: save[ATARI_7800_SYSTEM_ID], open: openCopy },
      verifiedAtariLynxCopy: { save: save[ATARI_LYNX_SYSTEM_ID], open: openCopy },
      verifiedAtariJaguarCopy: { save: save[ATARI_JAGUAR_SYSTEM_ID], open: openCopy },
    },
  },
  beforeEach: () => {
    Object.values(save).forEach((mock) => mock.mockClear());
    openCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const { name, system, systemId } of cartridges) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${name}` }),
      );
      await userEvent.click(
        await canvas.findByRole('button', { name: `Save separate ${system} copy` }),
      );
      const output = verifiedPath(name, systemId);
      await expect(await canvas.findByText(output)).toBeVisible();
      const { listing } = listedCartridge(name, systemId);
      await expect(save[systemId]).toHaveBeenLastCalledWith(
        name,
        sourceSha256,
        listing.pageGameId,
        listing.captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(openCopy).toHaveBeenLastCalledWith(
        expect.objectContaining({ systemId, output, outputSha256: sourceSha256 }),
      );
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
