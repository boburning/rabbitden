import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { APPLE_II_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Apple II story needs a scanned disk.');
const disks = (
  [
    ['ProDOS.PO', 'PO'],
    ['Container.2MG', '2MG'],
    ['Alternate.2IMG', '2IMG'],
  ] as const
).map(([fileName, extension]) => ({
  ...original,
  id: fileName,
  fileName: fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
}));
const fixture = createFixtureClient('apple-disk-check', { ...library, entries: disks }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'copy_changed' } },
}));
const client = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
} satisfies ApplicationClient;

export const RoutesProDosAnd2ImgToAnAppleIiCheck: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const disk of disks) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${disk.fileName}` }),
      );
      await expect(canvas.queryByRole('combobox', { name: 'Disk system' })).toBeNull();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText('File changed. Rescan its folder before checking again.'),
      ).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
