import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { FAMICOM_DISK_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Famicom Disk System story needs a scanned file.');
const disk = {
  ...original,
  extension: 'fds',
  fileName: 'Harbor Disk.FDS',
  relativePath: 'Harbor Disk.FDS',
  path: '/example/Games/Harbor Disk.FDS',
};
const fixture = createFixtureClient('famicom-disk-check', { ...library, entries: [disk] }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'rejected_image' } },
}));
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
let releaseCapabilities: () => void;
const client: ApplicationClient & { retroAchievements: IdentityClient } = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => {
    await new Promise<void>((resolve) => {
      releaseCapabilities = resolve;
    });
    return {
      ...(await fixture.readCapabilities()),
      localInventory: true,
      raIdentification: true,
    };
  },
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

export const ChecksTheDiskAfterDesktopAccessIsKnown: Story = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor Disk.FDS' }),
    );
    await expect(await canvas.findByText('Opening file check…')).toBeVisible();
    await expect(read).not.toHaveBeenCalled();
    releaseCapabilities();
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText(
        'Couldn’t read a complete Famicom Disk System disk image from this file.',
      ),
    ).toBeVisible();
    await expect(read).toHaveBeenCalledWith(disk.id, FAMICOM_DISK_SYSTEM_ID);
    await expect(check).toHaveBeenCalledWith(disk.id, FAMICOM_DISK_SYSTEM_ID);
    await expect(action).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: /^(Play|Open prepared|Save separate|Locate file)/ }),
    ).not.toBeInTheDocument();
  },
};

type DiskCopy = NonNullable<ApplicationClient['verifiedFamicomDiskCopy']>;
const output = '/example/Games/Verified.fds';
const listing = {
  pageGameId: 77305,
  title: 'Synthetic disk',
  sourceUrl: 'https://retroachievements.org/game/77305/hashes',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'a'.repeat(64),
  labels: [],
};
const observation = {
  raHash: '883ab3c7dfcc02d19d0e428dd43f098e',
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
    systemId: FAMICOM_DISK_SYSTEM_ID,
    sourceSha256,
    output,
    outputSha256: sourceSha256,
    outputBytes: 131016,
    directorySyncError: null,
    listing,
    ...observation,
  },
}));
const openDisk = fn<DiskCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesASeparateVerifiedDiskImage: Story = {
  args: {
    client: {
      ...client,
      id: 'famicom-disk-verified-copy',
      readCapabilities: async () => ({
        ...(await fixture.readCapabilities()),
        localInventory: true,
        raIdentification: true,
        verifiedFamicomDiskCopy: true,
      }),
      retroAchievements: {
        ...client.retroAchievements,
        read: async (copyId, systemId) => ({
          identity: { copyId, systemId, state: 'listed_compatible', observation, listing },
          ownership: { state: 'unknown' },
        }),
      },
      verifiedFamicomDiskCopy: { save: saveDisk, open: openDisk },
    },
  },
  beforeEach: () => {
    saveDisk.mockClear();
    openDisk.mockClear();
    saveDisk.mockResolvedValueOnce(null);
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor Disk.FDS' }),
    );
    const save = await canvas.findByRole('button', { name: 'Save separate disk image' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(saveDisk).toHaveBeenCalledOnce();
    await waitFor(() => expect(save).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.queryByRole('button', { name: 'Open prepared copy' }),
    ).not.toBeInTheDocument();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Saved a verified disk image.')).toBeVisible();
    await expect(saveDisk).toHaveBeenLastCalledWith(
      disk.id,
      disk.sha256,
      listing.pageGameId,
      listing.captureSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openDisk).toHaveBeenCalledWith(
      expect.objectContaining({
        systemId: FAMICOM_DISK_SYSTEM_ID,
        output,
        outputSha256: disk.sha256,
      }),
    );
    await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
  },
};
