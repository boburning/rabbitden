import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { PC_8800_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type DiskCopy = NonNullable<ApplicationClient['verifiedPc8800DiskCopy']>;

const library = sampleLibrary();
const sample = library.entries[0];
if (!sample) throw new Error('The D88 story needs a scanned file.');
const disk = {
  ...sample,
  extension: 'd88',
  fileName: 'Orchard Disks.D88',
  relativePath: 'Orchard Disks.D88',
  path: '/example/Games/Orchard Disks.D88',
};
const archive = {
  ...disk,
  id: 'archive',
  fileName: 'Archive.D88',
  relativePath: 'Archive.D88',
  path: '/example/Games/Archive.D88',
};
const output = '/example/Games/Verified.d88';
const fixture = createFixtureClient(
  'pc8800-disk-copy',
  { ...library, entries: [disk, archive] },
  true,
);
const listing = {
  pageGameId: 794747,
  title: 'Synthetic D88 volumes',
  sourceUrl: 'https://retroachievements.org/game/794747/hashes',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'a'.repeat(64),
  labels: [],
};
const observation = {
  raHash: '91c7032e1b5582f90cefb0ac9ded4215',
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
    systemId: PC_8800_SYSTEM_ID,
    sourceSha256,
    output,
    outputSha256: sourceSha256,
    outputBytes: 1664,
    directorySyncError: null,
    listing,
    ...observation,
  },
}));
const openDisk = fn<DiskCopy['open']>(async () => ({ state: 'output_changed' }));
const client: ApplicationClient = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
    verifiedDedicatedCartridgeCopy: true,
  }),
  retroAchievements: {
    check: async (copyId, systemId) => ({
      identity: null,
      probe: { copyId, systemId, result: { state: 'unsupported_format' } },
    }),
    read: async (copyId, systemId) => ({
      identity: {
        copyId,
        systemId,
        state: 'listed_compatible',
        observation: { ...observation, rawInput: copyId === disk.id },
        listing,
      },
      ownership: { state: 'unknown' },
    }),
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
  verifiedPc8800DiskCopy: { save: saveDisk, open: openDisk },
};

export const SavesASeparateD88DiskImage: Story = {
  args: { client },
  beforeEach: () => {
    saveDisk.mockClear();
    openDisk.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disks.D88' }),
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
        systemId: PC_8800_SYSTEM_ID,
        output,
        outputSha256: disk.sha256,
      }),
    );
    await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Archive.D88' }),
    );
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Save separate disk image' }),
    ).not.toBeInTheDocument();
  },
};
