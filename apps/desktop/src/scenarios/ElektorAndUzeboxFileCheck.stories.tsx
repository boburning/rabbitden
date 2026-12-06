import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ELEKTOR_SYSTEM_ID, UZEBOX_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The story needs scanned Elektor and Uzebox files.');
const media = (
  [
    ['Program.TVC', 'tvc', ELEKTOR_SYSTEM_ID, 'Elektor TV Games Computer program'],
    ['Game.UZE', 'uze', UZEBOX_SYSTEM_ID, 'Uzebox package'],
  ] as const
).map(([fileName, extension, systemId, label]) => ({
  ...original,
  id: fileName,
  fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
  systemId,
  label,
}));
const fixture = createFixtureClient(
  'elektor-and-uzebox-check',
  { ...library, entries: media },
  true,
);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'rejected_image' } },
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

export const ChecksTheSelectedElektorOrUzeboxFile: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const file of media) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${file.fileName}` }),
      );
      await expect(
        await canvas.findByText(`Check this ${file.label} against saved RetroAchievements data.`),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText(`Couldn’t read a complete ${file.label} from this file.`),
      ).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(file.id, file.systemId);
      await expect(check).toHaveBeenLastCalledWith(file.id, file.systemId);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
