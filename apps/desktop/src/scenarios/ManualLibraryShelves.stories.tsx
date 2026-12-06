import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario } from './library-scenarios';

type Shelves = NonNullable<ApplicationClient['manualShelves']>;

const featured = { shelfId: '1'.repeat(32), name: 'Weekend shelf' };
const empty = { shelfId: '2'.repeat(32), name: 'Empty shelf' };
const archived = '3'.repeat(32);
const exactCursor = '9007199254740993';
const list = fn<Shelves['list']>(async (after) =>
  after
    ? { shelves: [empty], nextAfterShelfId: null }
    : { shelves: [featured], nextAfterShelfId: featured.shelfId },
);
const games = fn<Shelves['games']>(async (id, after) => {
  if (id === archived) {
    throw new ApplicationError({
      code: 'invalid_ra_library_shelf',
      message: 'This shelf could not be found in the selected workspace',
    });
  }
  if (id === empty.shelfId) return { shelf: empty, games: [], nextAfterPosition: null };
  return after === exactCursor
    ? {
        shelf: featured,
        games: [{ gameId: 228, title: 'Earlier game ID', inLibrary: true }],
        nextAfterPosition: null,
      }
    : {
        shelf: featured,
        games: [{ gameId: 9172, title: 'Retained shelf entry', inLibrary: false }],
        nextAfterPosition: exactCursor,
      };
});
const fixture = createFixtureClient('manual-shelves', emptyLibrary);
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({ ...(await fixture.readCapabilities()), localInventory: true }),
  manualShelves: { list, games, restore: async () => false },
};

