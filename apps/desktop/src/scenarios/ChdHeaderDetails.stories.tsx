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
if (!original) throw new Error('The CHD story needs a scanned file.');
const child = {
  ...original,
  extension: 'chd',
  fileName: 'Dream Child.CHD',
  relativePath: 'Dream Child.CHD',
  path: '/example/Games/Dream Child.CHD',
};
const fixture = createFixtureClient('disc-chd-header', { ...library, entries: [child] }, true);
const review = fn<NonNullable<ApplicationClient['reviewDiscChd']>>();
const parentSha1 = '4a'.repeat(20);
const changed = 'The CHD changed. Rescan its folder and review the file again.';

export const ShowsDeclaredParentAndExactLogicalSize: Story = {
  args: { client: { ...fixture, reviewDiscChd: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({
        version: 5,
        logicalBytes: '9007199254740993',
        hunkBytes: 18816,
        unitBytes: 2352,
        compression: ['cdlz', 'cdfl'],
        sha1: '3b'.repeat(20),
        dataSha1: '2c'.repeat(20),
        parentSha1,
      })
      .mockRejectedValueOnce(new Error(changed));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Dream Child.CHD' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const header = within(canvas.getByRole('region', { name: 'CHD header' }));
    const action = header.getByRole('button', { name: 'Review CHD header' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await header.findByText('CHD v5 header from the verified file.')).toBeVisible();
    await expect(header.getByText('Required parent SHA-1')).toBeVisible();
    await expect(header.getByText(parentSha1)).toBeVisible();
    await expect(header.getByText('cdlz, cdfl')).toBeVisible();
    await expect(header.getByText(`${9007199254740993n.toLocaleString()} bytes`)).toBeVisible();
    await expect(review).toHaveBeenCalledWith(child.id, child.sha256);
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await header.findByText(changed)).toBeVisible();
    await expect(header.queryByText(parentSha1)).not.toBeInTheDocument();
    await expect(action).toHaveFocus();
  },
};

export const AndroidDoesNotReviewNativeChdHeaders: Story = {
  args: {
    client: {
      ...fixture,
      id: 'disc-chd-header-android',
      environment: 'native',
      reviewDiscChd: review,
      readCapabilities: async () => ({
        ...(await fixture.readCapabilities()),
        androidLibrary: true,
      }),
    },
  },
  beforeEach: () => {
    review.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Dream Child.CHD' }),
    );
    await expect(canvas.getByRole('heading', { name: 'File details' })).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Review CHD header' }),
    ).not.toBeInTheDocument();
    await expect(review).not.toHaveBeenCalled();
  },
};
