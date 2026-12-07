import type { RaPublicCatalogRequest, RaPublicCatalogSummary } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fireEvent, fn, waitFor } from 'storybook/test';

import { createFixtureClient } from '../lib/application-client';
import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario } from './library-scenarios';

const catalog: RaPublicCatalogSummary = {
  systemId: 4,
  systemName: 'Game Boy',
  capturedAt: '2026-01-01T00:00:00Z',
  sourceUrl: 'https://retroachievements.org/system/4/games',
  captureSha256: 'a'.repeat(64),
  gameCount: 2,
};
const games = [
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

function filterCatalog({
  query,
  achievements,
}: Pick<RaPublicCatalogRequest, 'query' | 'achievements'>) {
  return games.filter(
    (game) =>
      (query === null ||
        game.title.toLowerCase().includes(query.toLowerCase()) ||
        String(game.gameId) === query) &&
      (achievements === 'any' || (achievements === 'published') === game.publishedAchievements > 0),
  );
}

function catalogFixture(fail: boolean): ApplicationClient {
  let firstRead = fail;
  return {
    ...createFixtureClient('saved-public-catalog', emptyLibrary),
    environment: 'fixture',
    publicCatalog: {
      systems: async () => ({ systems: [system], nextSystemId: null }),
      page: async ({ systemId, achievements, cursor, query }) => {
        if (systemId !== system.systemId) return null;
        if (firstRead) {
          firstRead = false;
          throw new Error('Synthetic catalog read failure');
        }
        const filtered = filterCatalog({ query, achievements });
        return {
          catalog,
          matchingGames: filtered.length,
          games: filtered.slice(cursor ? 1 : 0, cursor ? 2 : 1),
          nextCursor: !cursor && filtered.length > 1 ? 'fixture-next' : null,
        };
      },
      compare: async (systemId, gameIds) => {
        if (systemId !== system.systemId) return null;
        return {
          catalog,
          selections: gameIds.map((gameId) => ({
            gameId,
            game: games.find((game) => game.gameId === gameId) ?? null,
          })),
        };
      },
      draw: async (request) => {
        if (request.systemId !== system.systemId) return null;
        const filtered = filterCatalog(request);
        return {
          catalog,
          matchingGames: filtered.length,
          games: filtered.slice(-1),
          nextCursor: null,
        };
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

export const BrowseSavedResults: Story = {
  render: (args) => <ApplicationScenario {...args} client={catalogFixture(false)} />,
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    const filter = canvas.getByRole('combobox', { name: 'Achievements' });
    await expect(filter).toHaveValue('published');
    await expect(canvas.queryByText('A Walk at Dawn')).not.toBeInTheDocument();
    await userEvent.selectOptions(filter, 'any');
    await expect(await canvas.findByText('2 of 2 saved games')).toBeVisible();
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('A Walk at Dawn')).toBeVisible();
    await expect(next).toHaveFocus();
    await expect(filter).toHaveValue('any');
    await expect(canvas.getByRole('combobox', { name: 'System' })).toHaveValue('4');
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    await userEvent.selectOptions(filter, 'none');
    await expect(await canvas.findByText('A Walk at Dawn')).toBeVisible();
    await userEvent.selectOptions(filter, 'published');
    await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    await userEvent.type(canvas.getByRole('searchbox', { name: 'Search' }), 'different');
    await expect(await canvas.findByRole('heading', { name: 'No matching games' })).toBeVisible();
  },
};

type CatalogService = NonNullable<ApplicationClient['publicCatalog']>;

function comparisonFixture(initialEntry: string) {
  const client = catalogFixture(false);
  const service = client.publicCatalog;
  if (!service) throw new Error('The saved public catalog fixture is required.');
  const compare = fn<CatalogService['compare']>(service.compare);
  return {
    client: { ...client, publicCatalog: { ...service, compare } },
    compare,
    history: createMemoryHistory({ initialEntries: [initialEntry] }),
  };
}

export const ComparesSavedGamesAcrossPagesInSelectionOrder: Story = {
  loaders: [() => ({ fixture: comparisonFixture('/discover?system=4&q=n&achievements=any') })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    const dawn = await canvas.findByRole('button', { name: 'Compare A Walk at Dawn' });
    dawn.focus();
    await userEvent.keyboard('{Enter}');
    await expect(dawn).toHaveAttribute('aria-pressed', 'true');
    await expect(dawn).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Compare Evening Colors' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(
      await canvas.findByRole('button', { name: 'Compare A Walk at Dawn' }),
    ).toHaveAttribute('aria-pressed', 'true');

    const view = canvas.getByRole('link', { name: 'Compare 2 saved games' });
    view.focus();
    await userEvent.keyboard('{Enter}');
    const heading = await canvas.findByRole('heading', { name: 'Compare saved games' });
    await waitFor(() => expect(heading).toHaveFocus());
    await expect(await canvas.findByText('12 achievements')).toBeVisible();
    await expect(canvas.getByText('0 achievements')).toBeVisible();
    await expect(fixture.compare).toHaveBeenCalledWith(4, [82, 81]);
    await expect(
      canvas
        .getAllByRole('link', { name: /^(A Walk at Dawn|Evening Colors)$/ })
        .map((element) => element.textContent),
    ).toEqual(['A Walk at Dawn', 'Evening Colors']);
    await expect(
      canvas.getByText('/discover?system=4&compare=82%2C81&view=comparison'),
    ).toBeVisible();

    fixture.history.back();
    await expect(
      await canvas.findByRole('button', { name: 'Compare A Walk at Dawn' }),
    ).toHaveAttribute('aria-pressed', 'true');
    await expect(canvas.getByRole('heading', { name: 'Discover' })).toHaveFocus();
    await expect(canvas.getByRole('searchbox', { name: 'Search' })).toHaveValue('n');
    await expect(canvas.getByRole('combobox', { name: 'Achievements' })).toHaveValue('any');
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toBeEnabled();
  },
};

export const OpensAnExactComparisonLinkWithoutGuessingUnavailableGames: Story = {
  loaders: [() => ({ fixture: comparisonFixture('/discover?system=4&q=n&achievements=any') })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Compare Evening Colors' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(
      await canvas.findByRole('button', { name: 'Compare A Walk at Dawn' }),
    ).toBeVisible();
    await userEvent.click(await canvas.findByText('Open comparison link', { selector: 'summary' }));
    const link = canvas.getByRole('textbox', { name: 'Comparison link' });
    const open = canvas.getByRole('button', { name: 'Open comparison' });
    await userEvent.type(link, '/discover?system=4&compare=81,4294967296&view=comparison');
    await userEvent.click(open);
    await expect(canvas.getByRole('alert')).toHaveTextContent(
      'Enter a comparison link copied from Discover.',
    );
    await expect(fixture.compare).not.toHaveBeenCalled();
    await userEvent.clear(link);
    await userEvent.type(link, '/discover?system=4&compare=82,4294967295,82&view=comparison');
    await userEvent.click(open);
    await expect(await canvas.findByText('Unavailable in this saved catalog.')).toBeVisible();
    await expect(fixture.compare).toHaveBeenCalledWith(4, [82, 4294967295]);
    const remove = canvas.getByRole('button', { name: 'Remove RA 4294967295 from comparison' });
    remove.focus();
    await userEvent.keyboard('{Enter}');
    await expect(canvas.getByRole('heading', { name: 'Compare saved games' })).toHaveFocus();
    await waitFor(() => expect(fixture.compare).toHaveBeenCalledWith(4, [82]));
    await expect(canvas.queryByText('Unavailable in this saved catalog.')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('link', { name: 'Back to Discover' }));
    await expect(await canvas.findByRole('searchbox', { name: 'Search' })).toHaveValue('n');
    await expect(canvas.getByRole('combobox', { name: 'Achievements' })).toHaveValue('any');
    await expect(canvas.getByRole('heading', { name: 'Discover' })).toHaveFocus();
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toBeEnabled();
    await userEvent.click(await canvas.findByText('Open comparison link', { selector: 'summary' }));
    await userEvent.type(
      canvas.getByRole('textbox', { name: 'Comparison link' }),
      '/discover?system=5&compare=82,81&view=comparison',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open comparison' }));
    await expect(
      await canvas.findByText('No catalog is saved for RetroAchievements system 5.'),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: 'Back to Discover' }));
    await expect(await canvas.findByRole('combobox', { name: 'System' })).toHaveValue('4');
    await expect(canvas.getByRole('searchbox', { name: 'Search' })).toHaveValue('n');
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toBeEnabled();
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(
      await canvas.findByRole('button', { name: 'Compare Evening Colors' }),
    ).toHaveAttribute('aria-pressed', 'true');
  },
};

