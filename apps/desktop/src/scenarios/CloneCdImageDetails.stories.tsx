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
if (!original) throw new Error('The CloneCD story needs a scanned control file.');
const descriptor = {
  ...original,
  extension: 'ccd',
  fileName: 'Orchard Disc.CCD',
  relativePath: 'Orchard Disc.CCD',
  path: '/example/Games/Orchard Disc.CCD',
};
const fixture = createFixtureClient(
  'clonecd-image-review',
  { ...library, entries: [descriptor] },
  true,
);
type CcdClient = NonNullable<ApplicationClient['reviewDiscCcd']>;
const review = fn<CcdClient>();
const changed = 'The CCD file changed. Rescan its folder and review the file again.';
const saved = {
  copyId: descriptor.id,
  sha256: descriptor.sha256,
  version: 3,
  data: {
    expectedPath: 'Orchard Disc.img',
    files: [
      {
        relativePath: 'Orchard Disc.IMG',
        reference: { state: 'recorded_present', copyId: 'disc-data', sha256: 'a'.repeat(64) },
      },
    ],
  },
  subchannel: { expectedPath: 'Orchard Disc.sub', files: [] },
} satisfies NonNullable<Awaited<ReturnType<CcdClient>>>;

export const ReviewsCloneCdFilesAndRejectsAStaleControlFile: Story = {
  args: { client: { ...fixture, reviewDiscCcd: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce(saved)
      .mockResolvedValueOnce({
        ...saved,
        data: {
          ...saved.data,
          files: saved.data.files.map((file) => ({ ...file, verification: 'changed' })),
        },
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Disc.CCD' }),
    );
    await expect(review).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('button', { name: 'Review CloneCD file' }));
    await expect(await canvas.findByText('CloneCD version 3.')).toBeVisible();
    await expect(canvas.getByText('Orchard Disc.IMG')).toBeVisible();
    await expect(canvas.getByText('Present at last scan.')).toBeVisible();
    await expect(canvas.getByText('Orchard Disc.sub')).toBeVisible();
    await expect(canvas.getByText('No matching file in the saved inventory.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256);

    const verify = canvas.getByRole('button', { name: 'Verify image files' });
    verify.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('File bytes changed since the last scan.')).toBeVisible();
    await expect(canvas.getByText('Present at last scan.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(descriptor.id, descriptor.sha256, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'Disc data' })).not.toBeInTheDocument();
    await expect(verify).toHaveFocus();
  },
};
