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
if (!original) throw new Error('The GDI story needs a scanned file.');
const descriptor = {
  ...original,
  extension: 'gdi',
  fileName: 'Orchard Dream.gdi',
  relativePath: 'Orchard Dream.gdi',
  path: '/example/Games/Orchard Dream.gdi',
};
const fixture = createFixtureClient(
  'gdi-track-review',
  { ...library, entries: [descriptor] },
  true,
);
const review = fn<NonNullable<ApplicationClient['reviewDiscGdi']>>();
const changed = 'The GDI file changed. Rescan its folder and review the file again.';

export const ReviewGdiTrackGeometryAndInventory: Story = {
  args: { client: { ...fixture, reviewDiscGdi: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: descriptor.id,
        sha256: descriptor.sha256,
        tracks: [
          {
            trackNumber: 1,
            lineNumber: 2,
            relativePath: 'tracks/Data.bin',
            startSector: 0,
            trackType: 4,
            sectorSize: 2048,
            fileOffset: 16,
            reference: { state: 'recorded_present', copyId: 'data-track', sha256: '1'.repeat(64) },
          },
          {
            trackNumber: 2,
            lineNumber: 3,
            relativePath: 'Music.raw',
            startSector: 450,
            trackType: 0,
            sectorSize: 2352,
            fileOffset: 0,
            reference: { state: 'recorded_missing', copyId: 'audio-track', sha256: '2'.repeat(64) },
          },
          {
            trackNumber: 3,
            lineNumber: 4,
            relativePath: 'Other.bin',
            startSector: 900,
            trackType: 8,
            sectorSize: 512,
            fileOffset: 0,
            reference: { state: 'unsupported_format' },
          },
        ],
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Dream.gdi' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const inspect = canvas.getByRole('button', { name: 'Review GDI file' });
    inspect.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'GDI track order' });
    await expect(
      [...order.children].map((file) => [
        file.getAttribute('value'),
        file.querySelector('strong')?.textContent,
      ]),
    ).toEqual([
      ['1', 'tracks/Data.bin'],
      ['2', 'Music.raw'],
      ['3', 'Other.bin'],
    ]);
    for (const text of [
      'tracks/Data.bin',
      'Present at last scan.',
      'Data · 2048 bytes per sector',
      'Start sector 0 · File offset 16 bytes',
      'Music.raw',
      'Missing at last scan.',
      'Audio · 2352 bytes per sector',
      'Unsupported track type or sector size.',
    ]) {
      await expect(canvas.getByText(text)).toBeVisible();
    }
    await expect(canvas.queryByText(/^Track bytes/)).not.toBeInTheDocument();
    await expect(review).toHaveBeenCalledWith(descriptor.id, descriptor.sha256);
    await expect(inspect).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'GDI track order' })).not.toBeInTheDocument();
    await expect(inspect).toHaveFocus();
  },
};

export const VerifyCurrentGdiTrackBytes: Story = {
  args: { client: { ...fixture, reviewDiscGdi: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        copyId: descriptor.id,
        sha256: descriptor.sha256,
        tracks: (
          [
            ['verified', 8, { state: 'sectors', completeSectors: '2', trailingBytes: '13' }],
            ['changed', 0],
            ['unavailable', 0],
            ['verified', 0, { state: 'no_complete_sector', remainingBytes: '1' }],
            ['verified', 900, { state: 'offset_beyond_end', fileBytes: '1' }],
          ] as const
        ).map(([verification, fileOffset, fileExtent], index) => ({
          trackNumber: index + 1,
          lineNumber: index + 2,
          relativePath: `Track ${index + 1}.bin`,
          startSector: index * 450,
          trackType: 4,
          sectorSize: 2048,
          fileOffset,
          reference: {
            state: 'recorded_present',
            copyId: `track-${index + 1}`,
            sha256: String(index + 1).repeat(64),
          },
          verification,
          ...(fileExtent && { fileExtent }),
        })),
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Dream.gdi' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const verify = canvas.getByRole('button', { name: 'Verify track files' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    const order = await canvas.findByRole('list', { name: 'GDI track order' });
    await expect(
      [...order.children].map((track) =>
        [...track.querySelectorAll('p')].slice(0, 2).map((paragraph) => paragraph.textContent),
      ),
    ).toEqual([
      ['Present at last scan.', 'Track bytes match the last scan.'],
      ['Present at last scan.', 'Track bytes changed since the last scan.'],
      ['Present at last scan.', 'Track bytes could not be read.'],
      ['Present at last scan.', 'Track bytes match the last scan.'],
      ['Present at last scan.', 'Track bytes match the last scan.'],
    ]);
    const rows = [...order.children];
    await expect(rows[0]).toHaveTextContent('2 complete sectors · 13 trailing bytes');
    await expect(rows[3]).toHaveTextContent(
      'No complete sectors. 1 byte remains after the offset.',
    );
    await expect(rows[4]).toHaveTextContent(
      'File offset is past the end of the file. Verified length is 1 byte.',
    );
    for (const row of rows.slice(1, 3)) {
      await expect(row).not.toHaveTextContent(/complete sectors|trailing bytes|past the end/);
    }
    await expect(review).toHaveBeenCalledWith(descriptor.id, descriptor.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'GDI track order' })).not.toBeInTheDocument();
    await expect(verify).toHaveFocus();
  },
};

export const AndroidDoesNotOfferDesktopTrackReview: Story = {
  args: {
    client: {
      ...fixture,
      id: 'gdi-track-review-on-android',
      environment: 'native',
      reviewDiscGdi: review,
      readCapabilities: async () => ({
        ...(await fixture.readCapabilities()),
        androidLibrary: true,
      }),
    },
  },
  beforeEach: () => {
    review.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Dream.gdi' }),
    );
    await expect(canvas.getByRole('heading', { name: 'File details' })).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Review GDI file' })).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('button', { name: 'Verify track files' }),
    ).not.toBeInTheDocument();
    await expect(review).not.toHaveBeenCalled();
  },
};