function malformedComparisonStory(initialEntry: string): Story {
  return {
    loaders: [() => ({ fixture: comparisonFixture(initialEntry) })],
    render: (args, { loaded }) => {
      const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
      return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
    },
    play: async ({ canvas, loaded }) => {
      const fixture = loaded.fixture as ReturnType<typeof comparisonFixture>;
      await expect(
        await canvas.findByText('Choose games in Discover or open a comparison link.'),
      ).toBeVisible();
      await expect(
        canvas.queryByRole('button', { name: 'Copy comparison link' }),
      ).not.toBeInTheDocument();
      await expect(fixture.compare).not.toHaveBeenCalled();
      fixture.history.push('/discover?system=4&compare=81&view=comparison');
      await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
      await expect(fixture.compare).toHaveBeenCalledTimes(1);
      await expect(fixture.compare).toHaveBeenCalledWith(4, [81]);
    },
  };
}

export const RefusesAMalformedDirectComparisonSystem = malformedComparisonStory(
  '/discover?system=oops&compare=81&view=comparison',
);

export const RefusesToRoundADirectComparisonGameId = malformedComparisonStory(
  '/discover?system=4&compare=81.000000000000000001&view=comparison',
);

function catalogDrawFixture() {
  const fixture = catalogFixture(false);
  const service = fixture.publicCatalog;
  if (!service) throw new Error('The saved public catalog fixture is required.');
  const draw = fn<CatalogService['draw']>(service.draw);
  return {
    client: {
      ...fixture,
      retroAchievements: createPagedLibraryScenario({ raChecks: true }).retroAchievements,
      publicCatalog: { ...service, draw },
    },
    history: createMemoryHistory({ initialEntries: ['/discover?system=4&q=n&achievements=any'] }),
    draw,
    service,
  };
}

