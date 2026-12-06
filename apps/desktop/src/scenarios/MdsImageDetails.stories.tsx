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
if (!original) throw new Error('The MDS story needs a scanned descriptor.');
const descriptor = {
  ...original,
  extension: 'mds',
  fileName: 'Orchard Disc.MDS',
  relativePath: 'Orchard Disc.MDS',
  path: '/example/Games/Orchard Disc.MDS',
};
const fixture = createFixtureClient(
  'mds-image-review',
  { ...library, entries: [descriptor] },
  true,
);
type MdsClient = NonNullable<ApplicationClient['reviewDiscMds']>;
const review = fn<MdsClient>();
const changed = 'The MDS file changed. Rescan its folder and review the file again.';
const declaredName = 'Media\\Étoile  Disc.mdf';
const relativePath = 'Media/Étoile  Disc.mdf';
const saved = {
  copyId: descriptor.id,
  sha256: descriptor.sha256,
  version: [1, 5],
  declaredName,
  files: [
    {
      relativePath,
      reference: { state: 'recorded_present', copyId: 'disc-data', sha256: 'a'.repeat(64) },
    },
  ],
} satisfies NonNullable<Awaited<ReturnType<MdsClient>>>;

export const ReviewsTheDeclaredMdfAndRejectsAChangedDescriptor: Story = {
  args: { client: { ...fixture, reviewDiscMds: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce(saved)
      .mockResolvedValueOnce({
        ...saved,
        files: saved.files.map((file) => ({ ...file, verification: 'changed' })),
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disc.MDS' }),
    );
    await expect(review).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('button', { name: 'Review MDS file' }));
    await expect(await canvas.findByText('MDS version 1.5.')).toBeVisible();
    for (const path of [declaredName, relativePath]) {
      const text = canvas.getByText((_, element) => element?.textContent === path);
      await expect(text).toBeVisible();
      await expect(text).toHaveStyle({ whiteSpace: 'pre-wrap' });
    }
    await expect(canvas.getByText('Present at last scan.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256);

    const verify = canvas.getByRole('button', { name: 'Verify data file' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('File bytes changed since the last scan.')).toBeVisible();
    await expect(canvas.getByText('Present at last scan.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(
      canvas.queryByText((_, element) => element?.textContent === relativePath),
    ).not.toBeInTheDocument();
    await expect(verify).toHaveFocus();
  },
};
