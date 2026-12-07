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
type ExportPlaylist = NonNullable<ApplicationClient['exportReviewedDiscPlaylist']>;
const exportPlaylist = fn<ExportPlaylist>();
const changed = 'The playlist changed. Rescan its folder and review the playlist again.';

export const ReviewDiscOrderAndRecoverFromAnEdit: Story = {
  args: {
    client: { ...fixture, reviewDiscPlaylist: review, exportReviewedDiscPlaylist: exportPlaylist },
  },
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
    await expect(canvas.queryByRole('button', { name: 'Reorder discs' })).not.toBeInTheDocument();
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

type VerifyTracks = NonNullable<ApplicationClient['verifyDiscPlaylistTracks']>;
const verifyTracks = fn<VerifyTracks>();
const mdf = 'Media/Étoile  Disc.mdf';
const invalid = 'The MDS descriptor has an invalid file reference';
const largeChd = 9007199254740993n;

export const VerifiesTrackFilesBesideTheirOwnDisc: Story = {
  args: {
    client: { ...fixture, reviewDiscPlaylist: review, verifyDiscPlaylistTracks: verifyTracks },
  },
  beforeEach: () => {
    review.mockClear();
    verifyTracks.mockReset();
    verifyTracks
      .mockResolvedValueOnce({
        members: ['First.cue', 'Malformed.MDS', 'Later.MDS', 'Final.chd', 'Later.MDS'].map(
          (relativePath, index) => ({
            discNumber: index + 1,
            lineNumber: index + 2,
            relativePath,
            reference: { state: 'recorded_present', copyId: relativePath, sha256: '1'.repeat(64) },
            verification: 'verified',
          }),
        ),
        trackReviews: {
          'First.cue': {
            state: 'cue',
            review: {
              copyId: 'First.cue',
              sha256: '1'.repeat(64),
              trackIssues: [],
              files: (
                [
                  ['Track  1.bin', 'changed'],
                  ['Track 1.bin', 'verified'],
                ] as const
              ).map(([relativePath, verification], index) => ({
                lineNumber: 1 + index,
                relativePath,
                fileType: 'BINARY',
                tracks: [],
                reference: {
                  state: 'recorded_present',
                  copyId: relativePath,
                  sha256: '2'.repeat(64),
                },
                verification,
              })),
            },
          },
          'Malformed.MDS': { state: 'failed', code: 'invalid_emulator_content', message: invalid },
          'Later.MDS': {
            state: 'mds',
            review: {
              copyId: 'Later.MDS',
              sha256: '1'.repeat(64),
              version: [1, 5],
              declaredName: 'Media\\Étoile  Disc.mdf',
              files: [
                {
                  relativePath: mdf,
                  reference: {
                    state: 'recorded_present',
                    copyId: 'disc-data',
                    sha256: 'a'.repeat(64),
                  },
                  verification: 'unavailable',
                },
              ],
            },
          },
          'Final.chd': {
            state: 'chd',
            review: {
              version: 5,
              logicalBytes: largeChd.toString(),
              hunkBytes: 4096,
              unitBytes: 2048,
              compression: ['zlib'],
              parentSha1: 'b'.repeat(40),
              sha1: null,
              dataSha1: null,
            },
          },
        },
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard discs.m3u' }),
    );
    const action = canvas.getByRole('button', { name: 'Verify tracks and sidecars' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'Playlist order' });
    const rows = [...order.children];
    await expect(rows.map((row) => row.querySelector('strong')?.textContent)).toEqual([
      'First.cue',
      'Malformed.MDS',
      'Later.MDS',
      'Final.chd',
      'Later.MDS',
    ]);
    for (const [path, status] of [
      ['Track  1.bin', 'Track bytes changed since the last scan.'],
      ['Track 1.bin', 'Track bytes match the last scan.'],
    ] as const) {
      const file = canvas.getByText(path, { normalizer: (value) => value });
      await expect(file).toHaveStyle({ whiteSpace: 'pre-wrap' });
      await expect(file.closest('li')).toHaveTextContent(status);
    }
    await expect(rows[1]).toHaveTextContent(invalid);
    await expect(rows[2]).toHaveTextContent('File bytes could not be read.');
    await expect(rows[3]).toHaveTextContent(`${largeChd.toLocaleString()} bytes`);
    await expect(rows[3]).toHaveTextContent('Required parent SHA-1');
    await expect(rows[4]).toHaveTextContent('File bytes could not be read.');
    const paths = canvas.getAllByText(mdf, { normalizer: (value) => value });
    await expect(paths).toHaveLength(2);
    await expect(paths[0]).toHaveStyle({ whiteSpace: 'pre-wrap' });
    await expect(verifyTracks).toHaveBeenLastCalledWith(playlist.id, playlist.sha256);
    await expect(review).not.toHaveBeenCalled();
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'Playlist order' })).toBeNull();
    await expect(action).toHaveFocus();
  },
};