export const DrawFromEveryMatchingSavedPage: Story = {
  loaders: [() => ({ fixture: catalogDrawFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await expect(canvas.queryByRole('link', { name: 'A Walk at Dawn' })).not.toBeInTheDocument();
    const random = canvas.getByRole('button', { name: 'Random' });
    random.focus();
    await userEvent.keyboard('{Enter}');
    const otherPage = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
    await expect(otherPage).toHaveAttribute('href', '/game/82');
    await expect(fixture.draw).toHaveBeenCalledTimes(1);
    await expect(fixture.draw).toHaveBeenCalledWith({
      systemId: 4,
      query: 'n',
      achievements: 'any',
    });
    await expect(random).toHaveFocus();
    otherPage.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroAchievements game 82')).toBeVisible();
    fixture.history.back();
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await expect(canvas.getByRole('searchbox', { name: 'Search' })).toHaveValue('n');
    await expect(canvas.getByRole('combobox', { name: 'Achievements' })).toHaveValue('any');
    await expect(canvas.getByRole('button', { name: 'Next page' })).toBeEnabled();
    const filter = canvas.getByRole('combobox', { name: 'Achievements' });
    await userEvent.selectOptions(filter, 'published');
    await userEvent.click(await canvas.findByRole('button', { name: 'Random' }));
    await waitFor(() =>
      expect(fixture.draw).toHaveBeenLastCalledWith({
        systemId: 4,
        query: 'n',
        achievements: 'published',
      }),
    );
    const search = canvas.getByRole('searchbox', { name: 'Search' });
    await userEvent.clear(search);
    await userEvent.type(search, 'missing');
    await expect(await canvas.findByText('Random needs at least one matching game.')).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Random' })).toBeDisabled();
  },
};

export const RemovesOnlyTheChosenCatalogRefinement: Story = {
  loaders: [() => ({ fixture: catalogDrawFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { history } = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    const search = await canvas.findByRole('searchbox', { name: 'Search' });
    const achievements = canvas.getByRole('combobox', { name: 'Achievements' });
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('link', { name: 'A Walk at Dawn' })).toBeVisible();
    await expect(history.location.search).toContain('cursor=');

    const clearSearch = canvas.getByRole('button', { name: 'Clear search for n' });
    clearSearch.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await expect(search).toHaveFocus();
    await expect(search).toHaveValue('');
    await expect(achievements).toHaveValue('any');
    await expect(history.location.search).not.toContain('cursor=');

    await userEvent.type(search, 'Evening');
    const resetAchievements = canvas.getByRole('button', {
      name: 'Reset All games to With achievements',
    });
    resetAchievements.focus();
    await userEvent.keyboard('{Enter}');
    await expect(achievements).toHaveFocus();
    await expect(achievements).toHaveValue('published');
    await expect(search).toHaveValue('Evening');
    await expect(canvas.getByRole('combobox', { name: 'System' })).toHaveValue('4');
    await expect(
      canvas.queryByRole('button', { name: /Reset .+ to With achievements/ }),
    ).toBeNull();

    await userEvent.click(await canvas.findByRole('link', { name: 'Evening Colors' }));
    await expect(await canvas.findByText('RetroAchievements game 81')).toBeVisible();
    history.back();
    await expect(await canvas.findByRole('searchbox', { name: 'Search' })).toHaveValue('Evening');
    await expect(canvas.getByRole('combobox', { name: 'Achievements' })).toHaveValue('published');
    await waitFor(() => expect(canvas.getByRole('link', { name: 'Evening Colors' })).toHaveFocus());
  },
};

export const DrawRecoversFromFailedAndChangedCaptures: Story = {
  loaders: [
    () => {
      const fixture = catalogDrawFixture();
      fixture.draw.mockRejectedValueOnce(new Error('Synthetic draw read failure'));
      fixture.draw.mockImplementationOnce(async (request) => {
        const picked = await fixture.service.draw(request);
        return picked
          ? { ...picked, catalog: { ...picked.catalog, captureSha256: 'b'.repeat(64) } }
          : null;
      });
      return { fixture };
    },
  ],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Random' }));
    await expect(await canvas.findByText('Couldn’t draw a game. Try Random again.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('link', { name: 'A Walk at Dawn' })).toBeVisible();
    const random = canvas.getByRole('button', { name: 'Random' });
    random.focus();
    await userEvent.keyboard('{Enter}');
    const reload = await canvas.findByRole('button', { name: 'Reload catalog' });
    await expect(canvas.queryByText('Random pick', { exact: false })).not.toBeInTheDocument();
    await expect(random).toHaveAttribute('aria-disabled', 'true');
    await expect(random).toHaveFocus();
    await userEvent.tab();
    await expect(reload).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Discover' })).toHaveFocus();
    const recovered = canvas.getByRole('button', { name: 'Random' });
    await expect(recovered).toBeEnabled();
    await expect(recovered).not.toHaveAttribute('aria-disabled');
    await userEvent.click(recovered);
    await expect(await canvas.findByRole('link', { name: 'A Walk at Dawn' })).toBeVisible();
  },
};

export const DrawRecoversWhenTheSavedCaptureWasRemoved: Story = {
  loaders: [
    () => {
      const fixture = catalogDrawFixture();
      let missing = false;
      fixture.draw.mockImplementationOnce(async () => {
        missing = true;
        return null;
      });
      fixture.client.publicCatalog.page = async (request) =>
        missing ? null : fixture.service.page(request);
      return { fixture };
    },
  ],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof catalogDrawFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Random' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Reload catalog' }));
    await expect(
      await canvas.findByRole('heading', { name: 'No catalog saved for this system' }),
    ).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Discover' })).toHaveFocus();
  },
};

