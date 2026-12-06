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
type ReviewClient = NonNullable<ApplicationClient['reviewDiscUsbExtreme']>;
type Review = NonNullable<Awaited<ReturnType<ReviewClient>>>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The USBExtreme story needs a scanned configuration.');
const config = {
  ...original,
  extension: 'CFG',
  fileName: 'UL.CFG',
  path: '/example/Games/Étage  Deux/UL.CFG',
  relativePath: 'Étage  Deux/UL.CFG',
};
const fixture = createFixtureClient('usb-extreme-review', { ...library, entries: [config] }, true);
const review = fn<ReviewClient>();
const changed = 'The USBExtreme configuration changed. Rescan its folder and review it again.';
const inventory: Review = {
  copyId: config.id,
  sha256: config.sha256,
  entries: [
    {
      number: 1,
      state: 'disc',
      title: 'First  Volume',
      startup: 'SLUS_123.45',
      media: 'dvd',
      partCount: 2,
    },
    { number: 2, state: 'invalid_record' },
    {
      number: 3,
      state: 'disc',
      title: 'Second Volume',
      startup: 'SLUS_123.45',
      media: 'cd',
      partCount: 1,
    },
  ],
};
const firstParts = [
  {
    number: 0,
    relativePath: 'Étage  Deux/ul.D7D24BB4.SLUS_123.45.00',
    reference: { state: 'recorded_present', copyId: 'part-00', sha256: 'a'.repeat(64) },
  },
  {
    number: 1,
    relativePath: 'Étage  Deux/ul.D7D24BB4.SLUS_123.45.01',
    reference: { state: 'recorded_present', copyId: 'part-01', sha256: 'b'.repeat(64) },
  },
] as const;

export const ReviewsOneEntryAndClearsStaleResults: Story = {
  args: { client: { ...fixture, reviewDiscUsbExtreme: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce(inventory)
      .mockResolvedValueOnce({ ...inventory, selected: { entryNumber: 1, parts: [...firstParts] } })
      .mockResolvedValueOnce({
        ...inventory,
        selected: {
          entryNumber: 1,
          parts: firstParts.map((part) => ({
            ...part,
            verification: part.number === 0 ? 'changed' : 'unavailable',
          })),
        },
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'View details for UL.CFG' }));
    await expect(review).not.toHaveBeenCalled();
    const configReview = canvas.getByRole('button', { name: 'Review USBExtreme configuration' });
    await userEvent.click(configReview);
    const entries = await canvas.findByRole('list', { name: 'USBExtreme entry order' });
    await expect([...entries.children].map((row) => row.getAttribute('value'))).toEqual([
      '1',
      '2',
      '3',
    ]);
    await expect(canvas.getByText('Invalid configuration entry.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(config.id, config.sha256);
    await expect(canvas.queryByRole('button', { name: 'Verify split files' })).toBeNull();
    const first = canvas.getByRole('button', { name: 'Review entry 1, First Volume' });
    first.focus();
    await userEvent.keyboard('{Enter}');
    const parts = await canvas.findByRole('list', { name: 'Split files' });
    await expect([...parts.children].map((row) => row.querySelector('p')?.textContent)).toEqual(
      firstParts.map((part) => part.relativePath),
    );
    await expect(review).toHaveBeenLastCalledWith(config.id, config.sha256, 1, false);
    await userEvent.tab();
    const verify = canvas.getByRole('button', { name: 'Verify split files' });
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('File bytes changed since the last scan.')).toBeVisible();
    await expect(canvas.getByText('File bytes could not be read.')).toBeVisible();
    await expect(review).toHaveBeenLastCalledWith(config.id, config.sha256, 1, true);
    await expect(verify).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(changed)).toBeVisible();
    await expect(canvas.queryByRole('list', { name: 'USBExtreme entry order' })).toBeNull();
    await expect(configReview).toHaveFocus();
  },
};
