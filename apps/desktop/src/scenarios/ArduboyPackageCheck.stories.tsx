import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ARDUBOY_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The Arduboy story needs scanned packages.');
const media = (
  [
    [
      'Wrapped.ARDUBOY',
      'Choose a native .arduboy package with a root info.json manifest and one program.',
      'unsupportedLayout',
    ],
    [
      'Incomplete.arduboy',
      'The Arduboy package is missing a file listed in its manifest.',
      'noMatchingMember',
    ],
    [
      'Undeclared.arduboy',
      'The Arduboy package has duplicate names or undeclared program or flash files.',
      'ambiguousMembers',
    ],
  ] as const
).map(([fileName, message, reason]) => ({
  ...original,
  id: fileName,
  fileName,
  extension: 'arduboy',
  relativePath: fileName,
  path: '/example/Games/' + fileName,
  message,
  reason,
}));
const fixture = createFixtureClient('arduboy-package-check', { ...library, entries: media }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: {
    copyId,
    systemId,
    result: {
      state: 'archive_rejected',
      reason: { kind: media.find((file) => file.id === copyId)?.reason ?? 'unsupportedLayout' },
    },
  },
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

export const ChecksTheNativeArduboyPackage: StoryObj<typeof meta> = {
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
        await canvas.findByText('Check this Arduboy package against saved RetroAchievements data.'),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText(file.message)).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(file.id, ARDUBOY_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(file.id, ARDUBOY_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};