export const CachedArtworkKeepsTheRowUsable: Story = {
  args: { initialEntry: '/discover?achievements=any' },
  render: (args) => {
    const fixture = catalogFixture(false);
    const service = fixture.publicCatalog;
    if (!service) throw new Error('The saved public catalog fixture is required.');
    const icon =
      'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMIWV36HwAFPwJ0Tt/fmAAAAABJRU5ErkJggg==';
    return (
      <ApplicationScenario
        {...args}
        client={{
          ...fixture,
          readCapabilities: async () => ({
            ...(await fixture.readCapabilities()),
            localInventory: true,
          }),
          cachedGameIconUrl: (_system, game) =>
            game === 81 ? icon : 'data:image/png;base64,invalid',
          publicCatalog: {
            ...service,
            page: async (request) => {
              const page = await service.page(request);
              if (!page) return page;
              return {
                ...page,
                games: page.games.map((game) => ({
                  ...game,
                  gameIconPath: `/Images/${game.gameId}.png`,
                })),
              };
            },
          },
        }}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    const title = await canvas.findByRole('link', { name: 'Evening Colors' });
    await waitFor(() =>
      expect(title.querySelector('.cached-game-icon')).toHaveAttribute('data-loaded', 'true'),
    );
    const icon = title.querySelector('img');
    await expect(icon).toHaveAttribute('alt', '');
    await expect(icon?.getBoundingClientRect().width).toBe(32);
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    const nextTitle = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
    const fallback = nextTitle.querySelector('.cached-game-icon');
    await waitFor(() => expect(fallback?.querySelector('img')).toBeNull());
    await expect(fallback?.querySelector('svg')).toBeVisible();
    await expect(fallback?.getBoundingClientRect().width).toBe(32);
    await expect(nextTitle).toBeVisible();
    await expect(next).toHaveFocus();
  },
};

export const OpenAnUnavailableGameByItsSavedCatalogId: Story = {
  args: { initialEntry: '/discover?system=4&q=82&achievements=none' },
  render: (args) => (
    <ApplicationScenario
      {...args}
      client={{
        ...catalogFixture(false),
        retroAchievements: createPagedLibraryScenario({ raChecks: true }).retroAchievements,
      }}
    />
  ),
  play: async ({ canvas, userEvent }) => {
    const link = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
    link.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroAchievements game 82')).toBeVisible();
    await expect(await canvas.findByText('No saved game matches this ID.')).toBeVisible();
    await expect(canvas.getByText('https://retroachievements.org/game/82')).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Copy official game link' })).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'Open Library' })).toBeVisible();
  },
};

let returnHistory = createMemoryHistory({
  initialEntries: ['/discover?system=4&q=n&achievements=any'],
});
let catalogChange: 'unchanged' | 'missing' | 'expired' = 'unchanged';

export const ReturnsFocusToTheCatalogResultOrRecovery: Story = {
  beforeEach: () => {
    returnHistory = createMemoryHistory({
      initialEntries: ['/discover?system=4&q=n&achievements=any'],
    });
    catalogChange = 'unchanged';
  },
  render: (args) => {
    const fixture = catalogFixture(false);
    const catalogService = fixture.publicCatalog;
    if (!catalogService) throw new Error('A catalog service is required.');
    return (
      <ApplicationScenario
        {...args}
        history={returnHistory}
        client={{
          ...fixture,
          retroAchievements: createPagedLibraryScenario({ raChecks: true }).retroAchievements,
          publicCatalog: {
            ...catalogService,
            page: async (request) => {
              if (request.cursor && catalogChange === 'expired') {
                throw new ApplicationError({
                  code: 'invalid_library_page',
                  message: 'Capture changed.',
                });
              }
              const result = await catalogService.page(request);
              if (result && request.cursor && catalogChange === 'missing') {
                return { ...result, games: [] };
              }
              return result;
            },
          },
        }}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    const openGame = async () => {
      const link = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
      link.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('No saved game matches this ID.')).toBeVisible();
    };
    await openGame();
    returnHistory.back();
    const restored = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
    await waitFor(() => expect(restored).toHaveFocus());
    await expect(canvas.getByRole('searchbox', { name: 'Search' })).toHaveValue('n');

    await openGame();
    catalogChange = 'missing';
    returnHistory.back();
    await expect(await canvas.findByRole('heading', { name: 'No matching games' })).toBeVisible();
    await waitFor(() => expect(canvas.getByRole('heading', { name: 'Game Boy' })).toHaveFocus());
    catalogChange = 'unchanged';
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await openGame();
    catalogChange = 'expired';
    returnHistory.back();
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'This page is no longer available.',
    );
    const recover = await canvas.findByRole('button', { name: 'First page' });
    await waitFor(() => expect(recover).toHaveFocus());
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('link', { name: 'Evening Colors' })).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Discover' })).toHaveFocus();
    await expect(canvas.getByRole('searchbox', { name: 'Search' })).toHaveValue('n');
  },
};

