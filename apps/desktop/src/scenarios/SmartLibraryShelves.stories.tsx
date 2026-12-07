import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario } from './library-scenarios';

type SmartShelves = NonNullable<ApplicationClient['smartShelves']>;
type Match = Awaited<ReturnType<SmartShelves['matches']>>['games'][number];

function match(gameId: number, title: string): Match {
  return {
    gameId,
    systemId: 4,
    title,
    inLibrary: true,
    savedAt: '2026-12-04T15:00:00Z',
    sourceUrl: `https://retroachievements.org/game/${gameId}`,
    capturedAt: '2026-12-04T14:00:00Z',
    pageSha256: 'a'.repeat(64),
    removedAt: null,
    removalId: null,
  };
}

const first = match(81, 'Evening Colors');
const second = match(82, 'Evening Walk');
const third = match(83, 'Evening Bells');
const shelf = {
  shelfId: '6'.repeat(32),
  revision: '1'.repeat(32),
  name: 'Evening games',
  systemId: 4,
  query: 'Evening',
};

function shelfFixture(initial = '/library') {
  const base = createFixtureClient('smart-shelves', emptyLibrary);
  let rule = shelf;
  const list = fn<SmartShelves['list']>(async () => ({
    shelves: [rule],
    nextAfterShelfId: null,
  }));
  const matches = fn<SmartShelves['matches']>(async (requested, after) => {
    if (requested !== rule.shelfId)
      throw new ApplicationError({ code: 'invalid_ra_library_shelf', message: 'Missing shelf.' });
    const cursor = (gameId: number) => `${rule.shelfId}:${rule.revision}:${gameId}`;
    const eligible = rule === shelf ? [first, second, third] : [];
    const index = after ? eligible.findIndex((game) => cursor(game.gameId) === after) + 1 : 0;
    if (after && index === 0)
      throw new ApplicationError({ code: 'invalid_library_page', message: 'Shelf changed.' });
    const game = eligible[index];
    return {
      shelf: rule,
      games: game ? [game] : [],
      nextCursor: game && eligible[index + 1] ? cursor(game.gameId) : null,
    };
  });
  const client = {
    ...base,
    environment: 'fixture',
    readCapabilities: async () => ({ ...(await base.readCapabilities()), localInventory: true }),
    retroAchievements: createPagedLibraryScenario({ raChecks: true }).retroAchievements,
    savedLibraryGames: {
      page: async () => ({ games: [], nextAfterGameId: null }),
      save: async () => null,
      remove: async () => null,
      undo: async () => ({ state: 'unavailable' }),
    },
    smartShelves: { list, matches },
  } satisfies ApplicationClient;
  return {
    client,
    history: createMemoryHistory({ initialEntries: [initial] }),
    list,
    matches,
    changeRule: () => {
      rule = { ...shelf, revision: '2'.repeat(32), query: 'Morning', name: 'Morning games' };
    },
  };
}

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/library' },
} satisfies Meta<typeof ApplicationScenario>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ReadsASelectedRuleAndRecoversAfterAnEdit: Story = {
  loaders: [() => ({ fixture: shelfFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof shelfFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof shelfFixture>;
    const open = await canvas.findByRole('button', { name: 'Smart shelves' });
    await expect(fixture.list).not.toHaveBeenCalled();
    await expect(fixture.matches).not.toHaveBeenCalled();
    open.focus();
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await canvas.findByRole('button', { name: 'Evening games' }));
    await expect(await canvas.findByRole('heading', { name: 'Evening games' })).toBeVisible();
    await expect(canvas.getByText('RA system 4 · Search for “Evening”')).toBeVisible();
    await expect(fixture.matches).toHaveBeenLastCalledWith(shelf.shelfId, null);
    const pages = canvas.getByRole('navigation', { name: 'Smart shelf match pages' });
    await userEvent.click(within(pages).getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('link', { name: second.title })).toBeVisible();
    await userEvent.click(within(pages).getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('link', { name: third.title })).toBeVisible();
    await userEvent.type(canvas.getByRole('searchbox', { name: 'Find a saved game' }), 'q');
    const previous = within(
      canvas.getByRole('navigation', { name: 'Smart shelf match pages' }),
    ).getByRole('button', { name: 'Previous page' });
    await expect(previous).toBeEnabled();
    await userEvent.click(previous);

    const openGame = async () => {
      const link = await canvas.findByRole('link', { name: second.title });
      await expect(link).toHaveAttribute('href', '/game/82');
      link.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('RetroAchievements game 82')).toBeVisible();
    };
    await openGame();
    fixture.history.back();
    const returned = await canvas.findByRole('link', { name: second.title });
    await waitFor(() => expect(returned).toHaveFocus());
    await expect(fixture.history.location.state.smartShelfGameOrigin).toBeUndefined();
    await openGame();
    fixture.changeRule();
    fixture.history.back();

    await expect(
      await canvas.findByText('This shelf’s rules changed.', { exact: false }),
    ).toBeVisible();
    const recover = canvas.getByRole('button', { name: 'First page' });
    recover.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: 'Morning games' })).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Smart shelf matches' })).toHaveFocus();
    await expect(canvas.getByText('No Library games match this rule.')).toBeVisible();
    await expect(fixture.matches).toHaveBeenLastCalledWith(shelf.shelfId, null);
  },
};

export const RejectsAnOversizedGameCursor: Story = {
  loaders: [
    () => ({
      fixture: shelfFixture(
        `/library?smartShelf=${shelf.shelfId}&smartShelfAfter=${shelf.shelfId}:${shelf.revision}:4294967296`,
      ),
    }),
  ],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof shelfFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof shelfFixture>;
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
    await expect(fixture.matches).toHaveBeenCalledWith(shelf.shelfId, null);
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};
