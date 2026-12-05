import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { GAME_BOY_ADVANCE_SYSTEM_ID } from '../lib/library-queries';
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
const save = fn<VerifiedCopy['save']>(async () => ({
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
}));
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
