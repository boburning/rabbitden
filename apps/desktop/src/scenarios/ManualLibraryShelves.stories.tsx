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
const rejectAdd: Shelves['addGame'] = async () => {
  throw new Error('Adding games is unavailable in this scenario.');
};
const rejectRemove: Shelves['removeGame'] = async () => {
  throw new Error('Removing games is unavailable in this scenario.');
};
const rejectUndo: Shelves['undoRemoveGame'] = async () => {
  throw new Error('Undoing removal is unavailable in this scenario.');
};
const rejectMove: Shelves['moveGame'] = async () => {
  throw new Error('Moving games is unavailable in this scenario.');
};
const rejectRename: Shelves['rename'] = async () => {
  throw new Error('Renaming shelves is unavailable in this scenario.');
};
const rejectCreate: Shelves['create'] = async () => {
  throw new Error('Shelf creation is unavailable in this scenario.');
};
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
  manualShelves: {
    notes: null,
    addGame: rejectAdd,
    removeGame: rejectRemove,
    undoRemoveGame: rejectUndo,
    moveGame: rejectMove,
    create: rejectCreate,
    list,
    games,
    restore: async () => false,
    archive: async () => false,
    rename: rejectRename,
    checklistSource: async () => null,
  },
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
      manualShelves: {
        notes: null,
        addGame: rejectAdd,
        removeGame: rejectRemove,
        undoRemoveGame: rejectUndo,
        moveGame: rejectMove,
        create: rejectCreate,
        list,
        games,
        restore: async () => false,
        archive: async () => false,
        rename: rejectRename,
        checklistSource: async () => null,
      },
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
    notes: null,
    addGame: rejectAdd,
    removeGame: rejectRemove,
    undoRemoveGame: rejectUndo,
    moveGame: rejectMove,
    create: rejectCreate,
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
    archive: async () => false,
    rename: rejectRename,
    checklistSource: async () => null,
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

let activeShelfMovedToArchive = false;
const archiveActiveShelf = fn<Shelves['archive']>(async () => {
  activeShelfMovedToArchive = true;
  return true;
});
const restoreActiveShelf = fn<Shelves['restore']>(async () => {
  activeShelfMovedToArchive = false;
  return true;
});
const activeShelfService: Shelves = {
  notes: null,
  addGame: rejectAdd,
  removeGame: rejectRemove,
  undoRemoveGame: rejectUndo,
  moveGame: rejectMove,
  create: rejectCreate,
  list: async (_after, archivedView) => ({
    shelves: archivedView === activeShelfMovedToArchive ? [featured] : [],
    nextAfterShelfId: null,
  }),
  games: async () => ({
    shelf: featured,
    // Keep the previous read visible even after the change reports success.
    games: [{ gameId: 228, title: 'Previously saved game', inLibrary: true }],
    nextAfterPosition: null,
  }),
  archive: archiveActiveShelf,
  rename: rejectRename,
  checklistSource: async () => null,
  restore: restoreActiveShelf,
};
const activeShelfClient: ApplicationClient = {
  ...client,
  manualShelves: activeShelfService,
};

const decimalShelf = { shelfId: '9'.repeat(32), name: 'Exact link shelf' };
const exponentShapedShelfId = '10000000000000000000000000e00001';
const afterExactPage = '9007199254740995';
const deepLinkedGames = fn<Shelves['games']>(async (shelfId, after) => ({
  shelf: { ...decimalShelf, shelfId },
  games: [
    {
      gameId: 228,
      title:
        after === exactCursor
          ? 'Exact cursor page'
          : after === afterExactPage
            ? 'Next cursor page'
            : 'First game page',
      inLibrary: true,
    },
  ],
  nextAfterPosition: after === exactCursor ? afterExactPage : null,
}));
const deepLinkedList = fn<Shelves['list']>(async () => ({
  shelves: [decimalShelf],
  nextAfterShelfId: null,
}));
const linkedShelfClient: ApplicationClient = {
  ...client,
  manualShelves: { ...activeShelfService, games: deepLinkedGames, list: deepLinkedList },
};

export const OpensAnUnquotedShelfLinkAtItsExactPage: Story = {
  args: {
    initialEntry: `/library?manualShelf=${decimalShelf.shelfId}&shelfGamesAfter=${exactCursor}&shelfListAfter=${exponentShapedShelfId}`,
    client: linkedShelfClient,
  },
  beforeEach: () => {
    deepLinkedGames.mockClear();
    deepLinkedList.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: decimalShelf.name }));
    await expect(shelf.getByRole('link', { name: 'Exact cursor page' })).toBeVisible();
    await expect(deepLinkedGames).toHaveBeenLastCalledWith(decimalShelf.shelfId, exactCursor);
    await userEvent.click(shelf.getByRole('button', { name: 'Next page' }));
    await expect(await shelf.findByRole('link', { name: 'Next cursor page' })).toBeVisible();
    await expect(deepLinkedGames).toHaveBeenLastCalledWith(decimalShelf.shelfId, afterExactPage);
    await userEvent.click(shelf.getByRole('button', { name: 'Previous page' }));
    await expect(await shelf.findByRole('link', { name: 'Exact cursor page' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByRole('button', { name: decimalShelf.name })).toBeVisible();
    await expect(deepLinkedList).toHaveBeenLastCalledWith(exponentShapedShelfId, false);
  },
};

export const DropsACursorOutsideTheShelfStorageRange: Story = {
  args: {
    initialEntry: `/library?manualShelf=${exponentShapedShelfId}&shelfGamesAfter=9223372036854775808`,
    client: linkedShelfClient,
  },
  beforeEach: () => {
    deepLinkedGames.mockClear();
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole('link', { name: 'First game page' })).toBeVisible();
    await expect(deepLinkedGames).toHaveBeenLastCalledWith(exponentShapedShelfId, null);
  },
};

