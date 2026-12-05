import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { GAME_BOY_ADVANCE_SYSTEM_ID, NES_FAMICOM_SYSTEM_ID } from '../lib/library-queries';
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
        readRecentPlay: async () => null,
        readActiveWindow: async () => null,
        readCheckpoint: async () => null,
        readHistory: async () => ({ snapshots: [], nextBefore: null }),
        readRecovery: unexpectedCartridgeAction,
        selectFile: unexpectedCartridgeAction,
        check: unexpectedCartridgeAction,
        save: unexpectedCartridgeAction,
        exportRecovery: unexpectedCartridgeAction,
        exportSave: unexpectedCartridgeAction,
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
  'gba-verified-zip',
  {
    ...snapshot,
    entries: snapshot.entries.map((item) => (item.id === archive.id ? archive : item)),
  },
  true,
);
const checkArchive = fn<IdentityService['check']>(async (copyId, requestedSystem) => {
  if (requestedSystem === GAME_BOY_ADVANCE_SYSTEM_ID) {
    return {
      identity,
      probe: {
        copyId,
        systemId: requestedSystem,
        result: { state: 'computed', ...identity.observation },
      },
    };
  }
  return {
    identity: null,
    probe: {
      copyId,
      systemId: requestedSystem,
      result: { state: 'archive_rejected', reason: { kind: 'noMatchingMember' } },
    },
  };
});
const saveArchive = fn<VerifiedCopy['save']>(async () => ({
  ...prepared,
  copy: { ...prepared.copy, outputSha256: 'b'.repeat(64) },
}));

export const ChooseGameBoyAdvanceForAZip: Story = {
  args: {
    client: {
      ...archiveSource,
      readCapabilities: async () => ({
        ...(await archiveSource.readCapabilities()),
        raIdentification: true,
        verifiedGameBoyCopy: true,
      }),
      retroAchievements: {
        check: checkArchive,
        read: async (copyId, requestedSystem) => ({
          identity:
            checkArchive.mock.calls.some(([, checked]) => checked === requestedSystem) &&
            requestedSystem === GAME_BOY_ADVANCE_SYSTEM_ID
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
    await userEvent.selectOptions(picker, String(GAME_BOY_ADVANCE_SYSTEM_ID));
    await expect(picker).toHaveFocus();
    const prepare = () =>
      canvas.queryByRole('button', { name: 'Save separate Game Boy Advance copy' });
    await expect(prepare()).not.toBeInTheDocument();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(checkArchive).toHaveBeenLastCalledWith(archive.id, GAME_BOY_ADVANCE_SYSTEM_ID);
    await userEvent.click(
      await canvas.findByRole('button', { name: 'Save separate Game Boy Advance copy' }),
    );
    await expect(saveArchive).toHaveBeenCalledWith(
      archive.id,
      archive.sha256,
      identity.listing.pageGameId,
      identity.listing.captureSha256,
    );
    await expect(await canvas.findByText(output)).toBeVisible();
    await userEvent.selectOptions(picker, String(NES_FAMICOM_SYSTEM_ID));
    await expect(prepare()).not.toBeInTheDocument();
  },
};
