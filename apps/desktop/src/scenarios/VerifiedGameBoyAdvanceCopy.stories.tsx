import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import {
  GAME_BOY_ADVANCE_SYSTEM_ID,
  GAME_BOY_COLOR_SYSTEM_ID,
  GAME_BOY_SYSTEM_ID,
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

type IdentityService = NonNullable<ApplicationClient['retroAchievements']>;
type VerifiedCopy = NonNullable<ApplicationClient['verifiedGameBoyAdvanceCopy']>;
const snapshot = sampleLibrary();
const entry = snapshot.entries.find(({ id }) => id === 'sample-3');
if (!entry) throw new Error('The Game Boy Advance story requires a handheld file.');
entry.fileName = 'Pocket Circuit.gba';
entry.relativePath = entry.fileName;
entry.path = '/example/Games/Handheld/Pocket Circuit.gba';
entry.extension = 'gba';
const source = createFixtureClient('gba-verified-copy', snapshot, true);
const systemId = GAME_BOY_ADVANCE_SYSTEM_ID;
const observedAt = '2026-12-03T12:00:00Z';
const identity = {
  copyId: entry.id,
  systemId,
  observation: {
    raHash: 'e'.repeat(32),
    fileSha256: entry.sha256,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    observedAt,
  },
  state: 'listed_compatible',
  listing: {
    title: 'Synthetic Pocket Circuit Advance',
    pageGameId: 910000005,
    sourceUrl: 'https://retroachievements.org/game/910000005/hashes',
    capturedAt: observedAt,
    captureSha256: 'a'.repeat(64),
    labels: [],
  },
} satisfies RaIdentity;
const output = '/example/Games/Handheld/Verified Pocket Circuit.gba';
const check = fn<IdentityService['check']>(async (copyId, chosenSystem) => ({
  identity,
  probe: { copyId, systemId: chosenSystem, result: { state: 'computed', ...identity.observation } },
}));
const prepared = {
  state: 'prepared',
  copy: {
    copyId: identity.copyId,
    systemId,
    sourceSha256: identity.observation.fileSha256,
    output,
    outputSha256: identity.observation.fileSha256,
    outputBytes: entry.sizeBytes,
    directorySyncError: null,
    raHash: identity.observation.raHash,
    engineVersion: identity.observation.engineVersion,
    readerVersion: identity.observation.readerVersion,
    validatorVersion: identity.observation.validatorVersion,
    listing: identity.listing,
  },
} as const;
const save = fn<VerifiedCopy['save']>(async () => prepared);
const open = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

async function unexpectedCartridgeAction(): Promise<never> {
  throw new Error('The raw Game Boy Advance copy story does not patch or launch games.');
}

export const CheckAndSaveASeparateGameBoyAdvanceCartridge: Story = {
  args: {
    client: {
      ...source,
      environment: 'fixture',
      readCapabilities: async () => ({
        ...(await source.readCapabilities()),
        raIdentification: true,
        verifiedGameBoyCopy: true,
        patching: true,
        retroarchNesTemporaryPlay: true,
      }),
      retroAchievements: {
        check,
        read: async (copyId, requestedSystem) => ({
          identity: check.mock.calls.length
            ? identity
            : { copyId, systemId: requestedSystem, observation: null, state: 'unobserved' },
          ownership: { state: 'hash_unavailable' },
        }),
        readSavedGame: async () => null,
        readProgress: async () => null,
        readAchievementDates: unavailableAchievementDates,
        refreshProgress: async () => {
          throw new Error('No RetroAchievements profile is selected.');
        },
      },
      catalogPatchPreparation: {
        review: unexpectedCartridgeAction,
        save: unexpectedCartridgeAction,
        open: unexpectedCartridgeAction,
      },
      nesPatchPreparation: {
        choosePatch: unexpectedCartridgeAction,
        review: unexpectedCartridgeAction,
        save: unexpectedCartridgeAction,
        open: unexpectedCartridgeAction,
      },
      retroArchSetup: {
        readSaved: async () => null,
        readActivity: async () => ({ state: 'idle' as const }),
        readRecentPlay: async () => null,
        readGamePlayTargets: async () => [],
        readActiveWindow: async () => null,
        readCheckpoint: async () => null,
        readHistory: async () => ({ snapshots: [], nextBefore: null }),
        readRecovery: unexpectedCartridgeAction,
        selectFile: unexpectedCartridgeAction,
        check: unexpectedCartridgeAction,
        save: unexpectedCartridgeAction,
        exportRecovery: unexpectedCartridgeAction,
        keepRecoveredCheckpoint: unexpectedCartridgeAction,
        exportSave: unexpectedCartridgeAction,
        exportSaveReceipt: unexpectedCartridgeAction,
        compareSave: unexpectedCartridgeAction,
        returnToWindow: unexpectedCartridgeAction,
        play: unexpectedCartridgeAction,
      },
      verifiedGameBoyAdvanceCopy: { save, open },
    },
  },
  beforeEach: () => {
    check.mockClear();
    save.mockClear();
    open.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gba' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(check).toHaveBeenCalledWith(entry.id, systemId);
    await userEvent.click(
      await canvas.findByRole('button', { name: 'Save separate Game Boy Advance copy' }),
    );
    await expect(await canvas.findByText(output)).toBeVisible();
    await expect(save).toHaveBeenCalledWith(
      entry.id,
      entry.sha256,
      identity.listing.pageGameId,
      identity.listing.captureSha256,
    );
    await expect(canvas.queryByText('RetroArch play')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Prepare a listed patch')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Prepare a patched NES copy')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(await canvas.findByText(/^The prepared file has changed/)).toBeVisible();
  },
};

const archive = {
  ...entry,
  fileName: 'Pocket Circuit.zip',
  relativePath: 'Pocket Circuit.zip',
  path: '/example/Games/Handheld/Pocket Circuit.zip',
  extension: 'zip',
};
const archiveSource = createFixtureClient(
  'game-boy-family-verified-zip',
  {
    ...snapshot,
    entries: snapshot.entries.map((item) => (item.id === archive.id ? archive : item)),
  },
  true,
);
const systems = [
  { id: GAME_BOY_ADVANCE_SYSTEM_ID, name: 'Game Boy Advance', extension: 'gba', gameId: 910000005 },
  { id: GAME_BOY_SYSTEM_ID, name: 'Game Boy', extension: 'gb', gameId: 910000004 },
  { id: GAME_BOY_COLOR_SYSTEM_ID, name: 'Game Boy Color', extension: 'gbc', gameId: 910000006 },
] as const;

function archiveIdentity(systemId: number) {
  const system = systems.find(({ id }) => id === systemId);
  if (!system) return null;
  return {
    ...identity,
    systemId,
    listing: {
      ...identity.listing,
      title: `Synthetic Pocket Circuit for ${system.name}`,
      pageGameId: system.gameId,
      sourceUrl: `https://retroachievements.org/game/${system.gameId}/hashes`,
    },
  };
}

const checkArchive = fn<IdentityService['check']>(async (copyId, requestedSystem) => {
  const selected = archiveIdentity(requestedSystem);
  return {
    identity: selected,
    probe: {
      copyId,
      systemId: requestedSystem,
      result: selected
        ? { state: 'computed', ...selected.observation }
        : { state: 'archive_rejected', reason: { kind: 'noMatchingMember' } },
    },
  };
});

const saveArchive = fn<VerifiedCopy['save']>(async (_copyId, _sourceSha256, gameId) => {
  const system = systems.find((item) => item.gameId === gameId);
  const selected = system && archiveIdentity(system.id);
  if (!system || !selected) throw new Error('Unexpected cartridge system.');
  return {
    ...prepared,
    copy: {
      ...prepared.copy,
      systemId: system.id,
      listing: selected.listing,
      output: output.replace(/\.gba$/, `.${system.extension}`),
      outputSha256: 'b'.repeat(64),
    },
  };
});

export const ChooseGameBoyFamilySystemForAZip: Story = {
  args: {
    client: {
      ...archiveSource,
      readCapabilities: async () => ({
        ...(await archiveSource.readCapabilities()),
        raIdentification: true,
        verifiedGameBoyCopy: true,
        retroarchGameBoyPlay: true,
      }),
      retroAchievements: {
        check: checkArchive,
        read: async (copyId, requestedSystem) => ({
          identity: (checkArchive.mock.calls.some(([, checked]) => checked === requestedSystem) &&
            archiveIdentity(requestedSystem)) || {
            copyId,
            systemId: requestedSystem,
            observation: null,
            state: 'unobserved',
          },
          ownership: { state: 'hash_unavailable' },
        }),
        readSavedGame: async () => null,
        readProgress: async () => null,
        readAchievementDates: unavailableAchievementDates,
        refreshProgress: async () => {
          throw new Error('No RetroAchievements profile is selected.');
        },
      },
      retroArchSetup:
        CheckAndSaveASeparateGameBoyAdvanceCartridge.args?.client?.retroArchSetup ?? null,
      verifiedGameBoyCopy: { save: saveArchive, open },
      verifiedGameBoyColorCopy: { save: saveArchive, open },
      verifiedGameBoyAdvanceCopy: { save: saveArchive, open },
    },
  },
  beforeEach: () => {
    checkArchive.mockClear();
    saveArchive.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.zip' }),
    );
    const picker = await canvas.findByRole('combobox', { name: 'Cartridge system' });
    await expect(picker).toHaveValue(String(NES_FAMICOM_SYSTEM_ID));
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(checkArchive).toHaveBeenCalledWith(archive.id, NES_FAMICOM_SYSTEM_ID);
    await expect(
      await canvas.findByText(/This archive has no NES\/Famicom cartridge file/),
    ).toBeVisible();

    picker.focus();
    for (const { id, name, extension, gameId } of systems) {
      await userEvent.selectOptions(picker, String(id));
      await expect(picker).toHaveFocus();
      const action = { name: new RegExp(`^Save separate ${name} copy$`) };
      await expect(canvas.queryByRole('button', action)).not.toBeInTheDocument();
      await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
      await expect(checkArchive).toHaveBeenLastCalledWith(archive.id, id);
      await userEvent.click(await canvas.findByRole('button', action));
      await expect(saveArchive).toHaveBeenLastCalledWith(
        archive.id,
        archive.sha256,
        gameId,
        identity.listing.captureSha256,
      );
      await expect(
        await canvas.findByText(output.replace(/\.gba$/, `.${extension}`)),
      ).toBeVisible();
      await expect(canvas.queryByText('RetroArch play')).not.toBeInTheDocument();
    }
    saveArchive.mockResolvedValueOnce({
      state: 'copy_rejected',
      reason: { state: 'unsupported_format' },
    });
    await userEvent.click(
      canvas.getByRole('button', { name: 'Save separate Game Boy Color copy' }),
    );
    await expect(
      await canvas.findByText(
        'Choose a .gbc cartridge or a ZIP with one compatible .gb or .gbc cartridge.',
      ),
    ).toBeVisible();
    await userEvent.selectOptions(picker, String(NES_FAMICOM_SYSTEM_ID));
    await expect(
      canvas.queryByRole('button', { name: /^Save separate Game Boy/ }),
    ).not.toBeInTheDocument();
  },
};
