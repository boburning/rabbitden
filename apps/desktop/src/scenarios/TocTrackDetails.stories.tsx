import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';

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
if (!original) throw new Error('The TOC story needs a scanned file.');
const descriptor = {
  ...original,
  extension: 'toc',
  fileName: 'Orchard Disc.TOC',
  relativePath: 'Orchard Disc.TOC',
  path: '/example/Games/Orchard Disc.TOC',
};
const fixture = createFixtureClient(
  'cdrdao-toc-review',
  { ...library, entries: [descriptor] },
  true,
);
type TocClient = NonNullable<ApplicationClient['reviewDiscToc']>;
const review = fn<TocClient>();
const changed = 'The TOC file changed. Rescan its folder and review the file again.';
const references = [
  { path: 'Data.bin', lineNumber: 4, directive: 'DATAFILE', verification: 'verified' },
  { path: 'Music.wav', lineNumber: 6, directive: 'AUDIOFILE', verification: 'changed' },
  { path: 'Missing.raw', lineNumber: 7, directive: 'FILE', verification: 'unavailable' },
] as const;

function report(verifyFiles: boolean): NonNullable<Awaited<ReturnType<TocClient>>> {
  const files = references.map(({ path, lineNumber, directive, verification }, index) => ({
    lineNumber,
    relativePath: path,
    directive,
    reference: {
      state: 'recorded_present' as const,
      copyId: `toc-file-${index + 1}`,
      sha256: String(index + 1).repeat(64),
    },
    ...(verifyFiles ? { verification } : {}),
  }));
  return {
    copyId: descriptor.id,
    sha256: descriptor.sha256,
    tracks: [
      {
        trackNumber: 3,
        lineNumber: 3,
        mode: 'MODE1',
        subchannelMode: null,
        files: files.slice(0, 1),
      },
      { trackNumber: 4, lineNumber: 5, mode: 'AUDIO', subchannelMode: 'RW', files: files.slice(1) },
    ],
    sourceIssues: [{ state: 'unsupported_input', lineNumber: 8, directive: 'FIFO' }],
  };
}

export const ReviewsTheTocAndVerifiesIndexedTrackFiles: Story = {
  args: { client: { ...fixture, reviewDiscToc: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce(report(false))
      .mockResolvedValueOnce(report(true))
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disc.TOC' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const toc = within(canvas.getByRole('region', { name: 'TOC file' }));
    await userEvent.click(toc.getByRole('button', { name: 'Review TOC file' }));
    const order = await toc.findByRole('list', { name: 'TOC track order' });
    await expect(
      [...order.children].map((row) => [
        row.getAttribute('value'),
        row.querySelector('strong')?.textContent,
      ]),
    ).toEqual([
      ['3', 'MODE1'],
      ['4', 'AUDIO · RW'],
    ]);
    await expect(toc.getByText('AUDIOFILE · Present at last scan.')).toBeVisible();
    await expect(toc.getByText('The FIFO source on line 8 needs a regular file.')).toBeVisible();
    await expect(toc.queryByText(/^Track bytes/)).not.toBeInTheDocument();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256);

    const verify = toc.getByRole('button', { name: 'Verify track files' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await toc.findByText('Track bytes match the last scan.')).toBeVisible();
    await expect(toc.getByText('Track bytes changed since the last scan.')).toBeVisible();
    await expect(toc.getByText('Track bytes could not be read.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await toc.findByText(changed)).toBeVisible();
    await expect(toc.queryByRole('list', { name: 'TOC track order' })).not.toBeInTheDocument();
  },
};
