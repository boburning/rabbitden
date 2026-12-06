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
  manualShelves: { list, games },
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
      manualShelves: { list, games },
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
