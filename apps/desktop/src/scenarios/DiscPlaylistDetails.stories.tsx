import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The disc playlist story needs a scanned file.');
const playlist = {
  ...original,
  extension: 'm3u',
  fileName: 'Orchard discs.m3u',
  relativePath: 'Orchard discs.m3u',
  path: '/example/Games/Orchard discs.m3u',
};
const fixture = createFixtureClient(
  'disc-playlist-review',
  { ...library, entries: [playlist] },
  true,
);
type Review = NonNullable<ApplicationClient['reviewDiscPlaylist']>;
const review = fn<Review>();
const changed = 'The playlist changed. Rescan its folder and review the playlist again.';

export const ReviewDiscOrderAndRecoverFromAnEdit: Story = {
  args: { client: { ...fixture, reviewDiscPlaylist: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: playlist.id,
        sha256: playlist.sha256,
        members: [
          {
            discNumber: 1,
            lineNumber: 2,
            relativePath: 'Disc 1.cue',
            reference: { state: 'recorded_present', copyId: 'disc-1', sha256: '1'.repeat(64) },
          },
          {
            discNumber: 2,
            lineNumber: 3,
            relativePath: 'Disc 2.cue',
            reference: { state: 'recorded_missing', copyId: 'disc-2', sha256: '2'.repeat(64) },
          },
          {
            discNumber: 3,
            lineNumber: 4,
            relativePath: 'New disc.cue',
            reference: { state: 'unindexed' },
          },
          {
            discNumber: 4,
            lineNumber: 5,
            relativePath: 'readme.txt',
            reference: { state: 'unsupported_format' },
          },
          {
            discNumber: 5,
            lineNumber: 6,
            relativePath: null,
            reference: { state: 'unusable_path' },
          },
        ],
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard discs.m3u' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const inspect = canvas.getByRole('button', { name: 'Review playlist' });
    inspect.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'Playlist order' });
    await expect(
      [...order.children].map((row) => row.querySelector('strong')?.textContent),
    ).toEqual(['Disc 1.cue', 'Disc 2.cue', 'New disc.cue', 'readme.txt', 'Line 6']);
    for (const status of [
      'Present at last scan.',
      'Missing at last scan.',
      'File not in Library. Rescan the folder.',
      'Unsupported disc format.',
      'Use a relative path in this folder.',
    ]) {
      await expect(canvas.getByText(status)).toBeVisible();
    }
    await expect(inspect).toHaveFocus();
    await expect(review).toHaveBeenCalledWith(playlist.id, playlist.sha256);
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'Playlist order' })).not.toBeInTheDocument();
    await expect(inspect).toHaveFocus();
  },
};

export const VerifyDirectPlaylistFilesInOrder: Story = {
  args: { client: { ...fixture, reviewDiscPlaylist: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: playlist.id,
        sha256: playlist.sha256,
        members: (
          [
            ['First.cue', 'verified'],
            ['Changed.gdi', 'changed'],
            ['Removed.toc', 'unavailable'],
            ['First.cue', 'verified'],
          ] as const
        ).map(([relativePath, verification], index) => ({
          discNumber: index + 1,
          lineNumber: index + 2,
          relativePath,
          reference: {
            state: 'recorded_present',
            copyId: relativePath,
            sha256: '1'.repeat(64),
          },
          verification,
        })),
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard discs.m3u' }),
    );
    const action = canvas.getByRole('button', { name: 'Verify disc files' });
    await expect(review).not.toHaveBeenCalled();
    action.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'Playlist order' });
    await expect(
      [...order.children].map((member) => [...member.children].map((part) => part.textContent)),
    ).toEqual([
      ['First.cue', 'Present at last scan.', 'Disc file bytes match the last scan.'],
      ['Changed.gdi', 'Present at last scan.', 'Disc file bytes changed since the last scan.'],
      ['Removed.toc', 'Present at last scan.', 'Disc file bytes could not be read.'],
      ['First.cue', 'Present at last scan.', 'Disc file bytes match the last scan.'],
    ]);
    await expect(review).toHaveBeenCalledWith(playlist.id, playlist.sha256, true);
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'Playlist order' })).not.toBeInTheDocument();
    await expect(action).toHaveFocus();
  },
};