const reviewedCopies = [
  { copyId: 'disc-1', sha256: '1'.repeat(64) },
  { copyId: 'disc-2', sha256: '2'.repeat(64) },
] as const;
const output = '/example/Games/Second disc first.m3u';

export const ReorderAndSaveANewPlaylist: Story = {
  args: {
    client: { ...fixture, reviewDiscPlaylist: review, exportReviewedDiscPlaylist: exportPlaylist },
  },
  beforeEach: () => {
    review.mockReset();
    review.mockResolvedValue({
      copyId: playlist.id,
      sha256: playlist.sha256,
      members: ([0, 1, 0] as const).map((disc, index) => ({
        discNumber: index + 1,
        lineNumber: index + 2,
        relativePath: `Disc ${disc + 1}.cue`,
        reference: { state: 'recorded_present', ...reviewedCopies[disc] },
      })),
    });
    exportPlaylist.mockReset();
    exportPlaylist.mockResolvedValueOnce(null).mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    let finishWrite = () => {};
    exportPlaylist.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishWrite = () =>
            resolve({
              output,
              sha256: 'e'.repeat(64),
              members: [],
              directorySyncError: 'Sync failed',
            });
        }),
    );
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard discs.m3u' }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Review playlist' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Reorder discs' }));
    const draft = canvas.getByRole('list', { name: 'New disc order' });
    const paths = (list: HTMLElement) =>
      [...list.querySelectorAll('li strong')].map((label) => label.textContent);
    const move = canvas.getByRole('button', { name: 'Move earlier, disc 2' });
    move.focus();
    await userEvent.keyboard('{Enter}');
    await expect(move).toHaveFocus();
    await expect(paths(draft)).toEqual(['Disc 2.cue', 'Disc 1.cue', 'Disc 1.cue']);
    await expect(paths(canvas.getByRole('list', { name: 'Playlist order' }))).toEqual([
      'Disc 1.cue',
      'Disc 2.cue',
      'Disc 1.cue',
    ]);
    const save = canvas.getByRole('button', { name: 'Save new playlist…' });
    await userEvent.click(save);
    await expect(exportPlaylist).toHaveBeenNthCalledWith(1, playlist.id, playlist.sha256, [
      reviewedCopies[1],
      reviewedCopies[0],
      reviewedCopies[0],
    ]);
    await expect(save).not.toHaveAttribute('aria-disabled', 'true');
    await expect(canvas.queryByText(output)).not.toBeInTheDocument();
    await userEvent.click(save);
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(paths(draft)).toEqual(['Disc 2.cue', 'Disc 1.cue', 'Disc 1.cue']);
    await userEvent.click(save);
    await expect(await canvas.findByText('Saving the new playlist…')).toBeVisible();
    const inspect = canvas.getByRole('button', { name: 'Review playlist' });
    await expect(inspect).toHaveAttribute('aria-disabled', 'true');
    await expect(canvas.getByRole('button', { name: 'Verify disc files' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(inspect);
    await userEvent.click(save);
    await expect(review).toHaveBeenCalledTimes(1);
    await expect(exportPlaylist).toHaveBeenCalledTimes(3);
    await expect(paths(draft)).toEqual(['Disc 2.cue', 'Disc 1.cue', 'Disc 1.cue']);
    finishWrite();
    await expect(await canvas.findByText(output)).toBeVisible();
    await expect(
      canvas.getByText('The system could not confirm the write to the destination folder.'),
    ).toBeVisible();
    await expect(inspect).not.toHaveAttribute('aria-disabled', 'true');
  },
};