let coldOriginHistory = createMemoryHistory({
  initialEntries: ['/discover?system=4&q=n&achievements=any'],
});
let resolveSystems: () => void;
const readColdCatalog = fn<NonNullable<ApplicationClient['publicCatalog']>['page']>(async () => ({
  catalog,
  matchingGames: 2,
  games,
  nextCursor: null,
}));

export const WaitsForTheSystemsListBeforeRestoringTheTitle: Story = {
  beforeEach: () => {
    coldOriginHistory = createMemoryHistory({
      initialEntries: ['/discover?system=4&q=n&achievements=any'],
    });
    coldOriginHistory.replace('/discover?system=4&q=n&achievements=any', {
      discoverGameOrigin: 82,
    });
    readColdCatalog.mockClear();
  },
  render: (args) => (
    <ApplicationScenario
      {...args}
      history={coldOriginHistory}
      client={{
        ...catalogFixture(false),
        publicCatalog: {
          systems: async () => {
            await new Promise<void>((resolve) => {
              resolveSystems = resolve;
            });
            return { systems: [system], nextSystemId: null };
          },
          page: readColdCatalog,
          compare: async () => null,
          draw: async () => null,
        },
      }}
    />
  ),
  play: async ({ canvas }) => {
    await expect(await canvas.findByText('Loading saved catalogs…')).toBeVisible();
    await waitFor(() => expect(readColdCatalog).toHaveBeenCalledOnce());
    await readColdCatalog.mock.results[0]?.value;
    await new Promise<void>((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
    );
    await expect(canvas.queryByRole('link', { name: 'A Walk at Dawn' })).not.toBeInTheDocument();
    resolveSystems();
    const title = await canvas.findByRole('link', { name: 'A Walk at Dawn' });
    await waitFor(() => expect(title).toHaveFocus());
  },
};

export const FailedReadCanRecover: Story = {
  render: (args) => <ApplicationScenario {...args} client={catalogFixture(true)} />,
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not read the saved catalog.',
    );
    await expect(canvas.queryByText('No All Games catalogs saved')).not.toBeInTheDocument();
    const destinations = [
      ['New Sets & Revisions', 'https://retroachievements.org/claims/completed'],
      ['Most Requested Sets', 'https://retroachievements.org/games/requests'],
      ['All Games', 'https://retroachievements.org/games'],
    ] as const;
    const handoff = canvas.getByText('Browse on RetroAchievements', { selector: 'summary' });
    await userEvent.click(handoff);
    const clipboard = handoff.ownerDocument.defaultView?.navigator ?? globalThis.navigator;
    const previous = Object.getOwnPropertyDescriptor(clipboard, 'clipboard');
    const write = fn<(value: string) => Promise<void>>(async () => undefined);
    Object.defineProperty(clipboard, 'clipboard', {
      configurable: true,
      value: { writeText: write },
    });
    try {
      for (const [title, url] of destinations) {
        await expect(canvas.getByText(url)).toBeVisible();
        await userEvent.click(canvas.getByRole('button', { name: `Copy link to ${title}` }));
        await expect(write).toHaveBeenLastCalledWith(url);
        await expect(
          await canvas.findByRole('button', { name: `link to ${title} copied` }),
        ).toBeVisible();
      }
      write.mockRejectedValueOnce(new Error('Clipboard permission refused'));
      await userEvent.click(
        canvas.getByRole('button', { name: 'link to New Sets & Revisions copied' }),
      );
      await expect(
        await canvas.findByText('Couldn’t copy the text. Select it and copy it manually.'),
      ).toBeVisible();
      await expect(
        canvas.getByRole('button', { name: 'Copy link to New Sets & Revisions' }),
      ).toBeVisible();
      await expect(
        canvas.getByText('https://retroachievements.org/claims/completed'),
      ).toBeVisible();
    } finally {
      if (previous) Object.defineProperty(clipboard, 'clipboard', previous);
      else Reflect.deleteProperty(clipboard, 'clipboard');
    }
    await userEvent.click(canvas.getByRole('button', { name: 'Try again' }));
    await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    await expect(canvas.getByText('https://retroachievements.org/games')).toBeVisible();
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
      compare: async () => null,
      draw: async () => null,
    },
  };
}

