import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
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
if (!original) throw new Error('The PlayStation PBP story needs a scanned file.');
const packageFile = {
  ...original,
  extension: 'pbp',
  fileName: 'Disc Set.PBP',
  relativePath: 'Disc Set.PBP',
  path: '/example/Games/Disc Set.PBP',
};
const fixture = createFixtureClient(
  'playstation-pbp',
  { ...library, entries: [packageFile] },
  true,
);
const review = fn<NonNullable<ApplicationClient['reviewDiscPbp']>>();

export const ReviewsDeclaredDiscsAndClearsStaleResults: Story = {
  args: { client: { ...fixture, reviewDiscPbp: review } },
  beforeEach: () => {
    review.mockReset();
    review
      .mockResolvedValueOnce({ discHeaderOffsets: ['8192', '12288'] })
      .mockRejectedValueOnce(
        new ApplicationError({ code: 'library_changed', message: 'The inventory changed.' }),
      );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Disc Set.PBP' }),
    );
    await expect(review).not.toHaveBeenCalled();
    const panel = within(canvas.getByRole('region', { name: 'PlayStation PBP' }));
    const action = panel.getByRole('button', { name: 'Review PlayStation disc layout' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByText('2 declared discs in the verified file.')).toBeVisible();
    const discs = within(panel.getByRole('list', { name: 'PlayStation disc order' })).getAllByRole(
      'listitem',
    );
    await expect(discs.map((disc) => disc.querySelector('strong')?.textContent)).toEqual([
      'Disc 1',
      'Disc 2',
    ]);
    await expect(discs[1]).toHaveTextContent(`Header offset ${(12288).toLocaleString()} bytes`);
    await expect(review).toHaveBeenCalledWith(packageFile.id, packageFile.sha256);
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await panel.findByText('The PBP changed. Rescan its folder and review the file again.'),
    ).toBeVisible();
    await expect(panel.queryByRole('list', { name: 'PlayStation disc order' })).toBeNull();
  },
};