export const ArchiveAndReopenAManualShelf: Story = {
  args: { client: activeShelfClient },
  beforeEach: () => {
    activeShelfMovedToArchive = false;
    archiveActiveShelf.mockReset();
    restoreActiveShelf.mockClear();
    archiveActiveShelf.mockRejectedValueOnce(new Error('Could not archive the shelf. Try again.'));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    let shelf = within(await canvas.findByRole('region', { name: featured.name }));
    const archive = shelf.getByRole('button', { name: 'Archive shelf' });
    await expect(archiveActiveShelf).not.toHaveBeenCalled();
    await userEvent.click(archive);
    await expect(await shelf.findByRole('alert')).toHaveTextContent('Could not archive the shelf.');
    await expect(archive).toHaveFocus();
    const game = shelf.getByRole('link', { name: 'Previously saved game' });
    await expect(game).toBeVisible();
    let finishArchive: (() => void) | undefined;
    archiveActiveShelf.mockImplementationOnce(
      async () =>
        new Promise((resolve) => {
          finishArchive = () => {
            activeShelfMovedToArchive = true;
            resolve(true);
          };
        }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(await shelf.findByRole('button', { name: 'Archiving shelf…' })).toBeVisible();
    game.focus();
    await expect(game).toHaveFocus();
    finishArchive?.();
    await expect(await shelf.findByText('Shelf archived.')).toBeVisible();
    await expect(shelf.getByRole('heading', { name: featured.name })).toHaveFocus();
    await expect(shelf.queryByRole('button', { name: 'Archive shelf' })).toBeNull();
    await expect(shelf.queryByRole('link', { name: 'Previously saved game' })).toBeNull();
    await expect(archiveActiveShelf).toHaveBeenLastCalledWith(featured.shelfId);

    await userEvent.click(shelf.getByRole('button', { name: 'View archived shelves' }));
    const archived = within(await canvas.findByRole('region', { name: 'Archived shelves' }));
    await userEvent.click(
      await archived.findByRole('button', { name: `Restore ${featured.name}` }),
    );
    await expect(await archived.findByText('Shelf restored.')).toBeVisible();
    await expect(restoreActiveShelf).toHaveBeenLastCalledWith(featured.shelfId);
    await userEvent.click(archived.getByRole('button', { name: 'Open restored shelf' }));
    shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await expect(shelf.getByRole('link', { name: 'Previously saved game' })).toBeVisible();
  },
};

let completeArchiveWhileAway: (() => void) | undefined;
let completeUnavailableShelfRead: (() => void) | undefined;

export const ClearAnArchivedShelfAfterReturningDuringItsWrite: Story = {
  args: {
    client: {
      ...activeShelfClient,
      manualShelves: {
        ...activeShelfService,
        archive: async () =>
          new Promise((resolve) => {
            completeArchiveWhileAway = () => {
              activeShelfMovedToArchive = true;
              resolve(true);
            };
          }),
        games: async (shelfId, after) => {
          if (!activeShelfMovedToArchive) return activeShelfService.games(shelfId, after);
          return new Promise((_resolve, reject) => {
            completeUnavailableShelfRead = () =>
              reject(
                new ApplicationError({
                  code: 'invalid_ra_library_shelf',
                  message: 'This active shelf is unavailable.',
                }),
              );
          });
        },
      },
    },
  },
  beforeEach: () => {
    activeShelfMovedToArchive = false;
    completeArchiveWhileAway = undefined;
    completeUnavailableShelfRead = undefined;
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Archive shelf' }));
    await expect(await canvas.findByRole('button', { name: 'Archiving shelf…' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    await expect(await canvas.findByRole('link', { name: 'Previously saved game' })).toBeVisible();
    const toggle = canvas.getByRole('button', { name: 'Manual shelves' });
    await userEvent.click(toggle);
    await userEvent.click(toggle);
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    const currentArchive = await canvas.findByRole('button', { name: 'Archive shelf' });
    currentArchive.focus();
    await expect(currentArchive).toHaveFocus();
    completeArchiveWhileAway?.();
    await waitFor(() => expect(completeUnavailableShelfRead).toBeDefined());
    await expect(canvas.queryByRole('button', { name: 'Archive shelf' })).toBeNull();
    await expect(canvas.queryByRole('link', { name: 'Previously saved game' })).toBeNull();
    await expect(canvas.getByRole('heading', { name: 'Manual shelves', level: 2 })).toHaveFocus();
    completeUnavailableShelfRead?.();
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'This active shelf is unavailable.',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByText('No saved manual shelves.')).toBeVisible();
  },
};

export const KeepFocusWhenTheArchivedRowLeavesTheActiveList: Story = {
  args: { client: activeShelfClient },
  beforeEach: () => {
    activeShelfMovedToArchive = false;
    completeArchiveWhileAway = undefined;
    archiveActiveShelf.mockReset();
    archiveActiveShelf.mockImplementationOnce(
      async () =>
        new Promise((resolve) => {
          completeArchiveWhileAway = () => {
            activeShelfMovedToArchive = true;
            resolve(true);
          };
        }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Archive shelf' }));
    await expect(await canvas.findByRole('button', { name: 'Archiving shelf…' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    const active = within(await canvas.findByRole('region', { name: 'Manual shelves' }));
    const row = await active.findByRole('button', { name: featured.name });
    row.focus();
    await expect(row).toHaveFocus();
    completeArchiveWhileAway?.();
    await expect(await active.findByText('No saved manual shelves.')).toBeVisible();
    await expect(active.getByRole('heading', { name: 'Manual shelves' })).toHaveFocus();
  },
};

let latestChecklistRevision = 2;
let sourceShelfArchived = false;
const readChecklistSource = fn<Shelves['checklistSource']>(async (_shelfId, revision, offset) => {
  if (sourceShelfArchived) {
    throw new ApplicationError({
      code: 'invalid_ra_library_shelf',
      message: 'This shelf could not be found in the selected workspace',
    });
  }
  const resolvedRevision = revision ?? latestChecklistRevision;
  const entry = {
    reference: { kind: 'game_set' as const, gameId: 724, setId: 4827 },
    backing: { gameId: 11632, capturedAt: '2026-12-06T16:00:00Z' },
    includedWhenSaved: false,
  };
  return {
    revision: resolvedRevision,
    targetAccount: 'Example',
    savedAt: '2026-12-06T17:00:00Z',
    referenceCount: 32,
    groups: [
      {
        heading: resolvedRevision === 2 ? 'Original chapter' : 'Updated chapter',
        firstPosition: offset + 1,
        entries: Array.from({ length: offset === 0 ? 30 : 2 }, () => entry),
      },
    ],
    nextOffset: offset === 0 ? 30 : null,
  };
});

export const BrowseThePinnedChecklistSourceFromAShelf: Story = {
  args: {
    client: {
      ...createPagedLibraryScenario(),
      manualShelves: {
        notes: null,
        addGame: rejectAdd,
        removeGame: rejectRemove,
        undoRemoveGame: rejectUndo,
        moveGame: rejectMove,
        create: rejectCreate,
        list,
        games,
        restore: async () => false,
        archive: async () => false,
        rename: rejectRename,
        checklistSource: readChecklistSource,
      },
    },
  },
  beforeEach: () => {
    latestChecklistRevision = 2;
    sourceShelfArchived = false;
    readChecklistSource.mockReset();
    readChecklistSource.mockRejectedValueOnce(new Error('The checklist read was interrupted.'));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    const open = shelf.getByRole('button', { name: 'View saved checklist' });
    await expect(readChecklistSource).not.toHaveBeenCalled();
    await userEvent.click(open);
    let checklist = within(await shelf.findByRole('region', { name: 'Saved checklist source' }));
    await expect(await checklist.findByRole('alert')).toHaveTextContent(
      'The checklist read was interrupted.',
    );
    await userEvent.click(checklist.getByRole('button', { name: 'Retry saved checklist' }));
    await expect(await checklist.findByRole('status')).toHaveTextContent(/Revision 2.*1–30 of 32/);
    await expect(checklist.getByRole('heading', { name: 'Saved checklist source' })).toHaveFocus();
    await expect(checklist.getAllByRole('listitem')).toHaveLength(30);
    await expect(checklist.getAllByText(/Backing game 11632/)).toHaveLength(30);
    await expect(shelf.getByRole('link', { name: 'Retained shelf entry' })).toBeVisible();

    latestChecklistRevision = 3;
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    await waitFor(() =>
      expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 2, 0),
    );
    await expect(await checklist.findByRole('status')).toHaveTextContent(/Revision 2.*1–30 of 32/);
    await userEvent.click(checklist.getByRole('button', { name: 'Next page' }));
    await expect(await checklist.findByRole('status')).toHaveTextContent(/Revision 2.*31–32 of 32/);
    await expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 2, 30);
    await expect(checklist.getByRole('list')).toHaveAttribute('start', '31');
    await expect(checklist.getByRole('heading', { name: 'Original chapter' })).toBeVisible();
    await expect(checklist.getAllByRole('listitem')).toHaveLength(2);

    await userEvent.click(open);
    await userEvent.click(open);
    checklist = within(await shelf.findByRole('region', { name: 'Saved checklist source' }));
    await expect(await checklist.findByRole('status')).toHaveTextContent(/Revision 3.*1–30 of 32/);
    await expect(checklist.getByRole('heading', { name: 'Updated chapter' })).toBeVisible();
    await expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, null, 0);
    sourceShelfArchived = true;
    await userEvent.click(checklist.getByRole('button', { name: 'Next page' }));
    await expect(await checklist.findByRole('alert')).toHaveTextContent(
      'This shelf could not be found',
    );
    await expect(checklist.queryByRole('list')).not.toBeInTheDocument();
  },
};

export const KeepFocusWhenArchivingAnOpenChecklistSource: Story = {
  args: {
    client: {
      ...activeShelfClient,
      manualShelves: { ...activeShelfService, checklistSource: readChecklistSource },
    },
  },
  beforeEach: () => {
    activeShelfMovedToArchive = false;
    latestChecklistRevision = 2;
    sourceShelfArchived = false;
    completeArchiveWhileAway = undefined;
    readChecklistSource.mockReset();
    archiveActiveShelf.mockReset();
    archiveActiveShelf.mockImplementationOnce(
      async () =>
        new Promise((resolve) => {
          completeArchiveWhileAway = () => {
            activeShelfMovedToArchive = true;
            sourceShelfArchived = true;
            resolve(true);
          };
        }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: featured.name }));
    await userEvent.click(await canvas.findByRole('button', { name: 'View saved checklist' }));
    const source = within(await canvas.findByRole('region', { name: 'Saved checklist source' }));
    const next = await source.findByRole('button', { name: 'Next page' });
    await userEvent.click(await canvas.findByRole('button', { name: 'Archive shelf' }));
    await expect(await canvas.findByRole('button', { name: 'Archiving shelf…' })).toBeVisible();
    next.focus();
    await expect(next).toHaveFocus();
    completeArchiveWhileAway?.();
    await expect(await canvas.findByText('Shelf archived.')).toBeVisible();
    await expect(canvas.queryByRole('region', { name: 'Saved checklist source' })).toBeNull();
    await expect(canvas.getByRole('heading', { name: featured.name, level: 2 })).toHaveFocus();
  },
};

const createdShelf = { shelfId: '0'.repeat(31) + 'a', name: 'After the credits' };
let shelfCreated = false;
let finishCreatingShelf: (() => void) | undefined;
const createShelf = fn<Shelves['create']>(
  async () =>
    new Promise((resolve) => {
      finishCreatingShelf = () => {
        shelfCreated = true;
        resolve(createdShelf);
      };
    }),
);

export const CreateAnEmptyManualShelfFromAnotherPage: Story = {
  args: {
    client: {
      ...client,
      manualShelves: {
        ...activeShelfService,
        create: createShelf,
        list: async (after) =>
          after
            ? { shelves: [empty], nextAfterShelfId: null }
            : {
                shelves: shelfCreated ? [createdShelf, featured] : [featured],
                nextAfterShelfId: featured.shelfId,
              },
        games: async (id, after) =>
          id === createdShelf.shelfId
            ? { shelf: createdShelf, games: [], nextAfterPosition: null }
            : games(id, after),
      },
    },
  },
  beforeEach: () => {
    shelfCreated = false;
    finishCreatingShelf = undefined;
    createShelf.mockReset();
    createShelf.mockRejectedValueOnce(new Error('The workspace could not save the shelf.'));
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('button', { name: empty.name })).toBeVisible();
    const newShelf = canvas.getByRole('button', { name: 'New shelf' });
    await userEvent.click(newShelf);
    let name = canvas.getByRole('textbox', { name: 'Shelf name' });
    await expect(name).toHaveFocus();
    await userEvent.type(name, '  {Enter}');
    await expect(createShelf).not.toHaveBeenCalled();
    await userEvent.type(name, 'Discard this');
    await userEvent.click(canvas.getByRole('button', { name: 'Cancel' }));
    await expect(canvas.getByRole('button', { name: 'New shelf' })).toHaveFocus();
    await expect(createShelf).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    name = canvas.getByRole('textbox', { name: 'Shelf name' });
    await expect(name).toHaveValue('');
    await userEvent.type(name, createdShelf.name);
    const submit = canvas.getByRole('button', { name: 'Create shelf' });
    await userEvent.click(submit);
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The workspace could not save the shelf.',
    );
    await expect(name).toHaveValue(createdShelf.name);
    await expect(submit).toHaveFocus();

    await userEvent.keyboard('{Enter}{Enter}');
    await expect(await canvas.findByRole('button', { name: 'Creating shelf…' })).toBeVisible();
    await expect(createShelf).toHaveBeenCalledTimes(2);
    await expect(createShelf.mock.lastCall?.[0]).toBe(createdShelf.name);
    finishCreatingShelf?.();
    await expect(await canvas.findByText(`${createdShelf.name} created.`)).toBeVisible();
    const open = canvas.getByRole('button', { name: 'Open shelf' });
    await expect(open).toHaveFocus();
    await expect(canvas.getByRole('button', { name: empty.name })).toBeVisible();
    await userEvent.keyboard('{Enter}');
    const shelf = within(await canvas.findByRole('region', { name: createdShelf.name }));
    await expect(shelf.getByText('This shelf has no games.')).toBeVisible();
    await expect(shelf.getByRole('heading', { name: createdShelf.name })).toHaveFocus();
  },
};

let savedShelfName = featured.name;
const renameShelf = fn<Shelves['rename']>(async (shelfId, expected, name) => {
  if (expected !== savedShelfName) {
    return { state: 'name_changed', shelf: { shelfId, name: savedShelfName } };
  }
  savedShelfName = name.trim();
  return { state: 'renamed', shelf: { shelfId, name: savedShelfName } };
});

export const RenamesAnActiveShelfWithoutOverwritingANewerName: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: {
      ...activeShelfClient,
      manualShelves: {
        ...activeShelfService,
        rename: renameShelf,
        list: async () => ({
          shelves: [{ ...featured, name: savedShelfName }],
          nextAfterShelfId: null,
        }),
        games: async () => ({
          shelf: { ...featured, name: savedShelfName },
          games: [{ gameId: 228, title: 'Previously saved game', inLibrary: true }],
          nextAfterPosition: null,
        }),
      },
    },
  },
  beforeEach: () => {
    savedShelfName = featured.name;
    renameShelf.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await userEvent.click(shelf.getByRole('button', { name: 'Rename shelf' }));
    let name = shelf.getByRole('textbox', { name: 'Shelf name' });
    await expect(name).toHaveFocus();
    await expect(name).toHaveValue(featured.name);
    await userEvent.clear(name);
    await userEvent.type(name, 'Discard this draft');
    await userEvent.click(shelf.getByRole('button', { name: 'Cancel' }));
    await expect(shelf.getByRole('button', { name: 'Rename shelf' })).toHaveFocus();
    await expect(renameShelf).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    name = shelf.getByRole('textbox', { name: 'Shelf name' });
    await userEvent.clear(name);
    await userEvent.type(name, 'My edited name');
    savedShelfName = 'Renamed elsewhere';
    await userEvent.click(shelf.getByRole('button', { name: 'Save name' }));
    await expect(await shelf.findByRole('alert')).toHaveTextContent(
      'The saved shelf name changed. Your draft is still here.',
    );
    await expect(name).toHaveValue('My edited name');
    await expect(shelf.getByRole('heading', { name: 'Renamed elsewhere' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Load saved name' }));
    await expect(name).toHaveFocus();
    await expect(name).toHaveValue('Renamed elsewhere');
    await userEvent.clear(name);
    await userEvent.type(name, ' My final name ');
    await userEvent.click(shelf.getByRole('button', { name: 'Save name' }));
    await expect(await shelf.findByText('Shelf renamed.')).toBeVisible();
    await expect(shelf.getByRole('button', { name: 'Rename shelf' })).toHaveFocus();
    await expect(renameShelf.mock.lastCall?.slice(0, 3)).toEqual([
      featured.shelfId,
      'Renamed elsewhere',
      ' My final name ',
    ]);
    await expect(shelf.getByRole('heading', { name: 'My final name' })).toBeVisible();
    await expect(shelf.getByRole('link', { name: 'Previously saved game' })).toHaveAttribute(
      'href',
      '/game/228',
    );
    await userEvent.click(shelf.getByRole('button', { name: 'All shelves' }));
    await expect(await canvas.findByRole('button', { name: 'My final name' })).toBeVisible();
  },
};

const shelfGames = [
  { gameId: 9172, title: 'First saved game', inLibrary: true },
  { gameId: 228, title: 'Second saved game', inLibrary: true },
];
let remainingGames = shelfGames;
let refreshInterrupted = false;
const removeShelfGame = fn<Shelves['removeGame']>(async (_shelfId, gameId) => {
  remainingGames = remainingGames.filter((game) => game.gameId !== gameId);
  refreshInterrupted = true;
  return 'a'.repeat(32);
});
const removableShelf: Shelves = {
  ...activeShelfService,
  games: async () => {
    if (refreshInterrupted) {
      refreshInterrupted = false;
      throw new Error('Shelf refresh interrupted.');
    }
    return { shelf: featured, games: remainingGames, nextAfterPosition: null };
  },
  removeGame: removeShelfGame,
};

export const RemovesOneGameWhileKeepingTheRestOfTheShelf: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: { ...client, manualShelves: removableShelf },
  },
  beforeEach: () => {
    remainingGames = shelfGames;
    refreshInterrupted = false;
    removeShelfGame.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await expect(
      shelf.queryByRole('button', { name: /Remove from shelf/ }),
    ).not.toBeInTheDocument();
    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      shelf.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await shelf.findByText('Game removed from this shelf.')).toBeVisible();
    await expect(removeShelfGame).toHaveBeenCalledTimes(1);
    await expect(removeShelfGame).toHaveBeenCalledWith(featured.shelfId, 9172);
    await expect(shelf.getByRole('heading')).toHaveFocus();
    await expect(shelf.queryByRole('link', { name: 'First saved game' })).not.toBeInTheDocument();
    await expect(await shelf.findByRole('alert')).toHaveTextContent(
      'Showing the last loaded games.',
    );
    await expect(shelf.getByRole('link', { name: 'Second saved game' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Retry shelf' }));
    await waitFor(() => expect(shelf.queryByRole('alert')).not.toBeInTheDocument());
    await userEvent.click(shelf.getByRole('button', { name: 'Done editing games' }));
    await expect(
      shelf.queryByRole('button', { name: /Remove from shelf/ }),
    ).not.toBeInTheDocument();
    await expect(shelf.getByRole('link', { name: 'Second saved game' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      shelf.getByRole('button', { name: 'Remove from shelf: Second saved game' }),
    );
    await expect(await shelf.findByRole('alert')).toHaveTextContent(
      'Showing the last loaded games.',
    );
    await expect(shelf.queryByText('This shelf has no games.')).not.toBeInTheDocument();
    await userEvent.click(shelf.getByRole('button', { name: 'Retry shelf' }));
    await expect(await shelf.findByText('This shelf has no games.')).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Done editing games' }));
    await expect(shelf.getByRole('heading')).toHaveFocus();
  },
};

export const ReopensAShelfRestoredAfterARejectedRemoval: Story = {
  args: { initialEntry: `/library?manualShelf="${featured.shelfId}"` },
  render: (args) => {
    let shelfArchived = false;
    const shelfUnavailable = () =>
      new ApplicationError({
        code: 'invalid_ra_library_shelf',
        message: 'This shelf could not be found in the selected workspace',
      });
    const manualShelves: Shelves = {
      ...activeShelfService,
      games: async () => {
        if (shelfArchived) {
          shelfArchived = false;
          throw shelfUnavailable();
        }
        return { shelf: featured, games: shelfGames, nextAfterPosition: null };
      },
      removeGame: async () => {
        shelfArchived = true;
        throw shelfUnavailable();
      },
    };
    return <ApplicationScenario {...args} client={{ ...client, manualShelves }} />;
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      shelf.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await shelf.findByText('This active shelf is unavailable.')).toBeVisible();
    await expect(shelf.getByRole('heading')).toHaveFocus();
    await expect(shelf.queryByRole('link', { name: 'First saved game' })).not.toBeInTheDocument();
    await userEvent.click(shelf.getByRole('button', { name: 'Retry shelf' }));
    await expect(await shelf.findByRole('link', { name: 'First saved game' })).toBeVisible();
    await expect(shelf.queryByRole('alert')).not.toBeInTheDocument();
  },
};

type ShelfNotes = NonNullable<Shelves['notes']>;
let savedShelfNote = '';
let changedOutsideEditor = false;
const readShelfNote = fn<ShelfNotes['read']>(async () => savedShelfNote);
const saveShelfNote = fn<ShelfNotes['save']>(async (_shelfId, expected, text) => {
  if (!changedOutsideEditor) {
    changedOutsideEditor = true;
    savedShelfNote = 'Note from another client';
  }
  if (expected !== savedShelfNote) return 'notes_changed';
  savedShelfNote = text;
  return 'saved';
});

export const EditsOnlyTheOpenedPrivateShelfNote: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: {
      ...client,
      manualShelves: { ...activeShelfService, notes: { read: readShelfNote, save: saveShelfNote } },
    },
  },
  beforeEach: () => {
    savedShelfNote = 'Weekend reminder';
    changedOutsideEditor = false;
    readShelfNote.mockClear();
    saveShelfNote.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const open = await canvas.findByRole('button', { name: 'Edit private note' });
    await expect(readShelfNote).not.toHaveBeenCalled();
    await userEvent.click(open);
    const note = within(await canvas.findByRole('region', { name: 'Private shelf note' }));
    const field = await note.findByRole('textbox', { name: 'Private note' });
    await expect(note.getByRole('heading')).toHaveFocus();
    await expect(field).toHaveValue('Weekend reminder');
    await expect(readShelfNote).toHaveBeenCalledWith(featured.shelfId);

    await userEvent.clear(field);
    await userEvent.type(field, 'My draft');
    await userEvent.click(note.getByRole('button', { name: 'Save note' }));
    await expect(await note.findByRole('alert')).toHaveTextContent('Your draft is still here.');
    await expect(field).toHaveValue('My draft');
    await expect(saveShelfNote).toHaveBeenCalledWith(
      featured.shelfId,
      'Weekend reminder',
      'My draft',
    );
    await expect(note.getByRole('button', { name: 'Save note' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );

    await userEvent.click(note.getByRole('button', { name: 'Discard draft and load saved note' }));
    await waitFor(() => expect(field).toHaveValue('Note from another client'));
    await expect(field).toHaveFocus();
    await userEvent.clear(field);
    await userEvent.type(field, 'New private reminder');
    await userEvent.click(note.getByRole('button', { name: 'Save note' }));
    await expect(await note.findByText('Private note saved.')).toBeVisible();

    await userEvent.click(note.getByRole('button', { name: 'Close note' }));
    await expect(canvas.getByRole('button', { name: 'Edit private note' })).toHaveFocus();
    await expect(canvas.queryByRole('textbox', { name: 'Private note' })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Edit private note' }));
    const reopened = within(await canvas.findByRole('region', { name: 'Private shelf note' }));
    const reopenedField = await reopened.findByRole('textbox', { name: 'Private note' });
    await expect(reopenedField).toHaveValue('New private reminder');
    await userEvent.clear(reopenedField);
    await userEvent.click(reopened.getByRole('button', { name: 'Clear saved note' }));
    await expect(await reopened.findByText('Private note cleared.')).toBeVisible();
    await expect(canvas.getAllByRole('button', { name: 'Rename shelf' })).toHaveLength(1);
    await expect(saveShelfNote).toHaveBeenLastCalledWith(
      featured.shelfId,
      'New private reminder',
      '',
    );
  },
};

export const KeepsThePrivateNoteDraftThroughAnUnavailableShelfRead: Story = {
  args: { initialEntry: `/library?manualShelf="${featured.shelfId}"` },
  render: (args) => {
    let rejectGameRead = false;
    const unavailable = () =>
      new ApplicationError({
        code: 'invalid_ra_library_shelf',
        message: 'This shelf could not be found in the selected workspace',
      });
    const manualShelves: Shelves = {
      ...activeShelfService,
      notes: { read: async () => 'Saved private note', save: saveShelfNote },
      games: async () => {
        if (rejectGameRead) {
          rejectGameRead = false;
          throw unavailable();
        }
        return { shelf: featured, games: shelfGames, nextAfterPosition: null };
      },
      removeGame: async () => {
        rejectGameRead = true;
        throw unavailable();
      },
    };
    return <ApplicationScenario {...args} client={{ ...client, manualShelves }} />;
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Edit private note' }));
    const note = within(await canvas.findByRole('region', { name: 'Private shelf note' }));
    const field = await note.findByRole('textbox', { name: 'Private note' });
    await userEvent.clear(field);
    await userEvent.type(field, 'Draft during restoration');
    await userEvent.click(canvas.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      canvas.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await canvas.findByText('This active shelf is unavailable.')).toBeVisible();
    await expect(field).toHaveValue('Draft during restoration');

    await userEvent.click(canvas.getByRole('button', { name: 'Retry shelf' }));
    await expect(await canvas.findByRole('link', { name: 'First saved game' })).toBeVisible();
    await expect(field).toHaveValue('Draft during restoration');
    await userEvent.click(note.getByRole('button', { name: 'Discard draft and close' }));
    await expect(canvas.getByRole('button', { name: 'Edit private note' })).toHaveFocus();
  },
};

let orderForMove = shelfGames;
let interruptOrderRefresh = false;
const moveManualShelfGame = fn<Shelves['moveGame']>(async (_shelfId, _gameId, direction) => {
  orderForMove = [...orderForMove].reverse();
  interruptOrderRefresh = direction === 'later';
  return 'moved';
});
const orderedShelf: Shelves = {
  ...activeShelfService,
  games: async (_shelfId, after) => {
    if (interruptOrderRefresh) {
      interruptOrderRefresh = false;
      throw new Error('Order refresh interrupted.');
    }
    return {
      shelf: featured,
      games: after === '1' ? orderForMove.slice(1) : orderForMove.slice(0, 1),
      nextAfterPosition: after === '1' ? null : '1',
    };
  },
  moveGame: moveManualShelfGame,
};

export const MovesOneGameAcrossAPageBoundary: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: { ...client, manualShelves: orderedShelf },
  },
  beforeEach: () => {
    orderForMove = shelfGames;
    interruptOrderRefresh = false;
    moveManualShelfGame.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await expect(
      shelf.getByRole('button', { name: 'Move earlier: First saved game' }),
    ).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(shelf.getByRole('button', { name: 'Move later: First saved game' }));
    await expect(await shelf.findByText('Game moved later.')).toBeVisible();
    await expect(moveManualShelfGame).toHaveBeenLastCalledWith(featured.shelfId, 9172, 'later');
    await expect(await shelf.findByRole('alert')).toHaveTextContent(
      'Showing the last loaded games.',
    );
    await expect(shelf.getByRole('heading')).toHaveFocus();
    await expect(
      shelf.getByRole('button', { name: 'Move later: First saved game' }),
    ).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(shelf.getByRole('button', { name: 'Retry shelf' }));
    await expect(await shelf.findByRole('link', { name: 'Second saved game' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Next page' }));
    await expect(await shelf.findByRole('link', { name: 'First saved game' })).toBeVisible();
    await userEvent.click(shelf.getByRole('button', { name: 'Move earlier: First saved game' }));
    await expect(await shelf.findByText('Game moved earlier.')).toBeVisible();
    await expect(await shelf.findByRole('link', { name: 'Second saved game' })).toBeVisible();
    await expect(moveManualShelfGame).toHaveBeenLastCalledWith(featured.shelfId, 9172, 'earlier');
    await expect(shelf.getByRole('heading')).toHaveFocus();
    await userEvent.click(shelf.getByRole('button', { name: 'Previous page' }));
    await expect(await shelf.findByRole('link', { name: 'First saved game' })).toBeVisible();

    moveManualShelfGame.mockImplementationOnce(async (_shelfId, gameId) => {
      orderForMove = orderForMove.filter((game) => game.gameId !== gameId);
      interruptOrderRefresh = true;
      return 'game_missing';
    });
    await userEvent.click(shelf.getByRole('button', { name: 'Move later: First saved game' }));
    await expect(await shelf.findByText('This game is no longer on this shelf.')).toBeVisible();
    await expect(await shelf.findByRole('alert')).toHaveTextContent('Order refresh interrupted.');
    await expect(shelf.queryByRole('link', { name: 'First saved game' })).not.toBeInTheDocument();
    await expect(
      shelf.queryByRole('button', { name: 'Remove from shelf: First saved game' }),
    ).not.toBeInTheDocument();
  },
};

let finishPendingMove: (() => void) | undefined;

export const HoldsRestoreWhileAShelfGameMoveIsPending: Story = {
  args: { initialEntry: `/library?manualShelf="${featured.shelfId}"` },
  render: (args) => {
    const manualShelves: Shelves = {
      ...orderedShelf,
      games: async () => ({ shelf: featured, games: shelfGames, nextAfterPosition: null }),
      list: async (_after, browseArchived) => ({
        shelves: browseArchived ? [archivedShelf] : [featured],
        nextAfterShelfId: null,
      }),
      moveGame: async () =>
        new Promise((resolve) => {
          finishPendingMove = () => resolve('moved');
        }),
    };
    return <ApplicationScenario {...args} client={{ ...client, manualShelves }} />;
  },
  beforeEach: () => {
    finishPendingMove = undefined;
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Move later: First saved game' }));
    await waitFor(() => expect(finishPendingMove).toBeDefined());
    await userEvent.click(canvas.getByRole('button', { name: 'All shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Archived shelves' }));
    const restore = await canvas.findByRole('button', { name: 'Restore Archived weekend' });
    await expect(restore).toHaveAttribute('aria-disabled', 'true');
    finishPendingMove?.();
    await waitFor(() => expect(restore).not.toHaveAttribute('aria-disabled', 'true'));
  },
};

type ChecklistRevisionService = NonNullable<ApplicationClient['shelfChecklistRevisions']>;
const originalShelfLink =
  'https://retroachievements.org/user/Example/game-checklist?list=Start:9172';
const firstProposal = 'https://retroachievements.org/user/Example/game-checklist?list=Next:228';
const reviewedProposal =
  'https://retroachievements.org/user/Example/game-checklist?list=Weekend:228';
const originalReference = { kind: 'game' as const, gameId: 9172 };
const proposedReference = { kind: 'game' as const, gameId: 228 };
const revisionToken = (revision: number) => String(revision).repeat(64);
const compareShelfRevision = fn<ChecklistRevisionService['compare']>(async (_shelfId, link) => ({
  pinnedRevision: latestChecklistRevision,
  pinnedRevisionToken: revisionToken(latestChecklistRevision),
  pinned: {
    kind: 'game',
    sourceUrl: originalShelfLink,
    targetAccount: 'Example',
    groups: [{ heading: 'Start', references: [originalReference] }],
  },
  candidate: {
    kind: 'game',
    sourceUrl: link,
    targetAccount: 'Example',
    groups:
      link === firstProposal
        ? [
            {
              heading: null,
              references: Array.from({ length: 31 }, (_, index) => ({
                kind: 'game' as const,
                gameId: 4000 + index,
              })),
            },
            { heading: null, references: [proposedReference] },
          ]
        : [{ heading: 'Weekend', references: [proposedReference] }],
  },
  targetAccountChanged: false,
  orderedGroupsChanged: true,
  addedReferences: [proposedReference],
  absentReferences: [originalReference],
}));
const adoptShelfRevision = fn<ChecklistRevisionService['adopt']>(async () => {
  const revision = latestChecklistRevision + 1;
  latestChecklistRevision = revision + 1;
  return { updated: true, revision };
});

export const AdoptsOnlyTheComparedChecklistRevision: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: {
      ...client,
      manualShelves: { ...activeShelfService, checklistSource: readChecklistSource },
      shelfChecklistRevisions: { compare: compareShelfRevision, adopt: adoptShelfRevision },
    },
  },
  beforeEach: () => {
    latestChecklistRevision = 2;
    sourceShelfArchived = false;
    readChecklistSource.mockReset();
    compareShelfRevision.mockClear();
    adoptShelfRevision.mockClear();
    adoptShelfRevision.mockImplementationOnce(async () => {
      latestChecklistRevision++;
      throw new ApplicationError({
        code: 'invalid_ra_library_shelf',
        message:
          'The pinned checklist changed. Compare the proposed link again before adopting it.',
      });
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'View saved checklist' }));
    const source = within(await canvas.findByRole('region', { name: 'Saved checklist source' }));
    await userEvent.click(await source.findByRole('button', { name: 'Review new checklist link' }));
    const review = within(await source.findByRole('region', { name: 'Review checklist revision' }));
    const link = review.getByRole('textbox', { name: 'Proposed RetroAchievements checklist link' });
    await expect(link).toHaveFocus();
    await userEvent.type(link, firstProposal);
    await userEvent.click(review.getByRole('button', { name: 'Compare link' }));
    await expect(await review.findByText('Compared with pinned revision 2.')).toBeVisible();
    await userEvent.click(review.getByText('Absent references'));
    const absent = within(review.getByRole('list', { name: 'Absent references' }));
    await expect(absent.getByText('Game 9172')).toBeVisible();
    await userEvent.click(review.getByText('Proposed definition'));
    const proposed = within(review.getByRole('list', { name: 'Proposed definition' }));
    await expect(proposed.getByText('Group 1', { exact: true })).toBeVisible();
    await userEvent.click(review.getByRole('button', { name: 'Next page' }));
    await expect(proposed.getByText('Group 1 (continued)')).toBeVisible();
    await expect(proposed.getByText('Group 2', { exact: true })).toBeVisible();
    await userEvent.clear(link);
    await userEvent.type(link, reviewedProposal);
    await expect(review.queryByRole('button', { name: 'Adopt reviewed checklist' })).toBeNull();
    await expect(adoptShelfRevision).not.toHaveBeenCalled();

    await userEvent.click(review.getByRole('button', { name: 'Compare link' }));
    await userEvent.click(await review.findByRole('button', { name: 'Adopt reviewed checklist' }));
    await expect(await review.findByRole('alert')).toHaveTextContent(
      'The pinned checklist changed.',
    );
    await expect(adoptShelfRevision).toHaveBeenLastCalledWith(
      featured.shelfId,
      reviewedProposal,
      revisionToken(2),
    );
    await expect(review.getByRole('button', { name: 'Adopt reviewed checklist' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );

    await userEvent.click(review.getByRole('button', { name: 'Compare link' }));
    await expect(await review.findByText('Compared with pinned revision 3.')).toBeVisible();
    await userEvent.click(review.getByRole('button', { name: 'Adopt reviewed checklist' }));
    await expect(await review.findByText('Checklist revision 4 adopted.')).toHaveFocus();
    await waitFor(() =>
      expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 4, 0),
    );
    await expect(source.getByText(/Revision 4.*1–30 of 32/)).toBeVisible();
    await expect(adoptShelfRevision).toHaveBeenLastCalledWith(
      featured.shelfId,
      reviewedProposal,
      revisionToken(3),
    );
  },
};

export const BrowsesEarlierChecklistRevisionsWithoutFollowingANewerPin: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: {
      ...createPagedLibraryScenario(),
      manualShelves: { ...activeShelfService, checklistSource: readChecklistSource },
    },
  },
  beforeEach: () => {
    latestChecklistRevision = 3;
    sourceShelfArchived = false;
    readChecklistSource.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'View saved checklist' }));
    const source = within(await canvas.findByRole('region', { name: 'Saved checklist source' }));
    await expect(await source.findByText(/Revision 3.*1–30 of 32/)).toBeVisible();
    await userEvent.click(source.getByRole('button', { name: 'Next page' }));
    await expect(await source.findByText(/Revision 3.*31–32 of 32/)).toBeVisible();

    readChecklistSource.mockRejectedValueOnce(new Error('The earlier revision could not be read.'));
    await userEvent.click(source.getByRole('button', { name: 'Earlier revision' }));
    await expect(await source.findByRole('alert')).toHaveTextContent(
      'The earlier revision could not be read.',
    );
    await expect(source.getByRole('heading', { name: 'Saved checklist source' })).toHaveFocus();
    await userEvent.click(source.getByRole('button', { name: 'Retry saved checklist' }));
    await expect(await source.findByText(/Revision 2.*1–30 of 32/)).toBeVisible();
    await expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 2, 0);
    await userEvent.click(source.getByRole('button', { name: 'Next page' }));
    await expect(await source.findByText(/Revision 2.*31–32 of 32/)).toBeVisible();

    latestChecklistRevision = 4;
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    await waitFor(() =>
      expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 2, 30),
    );
    await expect(source.getByText(/Revision 2.*31–32 of 32/)).toBeVisible();
    await userEvent.click(source.getByRole('button', { name: 'Later revision' }));
    await expect(await source.findByText(/Revision 3.*1–30 of 32/)).toBeVisible();
    await expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, 3, 0);
    await userEvent.click(source.getByRole('button', { name: 'Open latest revision' }));
    await expect(await source.findByText(/Revision 4.*1–30 of 32/)).toBeVisible();
    await expect(readChecklistSource).toHaveBeenLastCalledWith(featured.shelfId, null, 0);
  },
};