export const EmptyCatalogRefreshCanFail: Story = {
  render: (args) => <ApplicationScenario {...args} client={emptyCatalogFixture()} />,
  play: async ({ canvas, userEvent }) => {
    await expect(
      await canvas.findByRole('heading', { name: 'No All Games catalogs saved' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByText('Browse on RetroAchievements', { selector: 'summary' }));
    await expect(canvas.getByRole('button', { name: 'Copy link to All Games' })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Check for saved catalogs' }));
    await expect(canvas.getByRole('button', { name: 'Copy link to All Games' })).toBeVisible();
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not read the saved catalog.',
    );
    await expect(
      canvas.queryByRole('heading', { name: 'No All Games catalogs saved' }),
    ).not.toBeInTheDocument();
  },
};

type ImportCatalog = NonNullable<ApplicationClient['importSavedPublicCatalog']>;
const importCatalog = fn<ImportCatalog>();

export const ImportSavedPagesAndKeepCatalogAfterRefusal: Story = {
  render: (args) => {
    const client = catalogFixture(false);
    const saved = client.publicCatalog;
    if (!saved) throw new Error('A catalog service is required.');
    let published = false;
    importCatalog.mockImplementation(async () => {
      if (published) throw new Error('Choose all numbered pages from the capture.');
      published = true;
      return {
        systemId: system.systemId,
        systemName: system.systemName,
        gameCount: 2,
        updated: true,
      };
    });
    return (
      <ApplicationScenario
        {...args}
        client={{
          ...client,
          importSavedPublicCatalog: importCatalog,
          readCapabilities: async () => ({
            ...(await client.readCapabilities()),
            localInventory: true,
          }),
          publicCatalog: {
            systems: async () =>
              published ? saved.systems(null) : { systems: [], nextSystemId: null },
            page: saved.page,
            compare: saved.compare,
            draw: saved.draw,
          },
        }}
      />
    );
  },
  beforeEach: () => {
    importCatalog.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('No All Games catalogs saved')).toBeVisible();
    await userEvent.click(await canvas.findByText('Import a saved catalog'));
    await fireEvent.change(canvas.getByLabelText('Capture date and time (UTC)'), {
      target: { value: '2026-01-01T12:15' },
    });
    const choose = canvas.getByRole('button', { name: 'Choose pages and import' });
    await userEvent.click(choose);
    await expect(await canvas.findByText('Imported 2 games for Game Boy.')).toBeVisible();
    await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    await expect(importCatalog).toHaveBeenLastCalledWith('2026-01-01T12:15:00Z');

    await userEvent.click(choose);
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Choose all numbered pages from the capture.',
    );
    await expect(canvas.getByText('Evening Colors')).toBeVisible();
  },
};

