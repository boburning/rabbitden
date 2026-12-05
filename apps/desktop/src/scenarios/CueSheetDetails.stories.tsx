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
if (!original) throw new Error('The CUE sheet story needs a scanned file.');
const sheet = {
  ...original,
  extension: 'cue',
  fileName: 'Orchard Disc.cue',
  relativePath: 'Orchard Disc.cue',
  path: '/example/Games/Orchard Disc.cue',
};
const fixture = createFixtureClient('cue-sheet-review', { ...library, entries: [sheet] }, true);
const review = fn<NonNullable<ApplicationClient['reviewCueSheet']>>();
const changed = 'The CUE sheet changed. Rescan its folder and review the sheet again.';

export const ReviewCueFileAndTrackDeclarations: Story = {
  args: { client: { ...fixture, reviewCueSheet: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: sheet.id,
        sha256: sheet.sha256,
        files: [
          {
            lineNumber: 1,
            relativePath: 'Orchard Disc.bin',
            fileType: 'BINARY',
            reference: { state: 'recorded_present', copyId: 'data-track', sha256: '1'.repeat(64) },
            tracks: [
              {
                lineNumber: 2,
                trackNumber: 1,
                mode: 'MODE1/2352',
                indexes: [{ lineNumber: 3, indexNumber: 1, fileTime: '00:00:00' }],
              },
            ],
          },
          {
            lineNumber: 5,
            relativePath: 'Orchard Music.wav',
            fileType: 'WAVE',
            reference: { state: 'recorded_missing', copyId: 'audio-track', sha256: '2'.repeat(64) },
            tracks: [
              {
                lineNumber: 7,
                trackNumber: 2,
                mode: 'AUDIO',
                indexes: [{ lineNumber: 8, indexNumber: 1, fileTime: '00:02:00' }],
              },
            ],
          },
        ],
        trackIssues: [
          { state: 'invalid_track', lineNumber: 4 },
          { state: 'invalid_index', lineNumber: 6 },
        ],
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disc.cue' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const inspect = canvas.getByRole('button', { name: 'Review CUE sheet' });
    inspect.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'CUE file order' });
    await expect(
      [...order.children].map((file) => file.querySelector('strong')?.textContent),
    ).toEqual(['Orchard Disc.bin', 'Orchard Music.wav']);
    for (const text of [
      'BINARY · Present at last scan.',
      'WAVE · Missing at last scan.',
      'Track 01 · MODE1/2352',
      'Index 01 at 00:02:00',
      'Invalid TRACK on line 4.',
      'Invalid INDEX on line 6.',
    ]) {
      await expect(canvas.getByText(text)).toBeVisible();
    }
    await expect(review).toHaveBeenCalledWith(sheet.id, sheet.sha256);
    await expect(inspect).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'CUE file order' })).not.toBeInTheDocument();
    await expect(inspect).toHaveFocus();
  },
};

export const VerifyCurrentCueTrackBytes: Story = {
  args: { client: { ...fixture, reviewCueSheet: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: sheet.id,
        sha256: sheet.sha256,
        files: (['verified', 'changed', 'unavailable'] as const).map((verification, index) => ({
          lineNumber: index + 1,
          relativePath: `Track ${index + 1}.bin`,
          fileType: 'BINARY',
          reference: {
            state: 'recorded_present',
            copyId: `track-${index + 1}`,
            sha256: String(index + 1).repeat(64),
          },
          tracks: [],
          verification,
        })),
        trackIssues: [],
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disc.cue' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const verify = canvas.getByRole('button', { name: 'Verify track files' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    const tracks = await canvas.findByRole('list', { name: 'CUE file order' });
    await expect(
      [...tracks.children].map((file) =>
        [...file.querySelectorAll('p')].map((status) => status.textContent),
      ),
    ).toEqual([
      ['BINARY · Present at last scan.', 'Track bytes match the last scan.'],
      ['BINARY · Present at last scan.', 'Track bytes changed since the last scan.'],
      ['BINARY · Present at last scan.', 'Track bytes could not be read.'],
    ]);
    await expect(review).toHaveBeenCalledWith(sheet.id, sheet.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'CUE file order' })).not.toBeInTheDocument();
    await expect(verify).toHaveFocus();
  },
};