let history = createMemoryHistory({ initialEntries: ['/library'] });

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', client, initialEntry: '/library' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const BrowseManualShelfAndReturnToItsPage: Story = {
  beforeEach: () => {
    history = createMemoryHistory({ initialEntries: ['/library'] });
    list.mockClear();
    games.mockClear();
    games.mockRejectedValueOnce(new Error('Shelf read interrupted.'));
  },
  render: (args) => <ApplicationScenario {...args} history={history} />,
  play: async ({ canvas, userEvent }) => {
    const toggle = await canvas.findByRole('button', { name: 'Manual shelves' });
    await expect(list).not.toHaveBeenCalled();
    await userEvent.click(toggle);
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Shelf read interrupted.');
    await expect(canvas.queryByText('This shelf has no games.')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Retry shelf' }));
    let shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await expect(shelf.getByRole('heading', { name: featured.name })).toHaveFocus();
    await expect(shelf.getByText('Removed from Library')).toBeVisible();
    await expect(shelf.getByRole('link', { name: 'Retained shelf entry' })).toHaveAttribute(
      'href',
      '/game/9172',
    );
    const next = shelf.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    const game = await shelf.findByRole('link', { name: 'Earlier game ID' });
    await expect(next).toHaveFocus();
    await expect(games).toHaveBeenLastCalledWith(featured.shelfId, exactCursor);
    await expect(game).toHaveAttribute('href', '/game/228');
    await userEvent.click(game);
    await waitFor(() => expect(history.location.pathname).toBe('/game/228'));
    history.back();
    shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await waitFor(async () =>
      expect(shelf.getByRole('link', { name: 'Earlier game ID' })).toHaveFocus(),
    );
    await userEvent.click(shelf.getByRole('button', { name: 'Previous page' }));
    await expect(await shelf.findByRole('link', { name: 'Retained shelf entry' })).toBeVisible();

    await userEvent.click(shelf.getByRole('button', { name: 'All shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await userEvent.click(await canvas.findByRole('button', { name: empty.name }));
    await expect(await canvas.findByText('This shelf has no games.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByRole('button', { name: empty.name })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByRole('button', { name: featured.name })).toBeVisible();
  },
};

export const RecoverFromAnUnavailableShelf: Story = {
  args: { initialEntry: `/library?manualShelf="${archived}"` },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'This active shelf is unavailable.',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByRole('button', { name: featured.name })).toBeVisible();
  },
};

export const KeepInventoryAndShelfPagingIndependent: Story = {
  args: {
    client: {
      ...createPagedLibraryScenario(),
      manualShelves: { list, games, restore: async () => false },
    },
  },
  play: async ({ canvas, userEvent }) => {
    const inventory = within(await canvas.findByRole('navigation', { name: 'Library pages' }));
    await userEvent.click(inventory.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Manual shelves' }));
    await expect(inventory.getByRole('button', { name: 'Previous page' })).toBeEnabled();
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await userEvent.click(await shelf.findByRole('button', { name: 'Next page' }));
    await expect(await shelf.findByRole('link', { name: 'Earlier game ID' })).toBeVisible();

    await userEvent.click(inventory.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 101.bin')).toBeVisible();
    await expect(shelf.getByRole('button', { name: 'Previous page' })).toBeEnabled();
    await userEvent.type(
      canvas.getByRole('searchbox', { name: 'Search files' }),
      'nothing matches',
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Clear filters' }));
    await expect(await canvas.findByText('Synthetic file 001.bin')).toBeVisible();
    await expect(shelf.getByRole('link', { name: 'Earlier game ID' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Previous page' }));
    await expect(await shelf.findByRole('link', { name: 'Retained shelf entry' })).toBeVisible();
  },
};

const archivedShelf = { shelfId: archived, name: 'Archived weekend' };
const otherArchivedShelf = { shelfId: '4'.repeat(32), name: 'Another archive' };
const restoredGame = { gameId: 228, title: 'Retained game', inLibrary: false };
let shelfArchived = true;
let delayArchiveRefresh = false;
let rejectArchiveRefresh: ((error: Error) => void) | undefined;
const restoreArchive = fn<Shelves['restore']>(async () => {
  shelfArchived = false;
  return true;
});
const archiveClient: ApplicationClient = {
  ...client,
  manualShelves: {
    list: async (_after, browseArchived) => {
      if (browseArchived && !shelfArchived && delayArchiveRefresh) {
        delayArchiveRefresh = false;
        return new Promise((_resolve, reject) => {
          rejectArchiveRefresh = reject;
        });
      }
      return {
        shelves: [
          ...(browseArchived === shelfArchived ? [archivedShelf] : []),
          ...(browseArchived ? [otherArchivedShelf] : []),
        ],
        nextAfterShelfId: null,
      };
    },
    games: async () => ({
      shelf: archivedShelf,
      games: [restoredGame],
      nextAfterPosition: null,
    }),
    restore: restoreArchive,
  },
};

export const RestoreAnArchivedManualShelf: Story = {
  args: { client: archiveClient },
  beforeEach: () => {
    shelfArchived = true;
    delayArchiveRefresh = true;
    rejectArchiveRefresh = undefined;
    restoreArchive.mockReset();
    restoreArchive.mockRejectedValueOnce(
      new Error('The workspace could not be updated. Try again.'),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await expect(await canvas.findByText('No saved manual shelves.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Archived shelves' }));
    const archive = within(await canvas.findByRole('region', { name: 'Archived shelves' }));
    const restore = await archive.findByRole('button', { name: 'Restore Archived weekend' });
    await expect(restoreArchive).not.toHaveBeenCalled();
    restore.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await archive.findByRole('alert')).toHaveTextContent(
      'The workspace could not be updated.',
    );
    await expect(restore).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await archive.findByText('Shelf restored.')).toBeVisible();
    await expect(archive.getByRole('heading', { name: 'Archived shelves' })).toHaveFocus();
    await expect(archive.queryByRole('button', { name: 'Restore Archived weekend' })).toBeNull();
    await expect(archive.getByRole('button', { name: 'Restore Another archive' })).toBeVisible();
    await waitFor(() => expect(rejectArchiveRefresh).toBeDefined());
    rejectArchiveRefresh?.(new Error('The archive read was interrupted.'));
    await expect(await archive.findByRole('alert')).toHaveTextContent(
      'The archive read was interrupted.',
    );
    await expect(archive.getByRole('button', { name: 'Restore Another archive' })).toBeVisible();
    await expect(archive.getByText('Shelf restored.')).toBeVisible();
    await userEvent.click(archive.getByRole('button', { name: 'Retry shelves' }));
    await waitFor(() => expect(archive.queryByRole('alert')).toBeNull());
    await expect(restoreArchive.mock.lastCall?.[0]).toBe(archived);
    await userEvent.click(archive.getByRole('button', { name: 'Open restored shelf' }));
    const shelf = within(await canvas.findByRole('region', { name: archivedShelf.name }));
    await expect(await shelf.findByRole('link', { name: restoredGame.title })).toHaveAttribute(
      'href',
      '/game/228',
    );
    await expect(shelf.getByText('Removed from Library')).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByRole('button', { name: archivedShelf.name })).toBeVisible();
  },
};