type HashPage = NonNullable<ApplicationClient['savedPublicHashPage']>;
const reviewHashPage = fn<HashPage['review']>();
const importHashPage = fn<HashPage['import']>();

export const ReviewSupportedHashesKeepsCatalogContext: Story = {
  args: { initialEntry: '/discover?system=4&q=Evening' },
  render: (args) => {
    const client = catalogFixture(false);
    return (
      <ApplicationScenario
        {...args}
        client={{
          ...client,
          savedPublicHashPage: { review: reviewHashPage, import: importHashPage },
          readCapabilities: async () => ({
            ...(await client.readCapabilities()),
            localInventory: true,
          }),
        }}
      />
    );
  },
  beforeEach: () => {
    const capturedAt = '2026-12-04T21:55:00Z';
    const first = {
      title: 'Evening Colors',
      capturedAt: '2026-12-04T15:00:00Z',
      captureSha256: 'a'.repeat(64),
      hashCount: 1,
    };
    const next = { ...first, capturedAt, captureSha256: 'b'.repeat(64), hashCount: 2 };
    const added = { raHash: '2'.repeat(32), labels: ['World'], patchUrl: null };
    const staged = {
      listing: {
        systemId: 4,
        pageGameId: 6070,
        sourceUrl: 'https://retroachievements.org/game/6070/hashes',
        candidate: next,
        previous: first,
        wouldUpdate: true,
        added: [added],
        removed: [],
        changed: [],
        rawCopyMatches: { state: 'available' as const, countsByHash: { [added.raHash]: 1 } },
      },
      request: {
        file: 'hashes.html',
        capturedAt,
        candidateSha256: next.captureSha256,
        previousSha256: first.captureSha256,
      },
    };
    reviewHashPage.mockReset();
    reviewHashPage
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce(staged)
      .mockResolvedValueOnce(staged)
      .mockResolvedValueOnce({
        ...staged,
        listing: {
          ...staged.listing,
          candidate: { ...next, title: 'Evening Colors Revised', hashCount: first.hashCount },
          previous: { ...first, title: 'Evening Colors Original' },
          added: [],
        },
      })
      .mockResolvedValueOnce({
        ...staged,
        listing: {
          ...staged.listing,
          candidate: { ...next, title: 'A New Empty Listing', hashCount: 0 },
          previous: null,
          added: [],
        },
      });
    importHashPage.mockReset();
    importHashPage.mockRejectedValueOnce(
      new Error('The saved listing changed. Review the hash page again before importing.'),
    );
    importHashPage.mockResolvedValueOnce({ pageGameId: 6070, updated: true });
  },
  play: async ({ canvas, userEvent }) => {
    const search = await canvas.findByRole('searchbox', { name: 'Search' });
    await expect(search).toHaveValue('Evening');
    await userEvent.click(canvas.getByText('Import saved supported hashes'));
    await fireEvent.change(canvas.getByLabelText('Hash page capture date and time (UTC)'), {
      target: { value: '2026-12-04T21:55' },
    });
    const choose = canvas.getByRole('button', { name: 'Choose hash page to review' });
    const findImport = () => canvas.findByRole('button', { name: 'Import reviewed hashes' });
    await userEvent.click(choose);
    await expect(reviewHashPage).toHaveBeenCalledTimes(1);
    await expect(choose).not.toHaveAttribute('aria-disabled', 'true');
    await expect(importHashPage).not.toHaveBeenCalled();
    await expect(canvas.queryByText('Hash page review ready.')).not.toBeInTheDocument();
    await userEvent.click(choose);
    await expect(await canvas.findByText('1 added · 0 removed · 0 changed')).toBeVisible();
    await expect(importHashPage).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByText('View changed hashes'));
    await expect(canvas.getByText('1 matching saved raw copy')).toBeVisible();
    await userEvent.click(await findImport());
    await expect(await canvas.findByRole('alert')).toHaveTextContent('The saved listing changed.');
    await expect(choose).toHaveFocus();
    await expect(canvas.queryByRole('button', { name: 'Import reviewed hashes' })).toBeNull();

    await userEvent.click(choose);
    await userEvent.click(await findImport());
    await expect(
      await canvas.findByText('Imported supported hashes for RA game 6070.'),
    ).toBeVisible();
    await expect(reviewHashPage.mock.lastCall?.[0]).toBe('2026-12-04T21:55:00Z');
    await expect(importHashPage.mock.lastCall?.[0]).toEqual({
      file: 'hashes.html',
      capturedAt: '2026-12-04T21:55:00Z',
      candidateSha256: 'b'.repeat(64),
      previousSha256: 'a'.repeat(64),
    });
    await expect(search).toHaveValue('Evening');
    await expect(canvas.getByRole('combobox', { name: 'System' })).toHaveValue('4');
    await expect(canvas.getByText('Evening Colors')).toBeVisible();

    await userEvent.click(choose);
    await expect(await canvas.findByText('Evening Colors Original')).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Evening Colors Revised' })).toBeVisible();
    await expect(
      canvas.getByText('The game title changed. The supported hashes are unchanged.'),
    ).toBeVisible();
    await userEvent.click(choose);
    await expect(await canvas.findByText('This page lists no supported hashes.')).toBeVisible();
    await expect(canvas.getByText('There is no saved listing for this game.')).toBeVisible();
    await expect(importHashPage).toHaveBeenCalledTimes(2);
  },
};

