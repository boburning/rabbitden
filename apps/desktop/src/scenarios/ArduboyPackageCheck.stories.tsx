import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ARDUBOY_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Arduboy story needs scanned packages.');
const media = (
  [
    [
      'Wrapped.ARDUBOY',
      'Choose a native .arduboy package with a root info.json manifest and one program.',
      'unsupportedLayout',
    ],
    [
      'Incomplete.arduboy',
      'The Arduboy package is missing a file listed in its manifest.',
      'noMatchingMember',
    ],
    [
      'Undeclared.arduboy',
      'The Arduboy package has duplicate names or undeclared program or flash files.',
      'ambiguousMembers',
    ],
  ] as const
).map(([fileName, message, reason]) => ({
  ...original,
  id: fileName,
  fileName,
  extension: 'arduboy',
  relativePath: fileName,
  path: '/example/Games/' + fileName,
  message,
  reason,
}));
const fixture = createFixtureClient('arduboy-package-check', { ...library, entries: media }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: {
    copyId,
    systemId,
    result: {
      state: 'archive_rejected',
      reason: { kind: media.find((file) => file.id === copyId)?.reason ?? 'unsupportedLayout' },
    },
  },
}));
const client = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
} satisfies ApplicationClient;

export const ChecksTheNativeArduboyPackage: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const file of media) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${file.fileName}` }),
      );
      await expect(
        await canvas.findByText('Check this Arduboy package against saved RetroAchievements data.'),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText(file.message)).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(file.id, ARDUBOY_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(file.id, ARDUBOY_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

const packageName = 'Marsh Walk.ARDUBOY';
const packageEntry = {
  ...original,
  id: 'direct-arduboy-package',
  fileName: packageName,
  extension: 'arduboy',
  relativePath: packageName,
  path: '/example/Games/' + packageName,
};
const packageListing = {
  pageGameId: 78111,
  sourceUrl: 'https://retroachievements.org/game/78111/hashes',
  title: 'Synthetic Marsh Walk',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'b'.repeat(64),
  labels: [],
};
const packageObservation = {
  raHash: 'a63391a1de5e67aac71f655146559774',
  fileSha256: packageEntry.sha256,
  engineVersion: 'fixture',
  readerVersion: 'fixture',
  validatorVersion: 'fixture',
  observedAt: packageListing.capturedAt,
  rawInput: false,
};
type PackageCopyService = NonNullable<ApplicationClient['verifiedArduboyPackageCopy']>;
const savePackage = fn<PackageCopyService['save']>(async (copyId, sourceSha256) => ({
  state: 'prepared',
  copy: {
    ...packageObservation,
    copyId,
    systemId: ARDUBOY_SYSTEM_ID,
    sourceSha256,
    output: '/example/Games/Marsh Walk prepared.arduboy',
    outputBytes: 621,
    outputSha256: sourceSha256,
    listing: packageListing,
    directorySyncError: null,
  },
}));
const openPackage = fn<PackageCopyService['open']>(async () => ({ state: 'output_changed' }));
const packageClient = {
  ...createFixtureClient('arduboy-package-copy', { ...library, entries: [packageEntry] }, true),
  environment: 'native',
  readCapabilities: async () => ({
    ...(await client.readCapabilities()),
    verifiedDedicatedCartridgeCopy: true,
  }),
  retroAchievements: {
    ...client.retroAchievements,
    read: async (copyId, systemId) => ({
      identity: {
        copyId,
        systemId,
        state: 'listed_compatible',
        observation: packageObservation,
        listing: packageListing,
      },
      ownership: { state: 'unknown' },
    }),
  },
  verifiedArduboyPackageCopy: { save: savePackage, open: openPackage },
} satisfies ApplicationClient;

export const SavesTheCompleteArduboyPackage: StoryObj<typeof meta> = {
  args: { client: packageClient },
  beforeEach: () => {
    savePackage.mockClear();
    openPackage.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: `View details for ${packageName}` }),
    );
    const save = await canvas.findByRole('button', { name: 'Save separate Arduboy package' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Saved a verified Arduboy package.')).toBeVisible();
    await expect(savePackage).toHaveBeenCalledWith(
      packageEntry.id,
      packageEntry.sha256,
      packageListing.pageGameId,
      packageListing.captureSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openPackage).toHaveBeenCalledWith(
      expect.objectContaining({
        systemId: ARDUBOY_SYSTEM_ID,
        output: '/example/Games/Marsh Walk prepared.arduboy',
        outputSha256: packageEntry.sha256,
      }),
    );
    await expect(
      await canvas.findByText(
        'The prepared file has changed. Check its location or prepare a new copy.',
      ),
    ).toBeVisible();
  },
};
