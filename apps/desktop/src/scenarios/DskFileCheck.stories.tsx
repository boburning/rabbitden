import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { AMSTRAD_CPC_SYSTEM_ID, APPLE_II_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The DSK story needs a scanned file.');
const disk = {
  ...original,
  extension: 'DSK',
  fileName: 'Harbor.DSK',
  relativePath: 'Harbor.DSK',
  path: '/example/Games/Harbor.DSK',
};
const fixture = createFixtureClient('dsk-system-check', { ...library, entries: [disk] }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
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

export const RequiresAnExplicitDiskSystem: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor.DSK' }),
    );
    const system = await canvas.findByRole('combobox', { name: 'Disk system' });
    await expect(system).toHaveValue('');
    await expect(canvas.queryByRole('button', { name: 'Check file' })).toBeNull();
    await expect(read).not.toHaveBeenCalled();
    await userEvent.selectOptions(system, String(AMSTRAD_CPC_SYSTEM_ID));
    const firstCheck = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(firstCheck).not.toHaveAttribute('aria-disabled', 'true'));
    firstCheck.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Choose a disk image for Amstrad CPC/)).toBeVisible();
    await expect(read).toHaveBeenLastCalledWith(disk.id, AMSTRAD_CPC_SYSTEM_ID);
    await expect(check).toHaveBeenLastCalledWith(disk.id, AMSTRAD_CPC_SYSTEM_ID);
    await expect(firstCheck).toHaveFocus();
    await userEvent.selectOptions(system, String(APPLE_II_SYSTEM_ID));
    await expect(canvas.queryByText(/Choose a disk image for Amstrad CPC/)).toBeNull();
    const secondCheck = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(secondCheck).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(secondCheck);
    await expect(await canvas.findByText(/Choose a disk image for Apple II/)).toBeVisible();
    await expect(read).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
    await expect(check).toHaveBeenLastCalledWith(disk.id, APPLE_II_SYSTEM_ID);
  },
};