let releaseEarlierPage: () => void;

export const ImportReplacesAnUnfinishedCatalogRead: Story = {
  args: { initialEntry: '/discover?system=4' },
  render: (args) => {
    const client = catalogFixture(false);
    const saved = client.publicCatalog;
    if (!saved) throw new Error('A catalog service is required.');
    let published = false;
    const earlierPage = new Promise<null>((resolve) => {
      releaseEarlierPage = () => resolve(null);
    });
    return (
      <ApplicationScenario
        {...args}
        client={{
          ...client,
          readCapabilities: async () => ({
            ...(await client.readCapabilities()),
            localInventory: true,
          }),
          importSavedPublicCatalog: async () => {
            published = true;
            return {
              systemId: system.systemId,
              systemName: system.systemName,
              gameCount: 2,
              updated: true,
            };
          },
          publicCatalog: {
            systems: saved.systems,
            page: async (request) => (published ? saved.page(request) : earlierPage),
            compare: saved.compare,
            draw: saved.draw,
          },
        }}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    try {
      await expect(await canvas.findByText('Loading catalog…')).toBeVisible();
      await userEvent.click(await canvas.findByText('Import a saved catalog'));
      await fireEvent.change(canvas.getByLabelText('Capture date and time (UTC)'), {
        target: { value: '2026-01-01T12:15' },
      });
      await userEvent.click(canvas.getByRole('button', { name: 'Choose pages and import' }));
      await expect(await canvas.findByText('Evening Colors')).toBeVisible();
    } finally {
      releaseEarlierPage();
    }
    await expect(canvas.queryByText('No catalog saved for this system')).not.toBeInTheDocument();
  },
};
