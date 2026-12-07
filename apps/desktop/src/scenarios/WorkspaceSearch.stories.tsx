import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

type SavedGames = NonNullable<ApplicationClient['savedLibraryGames']>;
const savedGame = {
  gameId: 81,
  systemId: 4,
  title: 'Evening Colors',
  savedAt: '2026-12-06T00:00:00Z',
  sourceUrl: 'https://retroachievements.org/game/81',
  capturedAt: '2026-12-06T00:00:00Z',
  pageSha256: '1'.repeat(64),
  inLibrary: true,
  removedAt: null,
  removalId: null,
};
const otherGame = { ...savedGame, gameId: 82, title: 'Evening Garden' };

function searchFixture() {
  const history = createMemoryHistory({ initialEntries: ['/library?q=cartridge'] });
  const page = fn<SavedGames['page']>(async (after, query) => {
    const matching = [savedGame, otherGame].filter(
      (game) =>
        query === null ||
        String(game.gameId) === query ||
        game.title.toLowerCase().includes(query.toLowerCase()),
    );
    const rows = matching.filter((game) => after === null || game.gameId > after);
    return {
      games: rows.slice(0, 1),
      nextAfterGameId: rows.length > 1 ? (rows[0]?.gameId ?? null) : null,
    };
  });
  const client = {
    ...createFixtureClient('workspace-command-search', emptyLibrary),
    savedLibraryGames: {
      page,
      save: async () => null,
      remove: async () => null,
      undo: async () => ({ state: 'unavailable' }),
    },
  } satisfies ApplicationClient;
  return { history, client, page };
}

export const KeyboardSearchOpensTheExactGameAndKeepsLocalFilters: Story = {
  loaders: [async () => ({ fixture: searchFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof searchFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, canvasElement, userEvent, loaded }) => {
    const body = within(canvasElement.ownerDocument.body);
    const { history, page } = loaded.fixture as ReturnType<typeof searchFixture>;
    const trigger = await canvas.findByRole('button', { name: 'Search workspace' });
    await userEvent.keyboard('{Control>}k{/Control}');
    const search = within(await body.findByRole('dialog', { name: 'Search workspace' }));
    const input = search.getByRole('searchbox', { name: 'Find a game, tool or guide' });
    await waitFor(() => expect(input).toHaveFocus());
    await userEvent.type(input, '82');
    const result = await search.findByRole('button', { name: 'Evening Garden' });
    await expect(page).toHaveBeenCalledWith(null, '82');
    await expect(history.location.search).toContain('q=cartridge');
    await userEvent.keyboard('{ArrowDown}');
    await expect(result).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(history.location.pathname).toBe('/game/82'));
    const gameHeading = await canvas.findByRole('heading', { level: 1, name: 'Game achievements' });
    await waitFor(() => expect(gameHeading).toHaveFocus());
    history.back();
    await waitFor(() => expect(history.location.pathname).toBe('/library'));
    await expect(history.location.search).toContain('q=cartridge');

    await userEvent.click(trigger);
    const tools = within(await body.findByRole('dialog', { name: 'Search workspace' }));
    await userEvent.click(tools.getByRole('button', { name: 'RetroAchievements documentation' }));
    const guide = await tools.findByRole('heading', { name: 'RetroAchievements documentation' });
    await waitFor(() => expect(guide).toHaveFocus());
    await expect(tools.getByText('https://docs.retroachievements.org/')).toBeVisible();
    await expect(
      tools.getByRole('button', { name: 'Copy link to RetroAchievements documentation' }),
    ).toBeVisible();
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(trigger).toHaveFocus());
    await expect(body.queryByRole('dialog')).not.toBeInTheDocument();
  },
};

export const FailedGameReadCanRetryAndPageWithoutChangingTheTerm: Story = {
  loaders: [async () => ({ fixture: searchFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof searchFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, canvasElement, userEvent, loaded }) => {
    const body = within(canvasElement.ownerDocument.body);
    const { page } = loaded.fixture as ReturnType<typeof searchFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Search workspace' }));
    const search = within(await body.findByRole('dialog', { name: 'Search workspace' }));
    const input = search.getByRole('searchbox', { name: 'Find a game, tool or guide' });
    await waitFor(() => expect(input).toHaveFocus());
    page.mockRejectedValueOnce(new Error('Could not read the saved Library.'));
    await userEvent.paste('Evening');
    const retry = await search.findByRole('button', { name: 'Retry saved games' });
    await userEvent.click(retry);
    await expect(await search.findByRole('button', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(search.getByRole('button', { name: 'Next page' }));
    await expect(await search.findByRole('button', { name: 'Evening Garden' })).toBeVisible();
    await expect(input).toHaveValue('Evening');
    await expect(page).toHaveBeenCalledWith(81, 'Evening');

    await userEvent.clear(input);
    await userEvent.type(input, 'recovery');
    await userEvent.keyboard('{Enter}');
    const heading = await canvas.findByRole('heading', { name: 'Workspace recovery' });
    await expect(heading).toHaveFocus();
  },
};