type ChecklistExport = NonNullable<ApplicationClient['exportShelfChecklistReference']>;
const saveChecklistReference = fn<ChecklistExport>(async (_shelfId, revision) => ({
  output: '/tmp/history-reference.html',
  revision,
  includesPrivateNote: false,
  directorySyncError: null,
}));

export const ExportsTheOpenedChecklistRevisionWithPrivateNoteOptIn: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: {
      ...createPagedLibraryScenario(),
      manualShelves: { ...activeShelfService, checklistSource: readChecklistSource },
      exportShelfChecklistReference: saveChecklistReference,
    },
  },
  beforeEach: () => {
    latestChecklistRevision = 3;
    sourceShelfArchived = false;
    readChecklistSource.mockReset();
    saveChecklistReference.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'View saved checklist' }));
    const source = within(await canvas.findByRole('region', { name: 'Saved checklist source' }));
    await expect(await source.findByText(/Revision 3.*1–30 of 32/)).toBeVisible();
    await userEvent.click(source.getByRole('button', { name: 'Earlier revision' }));
    await expect(await source.findByText(/Revision 2.*1–30 of 32/)).toBeVisible();
    const trigger = source.getByRole('button', { name: 'Export offline reference' });
    await userEvent.click(trigger);
    const body = within(document.body);
    const pane = await body.findByRole('dialog', { name: 'Export offline reference' });
    const form = within(pane);
    await expect(form.getByText(/Save revision 2 as a draft HTML file/)).toBeVisible();
    const note = form.getByRole('checkbox', { name: 'Include the current private shelf note' });
    const choose = form.getByRole('button', { name: 'Choose HTML file' });
    await expect(note).not.toBeChecked();
    saveChecklistReference.mockResolvedValueOnce(null);
    await userEvent.click(choose);
    await expect(await form.findByText('Save canceled.')).toBeVisible();
    await expect(saveChecklistReference).toHaveBeenLastCalledWith(featured.shelfId, 2, false);

    await userEvent.click(note);
    saveChecklistReference.mockRejectedValueOnce(
      new ApplicationError({
        code: 'backup_destination_in_use',
        message: 'Choose an unused destination.',
      }),
    );
    await userEvent.click(choose);
    await expect(await form.findByRole('alert')).toHaveTextContent('Choose an unused destination.');
    await expect(note).toBeChecked();
    await expect(choose).toHaveFocus();

    saveChecklistReference.mockResolvedValueOnce({
      output: '/tmp/another-reference.html',
      revision: 2,
      includesPrivateNote: true,
      directorySyncError: 'Directory sync interrupted.',
    });
    await userEvent.keyboard('{Enter}');
    await expect(await form.findByText(/Draft saved for revision 2/)).toBeVisible();
    await expect(form.getByText(/file includes your private shelf note/)).toBeVisible();
    await expect(form.getByText('/tmp/another-reference.html')).toBeVisible();
    await expect(form.getByText(/couldn’t sync its folder/)).toBeVisible();
    await expect(saveChecklistReference).toHaveBeenLastCalledWith(featured.shelfId, 2, true);
    await userEvent.click(form.getByRole('button', { name: 'Close export' }));
    await waitFor(() => expect(trigger).toHaveFocus());
    await expect(source.getByText(/Revision 2.*1–30 of 32/)).toBeVisible();
    await userEvent.keyboard('{Enter}');
    const reopened = within(await body.findByRole('dialog', { name: 'Export offline reference' }));
    await expect(
      reopened.getByRole('checkbox', { name: 'Include the current private shelf note' }),
    ).not.toBeChecked();
    await expect(reopened.queryByText('/tmp/another-reference.html')).not.toBeInTheDocument();
  },
};

