import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { APPLE_II_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The Apple II story needs a scanned disk.');
const disks = (
  [
    ['ProDOS.PO', 'PO'],
    ['Container.2MG', '2MG'],
    ['Alternate.2IMG', '2IMG'],
  ] as const
).map(([fileName, extension]) => ({
  ...original,
  id: fileName,
  fileName: fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
}));
const fixture = createFixtureClient('apple-disk-check', { ...library, entries: disks }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'copy_changed' } },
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

export const RoutesProDosAnd2ImgToAnAppleIiCheck: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const disk of disks) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${disk.fileName}` }),
      );
      await expect(canvas.queryByRole('combobox', { name: 'Disk system' })).toBeNull();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText('File changed. Rescan its folder before checking again.'),
      ).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

type SaveAppleDisk = NonNullable<ApplicationClient['verifiedApple2ProDosCopy']>['save'];
type OpenAppleDisk = NonNullable<ApplicationClient['verifiedApple2ProDosCopy']>['open'];

const appleCopies = [
  {
    source: 'ProDOS.PO',
    output: '/example/Games/Prepared.po',
    pageGameId: 78105,
    raHash: '25912f470317f265efe951eb538cfcd6',
    outputBytes: 143360,
  },
  {
    source: 'Alternate.2IMG',
    output: '/example/Games/Prepared.2mg',
    pageGameId: 78107,
    raHash: '2636397636ea25000646a51d0a19e251',
    outputBytes: 143430,
  },
] as const;

function appleListing(copy: (typeof appleCopies)[number]) {
  return {
    pageGameId: copy.pageGameId,
    sourceUrl: `https://retroachievements.org/game/${copy.pageGameId}/hashes`,
    title: `Synthetic ${copy.source} volume`,
    capturedAt: '2026-01-01T00:00:00Z',
    captureSha256: 'a'.repeat(64),
    labels: [],
  };
}

function appleObservation(copy: (typeof appleCopies)[number], fileSha256: string) {
  return {
    raHash: copy.raHash,
    fileSha256,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    observedAt: '2026-01-01T00:00:00Z',
  };
}

const appleSaves = appleCopies.map((copy) => ({
  ...copy,
  save: fn<SaveAppleDisk>(async (copyId, sourceSha256) => ({
    state: 'prepared',
    copy: {
      copyId,
      systemId: APPLE_II_SYSTEM_ID,
      sourceSha256,
      output: copy.output,
      outputBytes: copy.outputBytes,
      outputSha256: sourceSha256,
      listing: appleListing(copy),
      directorySyncError: null,
      ...appleObservation(copy, sourceSha256),
    },
  })),
}));
const [saveProDos, saveContainer] = appleSaves;
if (!saveProDos || !saveContainer) throw new Error('The Apple II copy story needs both formats.');
const open = fn<OpenAppleDisk>(async () => ({ state: 'output_changed' }));
const archive = {
  ...original,
  id: 'archive',
  fileName: 'Archive.PO',
  extension: 'PO',
  relativePath: 'Archive.PO',
  path: '/example/Games/Archive.PO',
};
const copyClient: ApplicationClient = {
  ...createFixtureClient('apple-disk-copy', { ...library, entries: [...disks, archive] }, true),
  environment: 'native',
  readCapabilities: async () => ({
    ...(await client.readCapabilities()),
    verifiedDedicatedCartridgeCopy: true,
  }),
  retroAchievements: {
    ...client.retroAchievements,
    read: async (copyId, systemId) => {
      const copy = appleCopies.find(({ source }) => source === copyId) ?? appleCopies[0];
      return {
        identity: {
          copyId,
          systemId,
          state: 'listed_compatible',
          observation: {
            ...appleObservation(copy, original.sha256),
            rawInput: copyId !== archive.id,
          },
          listing: appleListing(copy),
        },
        ownership: { state: 'unknown' },
      };
    },
  },
  verifiedApple2ProDosCopy: { save: saveProDos.save, open },
  verifiedApple2ContainerCopy: { save: saveContainer.save, open },
};

export const SavesRawAppleIiDisksWithCanonicalOutputSuffixes: StoryObj<typeof meta> = {
  args: { client: copyClient },
  beforeEach: () => {
    saveProDos.save.mockClear();
    saveContainer.save.mockClear();
    open.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const copy of appleSaves) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${copy.source}` }),
      );
      const save = await canvas.findByRole('button', { name: 'Save separate disk image' });
      save.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Saved a verified disk image.')).toBeVisible();
      await expect(copy.save).toHaveBeenCalledWith(
        copy.source,
        original.sha256,
        copy.pageGameId,
        appleListing(copy).captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
      await expect(open).toHaveBeenLastCalledWith(
        expect.objectContaining({
          copyId: copy.source,
          systemId: APPLE_II_SYSTEM_ID,
          output: copy.output,
          outputSha256: original.sha256,
        }),
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Archive.PO' }),
    );
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Save separate disk image' })).toBeNull();
  },
};
