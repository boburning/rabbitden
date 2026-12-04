import type { Meta, StoryObj } from '@storybook/react-vite';
import { onlineManager } from '@tanstack/react-query';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const base = createFixtureClient('scenario-android-library', emptyLibrary);
const rootId = 'fixture-android-folder';
let retained = false;
const pickFolder = fn(async () => {
  retained = true;
  return rootId;
});
const client = {
  ...base,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await base.readCapabilities()),
    localInventory: false,
    androidLibrary: true,
  }),
  androidInventory: {
    folders: async () => [
      {
        id: rootId,
        displayName: 'Games',
        completedAt: '2026-12-04T12:00:00Z',
      },
    ],
    folderAccess: async () => retained,
    files: async (_rootId: string, cursor: string | null) =>
      cursor
        ? {
            files: [{ documentId: [66], displayName: 'Weekend Game.nes', declaredSize: null }],
            nextCursor: null,
          }
        : {
            files: [{ documentId: [65], displayName: 'Evening Game.nes', declaredSize: '16384' }],
            nextCursor: 'next',
          },
    pickFolder,
  },
} satisfies ApplicationClient;

export const BrowseSavedFilesAndReconnect: Story = {
  args: { client },
  beforeEach: () => {
    retained = false;
    pickFolder.mockClear();
    const online = onlineManager.isOnline();
    onlineManager.setOnline(false);
    return () => onlineManager.setOnline(online);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(await canvas.findByText(/Folder access unavailable/)).toBeVisible();
    canvas.getByRole('button', { name: 'Show more files' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Weekend Game.nes')).toBeVisible();
    canvas.getByRole('button', { name: 'Add folder' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Folder ready.')).toBeVisible();
    await expect(canvas.queryByText(/Folder access unavailable/)).not.toBeInTheDocument();
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveValue(rootId);
    await expect(pickFolder).toHaveBeenCalledTimes(1);
  },
};