const undoShelfGame = fn<Shelves['undoRemoveGame']>(async () => {
  remainingGames = [{ ...shelfGames[0]!, inLibrary: false }, ...remainingGames];
  return true;
});

export const UndoesOnlyTheLastRecordedShelfRemoval: Story = {
  args: {
    initialEntry: `/library?manualShelf="${featured.shelfId}"`,
    client: { ...client, manualShelves: { ...removableShelf, undoRemoveGame: undoShelfGame } },
  },
  beforeEach: () => {
    remainingGames = [{ ...shelfGames[0]!, inLibrary: false }, shelfGames[1]!];
    refreshInterrupted = false;
    removeShelfGame.mockClear();
    undoShelfGame.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const shelf = within(await canvas.findByRole('region', { name: featured.name }));
    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      shelf.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await shelf.findByText('Game removed from this shelf.')).toBeVisible();
    await expect(shelf.queryByRole('link', { name: 'First saved game' })).not.toBeInTheDocument();
    await userEvent.click(shelf.getByRole('button', { name: 'Done editing games' }));
    await userEvent.click(shelf.getByRole('button', { name: 'Undo removal' }));
    await expect(await shelf.findByText('Game restored to this shelf.')).toBeVisible();
    await expect(undoShelfGame).toHaveBeenLastCalledWith(featured.shelfId, 9172, 'a'.repeat(32));
    await expect(await shelf.findByRole('link', { name: 'First saved game' })).toBeVisible();
    await expect(shelf.getByText('Removed from Library')).toBeVisible();
    await expect(shelf.queryByRole('button', { name: 'Undo removal' })).not.toBeInTheDocument();
    await expect(shelf.getByRole('heading')).toHaveFocus();

    await userEvent.click(shelf.getByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      shelf.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await shelf.findByText('Game removed from this shelf.')).toBeVisible();
    undoShelfGame.mockResolvedValueOnce(false);
    await userEvent.click(shelf.getByRole('button', { name: 'Undo removal' }));
    await expect(
      await shelf.findByText('This removal is no longer available to undo.'),
    ).toBeVisible();
    await expect(shelf.queryByRole('link', { name: 'First saved game' })).not.toBeInTheDocument();
    await expect(shelf.queryByRole('button', { name: 'Undo removal' })).not.toBeInTheDocument();
    await expect(shelf.getByRole('link', { name: 'Second saved game' })).toBeVisible();
  },
};

