import type { RaPublicSystemGame, RaPublicCatalogSummary } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect } from 'storybook/test';

import { createFixtureClient } from '../lib/application-client';
import type { ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const catalog: RaPublicCatalogSummary = {
  systemId: 4,
  systemName: 'Game Boy',
  capturedAt: '2026-01-01T00:00:00Z',
  sourceUrl: 'https://retroachievements.org/system/4/games',
  captureSha256: 'a'.repeat(64),
  gameCount: 2,
};
const games: RaPublicSystemGame[] = [
  {
    gameId: 81,
    title: 'Evening Colors',
    publishedAchievements: 12,
    hashesPageUrl: 'https://retroachievements.org/game/81/hashes',
  },
  {
    gameId: 82,
    title: 'A Walk at Dawn',
    publishedAchievements: 0,
    hashesPageUrl: 'https://retroachievements.org/game/82/hashes',
  },
];
const system = { systemId: catalog.systemId, systemName: catalog.systemName };

function catalogFixture(fail: boolean, addEarlierSystemOnReturn = false): ApplicationClient {
  let firstRead = fail;
  let listedSystems = false;
  const earlierSystem = { systemId: 1, systemName: 'Earlier system' };
  return {
    ...createFixtureClient('saved-public-catalog', emptyLibrary),
    environment: 'fixture',
    publicCatalog: {
      systems: async () => {
        const choices =
          listedSystems && addEarlierSystemOnReturn ? [earlierSystem, system] : [system];
        listedSystems = true;
        return { systems: choices, nextSystemId: null };
      },
      page: async ({ systemId, achievements, cursor, query }) => {
        if (systemId !== system.systemId) return null;
        if (firstRead) {
          firstRead = false;
          throw new Error('Synthetic catalog read failure');
        }
        const filtered = games.filter(
          (game) =>
            (query === null ||
              game.title.toLowerCase().includes(query.toLowerCase()) ||
              String(game.gameId) === query) &&
            (achievements === 'any' ||
              (achievements === 'published') === game.publishedAchievements > 0),
        );
        return {
          catalog,
          matchingGames: filtered.length,
          games: filtered.slice(cursor ? 1 : 0, cursor ? 2 : 1),
          nextCursor: !cursor && filtered.length > 1 ? 'fixture-next' : null,
        };
      },
      game: async (id) => {
        const game = games.find((entry) => entry.gameId === id);
        return game ? { game, system, capturedAt: catalog.capturedAt } : null;
      },
    },
  };
}

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/discover' },
} satisfies Meta<typeof ApplicationScenario>;

export default meta;
type Story = StoryObj<typeof meta>;

export const BrowseAndReturn: Story = {
  render: (args) => <ApplicationScenario {...args} client={catalogFixture(false, true)} />,
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: /Evening Colors/ })).toBeVisible();
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    const game = await canvas.findByRole('link', { name: /A Walk at Dawn/ });
    await expect(next).toHaveFocus();
    await userEvent.click(game);
    await expect(await canvas.findByRole('heading', { name: 'A Walk at Dawn' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Back to Discover' }));
    await expect(await canvas.findByRole('link', { name: /A Walk at Dawn/ })).toBeVisible();
    await expect(await canvas.findByRole('option', { name: 'Earlier system' })).toBeInTheDocument();
    await expect(canvas.getByRole('combobox', { name: 'System' })).toHaveValue('4');
    const filter = canvas.getByRole('combobox', { name: 'Achievements' });
    await userEvent.selectOptions(filter, 'published');
    await expect(await canvas.findByRole('link', { name: /Evening Colors/ })).toBeVisible();
    await userEvent.type(canvas.getByRole('searchbox', { name: 'Search' }), 'different');
    await expect(await canvas.findByRole('heading', { name: 'No matching games' })).toBeVisible();
  },
};

export const FailedReadCanRecover: Story = {
  render: (args) => <ApplicationScenario {...args} client={catalogFixture(true)} />,
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not read the saved catalog.',
    );
    await expect(canvas.queryByText('No public catalogs saved')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
    await expect(await canvas.findByRole('link', { name: /Evening Colors/ })).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

function emptyCatalogFixture(): ApplicationClient {
  const client = catalogFixture(false);
  let firstRead = true;
  return {
    ...client,
    publicCatalog: {
      systems: async () => {
        if (firstRead) {
          firstRead = false;
          return { systems: [], nextSystemId: null };
        }
        throw new Error('Synthetic refresh failure');
      },
      page: async () => null,
      game: async () => null,
    },
  };
}

export const EmptyCatalogRefreshCanFail: Story = {
  render: (args) => <ApplicationScenario {...args} client={emptyCatalogFixture()} />,
  play: async ({ canvas, userEvent }) => {
    await expect(
      await canvas.findByRole('heading', { name: 'No public catalogs saved' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Check for saved catalogs' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not read the saved catalog.',
    );
    await expect(
      canvas.queryByRole('heading', { name: 'No public catalogs saved' }),
    ).not.toBeInTheDocument();
  },
};
