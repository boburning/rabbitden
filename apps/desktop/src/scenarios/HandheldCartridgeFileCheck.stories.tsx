import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  NEO_GEO_POCKET_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  POKEMON_MINI_SYSTEM_ID,
  VIRTUAL_BOY_SYSTEM_ID,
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
  { name: 'Horizon.VB', extension: 'VB', systemId: VIRTUAL_BOY_SYSTEM_ID, system: 'Virtual Boy' },
  {
    name: 'Summit.VBOY',
    extension: 'VBOY',
    systemId: VIRTUAL_BOY_SYSTEM_ID,
    system: 'Virtual Boy',
  },
  { name: 'Ocean.MIN', extension: 'MIN', systemId: POKEMON_MINI_SYSTEM_ID, system: 'Pokémon Mini' },
] as const;
const files = [
  ...cartridges,
  { name: 'Unidentified.NPC', extension: 'NPC' },
  { name: 'Missing.WSC', extension: 'WSC' },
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

export const SelectsTheCartridgeSystemFromItsDedicatedSuffix: Story = {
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
    await expect(
      await canvas.findByRole('button', { name: 'Locate file' }),
    ).toHaveAccessibleDescription('Choose the matching .wsc file inside its Library folder.');
    await expect(await canvas.findByRole('button', { name: 'Check file' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  },
};

const capturedAt = '2026-12-06T00:00:00Z';
const captureSha256 = 'b'.repeat(64);
const verifiedFixtures = {
  [NEO_GEO_POCKET_SYSTEM_ID]: { hash: '4ffbb83e982490c518c16b849abd906a', bytes: 128 },
  [WONDERSWAN_SYSTEM_ID]: { hash: '3af6f40e02941216cef3e5f220df4e92', bytes: 2 * 65536 },
  [VIRTUAL_BOY_SYSTEM_ID]: { hash: '376f548f7a53ab24ebda9d15e8230262', bytes: 256 },
  [POKEMON_MINI_SYSTEM_ID]: { hash: 'dd199f2ef9317cf96dead84dcd5ccb15', bytes: 0x21d0 + 17 },
};
type VerifiedSystem = keyof typeof verifiedFixtures;
type VerifiedCopy = NonNullable<ApplicationClient['verifiedNeoGeoPocketCopy']>;

function listedCartridge(copyId: string, systemId: VerifiedSystem) {
  const pageGameId = 910000000 + systemId;
  return {
    copyId,
    systemId,
    state: 'listed_compatible' as const,
    observation: {
      raHash: verifiedFixtures[systemId].hash,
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

function fixtureSave(systemId: VerifiedSystem, suffix: 'ngc' | 'wsc' | 'vb' | 'min') {
  return fn<VerifiedCopy['save']>(
    async (copyId, sourceSha256, _pageGameId, _captureSha256, preferredExtension) => {
      if (preferredExtension !== undefined && preferredExtension !== suffix)
        return { state: 'invalid_output_extension', expected: suffix };
      const { observation, listing } = listedCartridge(copyId, systemId);
      return {
        state: 'prepared',
        copy: {
          copyId,
          systemId,
          sourceSha256,
          output: `/example/Games/Verified.${suffix}`,
          outputSha256: sourceSha256,
          outputBytes: verifiedFixtures[systemId].bytes,
          directorySyncError: null,
          raHash: observation.raHash,
          engineVersion: observation.engineVersion,
          readerVersion: observation.readerVersion,
          validatorVersion: observation.validatorVersion,
          listing,
        },
      };
    },
  );
}
const savePocket = fixtureSave(NEO_GEO_POCKET_SYSTEM_ID, 'ngc');
const saveWonderSwan = fixtureSave(WONDERSWAN_SYSTEM_ID, 'wsc');
const openCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

export const SuggestsTheVerifiedColorSuffixAfterAFormatRefusal: Story = {
  args: {
    client: {
      ...client,
      id: 'handheld-cartridge-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedPocketAndWonderswanCopy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) =>
          systemId === NEO_GEO_POCKET_SYSTEM_ID || systemId === WONDERSWAN_SYSTEM_ID
            ? { identity: listedCartridge(copyId, systemId), ownership: { state: 'unknown' } }
            : achievements.read(copyId, systemId),
      },
      verifiedNeoGeoPocketCopy: { save: savePocket, open: openCopy },
      verifiedWonderSwanCopy: { save: saveWonderSwan, open: openCopy },
    },
  },
  beforeEach: () => {
    savePocket.mockClear();
    saveWonderSwan.mockClear();
    openCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const [fileName, systemId, system, initialSuffix, expectedSuffix, save] of [
      ['Orbit.NGP', NEO_GEO_POCKET_SYSTEM_ID, 'Neo Geo Pocket', 'ngp', 'ngc', savePocket],
      ['Harbor.WS', WONDERSWAN_SYSTEM_ID, 'WonderSwan', 'ws', 'wsc', saveWonderSwan],
      ['Alternate.NGPC', NEO_GEO_POCKET_SYSTEM_ID, 'Neo Geo Pocket', 'ngc', 'ngc', savePocket],
    ] as const) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      const action = await canvas.findByRole('button', { name: `Save separate ${system} copy` });
      const { listing } = listedCartridge(fileName, systemId);
      const selection = [fileName, sourceSha256, listing.pageGameId, listing.captureSha256];
      await userEvent.click(action);
      await expect(save).toHaveBeenLastCalledWith(...selection, initialSuffix);
      if (initialSuffix !== expectedSuffix) {
        await expect(
          await canvas.findByText(`Choose a filename ending in .${expectedSuffix}.`),
        ).toBeVisible();
        await expect(
          canvas.queryByRole('button', { name: 'Open prepared copy' }),
        ).not.toBeInTheDocument();
        await userEvent.click(action);
      }
      const output = `/example/Games/Verified.${expectedSuffix}`;
      await expect(await canvas.findByText(output)).toBeVisible();
      await expect(save).toHaveBeenLastCalledWith(...selection, expectedSuffix);
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(openCopy).toHaveBeenLastCalledWith(
        expect.objectContaining({ systemId, output, outputSha256: sourceSha256 }),
      );
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

const saveVirtualBoy = fixtureSave(VIRTUAL_BOY_SYSTEM_ID, 'vb');
const savePokemonMini = fixtureSave(POKEMON_MINI_SYSTEM_ID, 'min');

export const SavesAndOpensVirtualBoyAndPokemonMiniCopies: Story = {
  args: {
    client: {
      ...client,
      id: 'virtual-boy-and-pokemon-mini-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedVirtualBoyAndPokemonMiniCopy: true,
      }),
      retroAchievements: {
        ...achievements,
        read: async (copyId, systemId) =>
          systemId === VIRTUAL_BOY_SYSTEM_ID || systemId === POKEMON_MINI_SYSTEM_ID
            ? { identity: listedCartridge(copyId, systemId), ownership: { state: 'unknown' } }
            : achievements.read(copyId, systemId),
      },
      verifiedVirtualBoyCopy: { save: saveVirtualBoy, open: openCopy },
      verifiedPokemonMiniCopy: { save: savePokemonMini, open: openCopy },
    },
  },
  beforeEach: () => {
    saveVirtualBoy.mockClear();
    savePokemonMini.mockClear();
    openCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const [fileName, systemId, system, suffix, save] of [
      ['Summit.VBOY', VIRTUAL_BOY_SYSTEM_ID, 'Virtual Boy', 'vb', saveVirtualBoy],
      ['Ocean.MIN', POKEMON_MINI_SYSTEM_ID, 'Pokémon Mini', 'min', savePokemonMini],
    ] as const) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      const { listing } = listedCartridge(fileName, systemId);
      await userEvent.click(
        await canvas.findByRole('button', { name: `Save separate ${system} copy` }),
      );
      const output = `/example/Games/Verified.${suffix}`;
      await expect(await canvas.findByText(output)).toBeVisible();
      await expect(save).toHaveBeenLastCalledWith(
        fileName,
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
