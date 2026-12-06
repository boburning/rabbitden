import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { AMSTRAD_CPC_SYSTEM_ID, APPLE_II_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The DSK story needs a scanned file.');
const disk = {
  ...original,
  extension: 'DSK',
  fileName: 'Harbor.DSK',
  relativePath: 'Harbor.DSK',
  path: '/example/Games/Harbor.DSK',
};
const fixture = createFixtureClient('dsk-system-check', { ...library, entries: [disk] }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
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

export const RequiresAnExplicitDiskSystem: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor.DSK' }),
    );
    const system = await canvas.findByRole('combobox', { name: 'Disk system' });
    await expect(system).toHaveValue('');
    await expect(canvas.queryByRole('button', { name: 'Check file' })).toBeNull();
    await expect(read).not.toHaveBeenCalled();
    await userEvent.selectOptions(system, String(AMSTRAD_CPC_SYSTEM_ID));
    const firstCheck = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(firstCheck).not.toHaveAttribute('aria-disabled', 'true'));
    firstCheck.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Choose a disk image for Amstrad CPC/)).toBeVisible();
    await expect(read).toHaveBeenLastCalledWith(disk.id, AMSTRAD_CPC_SYSTEM_ID);
    await expect(check).toHaveBeenLastCalledWith(disk.id, AMSTRAD_CPC_SYSTEM_ID);
    await expect(firstCheck).toHaveFocus();
    await userEvent.selectOptions(system, String(APPLE_II_SYSTEM_ID));
    await expect(canvas.queryByText(/Choose a disk image for Amstrad CPC/)).toBeNull();
    const secondCheck = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(secondCheck).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(secondCheck);
    await expect(await canvas.findByText(/Choose a disk image for Apple II/)).toBeVisible();
    await expect(read).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
    await expect(check).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
  },
};

type DiskCopy = NonNullable<ApplicationClient['verifiedAmstradCpcDiskCopy']>;
const archive = {
  ...disk,
  id: 'archive',
  fileName: 'Archive.DSK',
  relativePath: 'Archive.DSK',
  path: '/example/Games/Archive.DSK',
};
const appleDisk = {
  ...disk,
  id: 'apple-disk',
  fileName: 'Apple II.DSK',
  relativePath: 'Apple II.DSK',
  path: '/example/Games/Apple II.DSK',
};
const destination = '/example/Games/Verified.dsk';
const listing = {
  pageGameId: 78104,
  title: 'Synthetic Amstrad preservation volume',
  sourceUrl: 'https://retroachievements.org/game/78104/hashes',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'a'.repeat(64),
  labels: [],
};
const appleListing = {
  ...listing,
  pageGameId: 78103,
  title: 'Synthetic Apple volume',
  sourceUrl: 'https://retroachievements.org/game/78103/hashes',
};
const observation = {
  raHash: 'a5c8ba3ab048409f6809ccb64194ff4b',
  fileSha256: disk.sha256,
  engineVersion: 'fixture',
  readerVersion: 'fixture',
  validatorVersion: 'fixture',
  observedAt: listing.capturedAt,
};
const saveDisk = fn<DiskCopy['save']>(async (copyId, sourceSha256) => ({
  state: 'prepared',
  copy: {
    copyId,
    systemId: AMSTRAD_CPC_SYSTEM_ID,
    sourceSha256,
    output: destination,
    outputSha256: sourceSha256,
    outputBytes: 768,
    directorySyncError: null,
    listing,
    ...observation,
  },
}));
const openDisk = fn<DiskCopy['open']>(async () => ({ state: 'output_changed' }));
const copyClient: ApplicationClient = {
  ...createFixtureClient(
    'amstrad-disk-copy',
    { ...library, entries: [disk, archive, appleDisk] },
    true,
  ),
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
        observation: {
          ...observation,
          raHash:
            systemId === APPLE_II_SYSTEM_ID
              ? 'dba0a2b241e84e53e01393981417f064'
              : observation.raHash,
          rawInput: copyId !== archive.id,
        },
        listing: systemId === APPLE_II_SYSTEM_ID ? appleListing : listing,
      },
      ownership: { state: 'unknown' },
    }),
  },
  verifiedAmstradCpcDiskCopy: { save: saveDisk, open: openDisk },
};

export const SavesOnlyAReviewedRawAmstradDisk: StoryObj<typeof meta> = {
  args: { client: copyClient },
  beforeEach: () => {
    saveDisk.mockClear();
    openDisk.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Apple II.DSK' }),
    );
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'Disk system' }),
      String(APPLE_II_SYSTEM_ID),
    );
    await expect(await canvas.findByText('Synthetic Apple volume')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Save separate disk image' })).toBeNull();

    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor.DSK' }),
    );
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'Disk system' }),
      String(AMSTRAD_CPC_SYSTEM_ID),
    );
    const save = await canvas.findByRole('button', { name: 'Save separate disk image' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Saved a verified disk image.')).toBeVisible();
    await expect(saveDisk).toHaveBeenCalledWith(
      disk.id,
      disk.sha256,
      listing.pageGameId,
      listing.captureSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openDisk).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: disk.id,
        systemId: AMSTRAD_CPC_SYSTEM_ID,
        output: destination,
        outputSha256: disk.sha256,
      }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Archive.DSK' }),
    );
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'Disk system' }),
      String(AMSTRAD_CPC_SYSTEM_ID),
    );
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Save separate disk image' })).toBeNull();
  },
};
