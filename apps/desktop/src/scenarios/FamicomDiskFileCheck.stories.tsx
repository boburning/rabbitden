import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { FAMICOM_DISK_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Famicom Disk System story needs a scanned file.');
const disk = {
  ...original,
  extension: 'fds',
  fileName: 'Harbor Disk.FDS',
  relativePath: 'Harbor Disk.FDS',
  path: '/example/Games/Harbor Disk.FDS',
};
const fixture = createFixtureClient('famicom-disk-check', { ...library, entries: [disk] }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'rejected_image' } },
}));
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
let releaseCapabilities: () => void;
const client: ApplicationClient = {
  ...fixture,
  environment: 'native',
  readCapabilities: async () => {
    await new Promise<void>((resolve) => {
      releaseCapabilities = resolve;
    });
    return {
      ...(await fixture.readCapabilities()),
      localInventory: true,
      raIdentification: true,
    };
  },
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

export const ChecksTheDiskAfterDesktopAccessIsKnown: Story = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Harbor Disk.FDS' }),
    );
    await expect(await canvas.findByText('Opening file check…')).toBeVisible();
    await expect(read).not.toHaveBeenCalled();
    releaseCapabilities();
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText(
        'Couldn’t read a complete Famicom Disk System disk image from this file.',
      ),
    ).toBeVisible();
    await expect(read).toHaveBeenCalledWith(disk.id, FAMICOM_DISK_SYSTEM_ID);
    await expect(check).toHaveBeenCalledWith(disk.id, FAMICOM_DISK_SYSTEM_ID);
    await expect(action).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: /^(Play|Open prepared|Save separate|Locate file)/ }),
    ).not.toBeInTheDocument();
  },
};
