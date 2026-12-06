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
type WbfsClient = NonNullable<ApplicationClient['reviewDiscWbfs']>;
type WbfsReview = NonNullable<Awaited<ReturnType<WbfsClient>>>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The WBFS story needs a scanned image.');
const fileName = 'River  Archive.WBFS';
const firstFile = {
  ...original,
  extension: 'WBFS',
  fileName,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
};
const fixture = createFixtureClient(
  'wbfs-image-review',
  { ...library, entries: [firstFile] },
  true,
);
const firstPart = 'River  Archive.WBF1';
const secondPart = 'River  Archive.WBF2';
const thirdPart = 'River  Archive.WBF3';
const changed = 'The WBFS first file changed. Rescan its folder and review it again.';
const review = fn<WbfsClient>();
const saved: WbfsReview = {
  declaredBytes: '4194304',
  contiguousBytes: '3145728',
  extent: 'shorter_than_declared',
  continuations: [
    {
      relativePath: firstPart,
      reference: { state: 'recorded_present', copyId: 'first-part', sha256: 'a'.repeat(64) },
    },
    {
      relativePath: secondPart,
      reference: { state: 'recorded_present', copyId: 'second-part', sha256: 'b'.repeat(64) },
    },
    { relativePath: thirdPart, reference: { state: 'unindexed' } },
  ],
  continuationVerificationRequested: false,
};

export const ReviewsAndVerifiesASelectedSplitImage: Story = {
  args: { client: { ...fixture, reviewDiscWbfs: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce(saved)
      .mockResolvedValueOnce({
        ...saved,
        contiguousBytes: '1048576',
        continuationVerificationRequested: true,
        continuations: saved.continuations.slice(0, 2).map((part) => ({
          ...part,
          verification: part.relativePath === firstPart ? 'changed' : 'verified',
        })),
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for River Archive.WBFS' }),
    );
    await expect(review).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('button', { name: 'Review WBFS image' }));
    await expect(await canvas.findByText('Contiguous indexed length')).toBeVisible();
    await expect(canvas.getByText(4194304n.toLocaleString() + ' bytes')).toBeVisible();
    await expect(
      canvas.getByText('The contiguous files are shorter than the declared length.'),
    ).toBeVisible();
    const rows = canvas.getByRole('list', { name: 'Continuation files' }).querySelectorAll('li');
    await expect([...rows].map((row) => row.querySelector('p')?.textContent)).toEqual([
      firstPart,
      secondPart,
      thirdPart,
    ]);
    await expect(rows[0]?.querySelector('p')).toHaveStyle({ whiteSpace: 'pre-wrap' });
    await expect(review).toHaveBeenLastCalledWith(firstFile.id, firstFile.sha256);
    const verify = canvas.getByRole('button', { name: 'Verify continuation files' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Contiguous verified length')).toBeVisible();
    await expect(canvas.getByText('File bytes changed since the last scan.')).toBeVisible();
    await expect(canvas.getByText('File bytes match the last scan.')).toBeVisible();
    await expect(
      canvas.getByRole('list', { name: 'Continuation files' }).querySelectorAll('li'),
    ).toHaveLength(2);
    await expect(review).toHaveBeenLastCalledWith(firstFile.id, firstFile.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(
      canvas.queryByRole('list', { name: 'Continuation files' }),
    ).not.toBeInTheDocument();
    await expect(verify).toHaveFocus();
  },
};