export const ShowsAnUndoWriteFailureWhenTheCurrentShelfPageAlsoFails: Story = {
  args: { initialEntry: `/library?manualShelf="${featured.shelfId}"` },
  render: (args) => {
    let removed = false;
    let undoAttempts = 0;
    const manualShelves: Shelves = {
      ...activeShelfService,
      games: async (_shelfId, after) => {
        if (after) throw new Error('Next shelf page did not load.');
        return {
          shelf: featured,
          games: removed ? [] : shelfGames.slice(0, 1),
          nextAfterPosition: '1',
        };
      },
      removeGame: async () => {
        removed = true;
        return 'a'.repeat(32);
      },
      undoRemoveGame: async () => {
        if (++undoAttempts === 1) throw new Error('Undo write interrupted.');
        removed = false;
        return true;
      },
    };
    return <ApplicationScenario {...args} client={{ ...client, manualShelves }} />;
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Edit shelf games' }));
    await userEvent.click(
      canvas.getByRole('button', { name: 'Remove from shelf: First saved game' }),
    );
    await expect(await canvas.findByText('Game removed from this shelf.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Next shelf page did not load.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Undo removal' }));
    await expect(await canvas.findByText('Undo write interrupted.')).toBeVisible();
    await expect(canvas.getByText('Next shelf page did not load.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Undo removal' }));
    await expect(await canvas.findByText('Game restored to this shelf.')).toBeVisible();
  },
};
