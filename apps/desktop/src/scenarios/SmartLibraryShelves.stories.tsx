import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fireEvent, fn, waitFor, within } from 'storybook/test';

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
    smartShelves: {
      list,
      matches,
      preview: async () => {
        throw new Error('Unexpected preview');
      },
      create: async () => {
        throw new Error('Unexpected create');
      },
      edit: async () => {
        throw new Error('Unexpected edit');
      },
    },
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

function authoringFixture(mode?: 'unconfirmed' | 'delayed') {
  const base = shelfFixture();
  const service = base.client.smartShelves;
  const id = '7'.repeat(32);
  const initialRevision = 'a'.repeat(32);
  const externalRevision = 'b'.repeat(32);
  let created: Awaited<ReturnType<SmartShelves['create']>> | undefined;
  let finishCreate: () => void = () => undefined;
  const create = fn<SmartShelves['create']>(async (draft) => {
    if (mode === 'delayed') {
      await new Promise<void>((resolve) => {
        finishCreate = resolve;
      });
    }
    created = {
      ...draft,
      systemId: draft.systemId ?? null,
      query: draft.query ?? null,
      shelfId: id,
      revision: initialRevision,
    };
    if (mode === 'unconfirmed') throw new Error('Create response interrupted');
    return created;
  });
  const edit = fn<SmartShelves['edit']>(async (shelfId, expected, draft) => {
    if (created?.shelfId !== shelfId) throw new Error('Unexpected shelf');
    if (expected !== created.revision) return { state: 'changed', shelf: created };
    created = {
      ...draft,
      systemId: draft.systemId ?? null,
      query: draft.query ?? null,
      shelfId,
      revision: 'c'.repeat(32),
    };
    return { state: 'saved', shelf: created };
  });
  const client = {
    ...base.client,
    smartShelves: {
      ...service,
      create,
      edit,
      list: async (after) => {
        if (mode === 'delayed' && after) {
          return {
            shelves: [{ ...shelf, shelfId: '8'.repeat(32), name: 'Second saved shelf page' }],
            nextAfterShelfId: null,
          };
        }
        const page = await service.list(after);
        return {
          shelves: created ? [...page.shelves, created] : page.shelves,
          nextAfterShelfId: mode === 'delayed' ? shelf.shelfId : page.nextAfterShelfId,
        };
      },
      matches: async (shelfId, after) => {
        if (created?.shelfId !== shelfId) return service.matches(shelfId, after);
        const games = [first, second, third].filter(
          (game) =>
            (created?.systemId === null || game.systemId === created?.systemId) &&
            (created?.query === null ||
              String(game.gameId) === created?.query ||
              game.title.includes(created?.query ?? '')),
        );
        return { shelf: created, games, nextCursor: null };
      },
    },
  } satisfies ApplicationClient;
  return {
    ...base,
    client,
    create,
    edit,
    id,
    initialRevision,
    externalRevision,
    finishCreate: () => finishCreate(),
    changeExternally: () => {
      if (!created) throw new Error('Shelf has not been created');
      const revision = created.revision === initialRevision ? externalRevision : 'd'.repeat(32);
      created = { ...created, revision, name: 'Edited elsewhere', query: '82' };
    },
  };
}

export const CreatesAndReviewsAConcurrentRuleEdit: Story = {
  loaders: [() => ({ fixture: authoringFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Smart shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'New smart shelf' }));
    const name = canvas.getByRole('textbox', { name: 'Shelf name' });
    await expect(name).toHaveFocus();
    await userEvent.type(name, 'Evening picks');
    await userEvent.type(
      canvas.getByRole('spinbutton', { name: 'RetroAchievements system ID' }),
      '4',
    );
    await userEvent.type(canvas.getByRole('textbox', { name: 'Game title or RA ID' }), 'Evening');
    await userEvent.click(canvas.getByRole('button', { name: 'Save smart shelf' }));
    await expect(await canvas.findByRole('heading', { name: 'Evening picks' })).toBeVisible();
    await expect(fixture.create).toHaveBeenCalledWith({
      name: 'Evening picks',
      systemId: 4,
      query: 'Evening',
    });
    await expect(fixture.history.location.href).toContain(fixture.id);

    await userEvent.click(canvas.getByRole('button', { name: 'Edit rule' }));
    const editedName = canvas.getByRole('textbox', { name: 'Shelf name' });
    await userEvent.clear(editedName);
    await userEvent.type(editedName, 'My evening pick');
    const editedQuery = canvas.getByRole('textbox', { name: 'Game title or RA ID' });
    await userEvent.clear(editedQuery);
    await userEvent.type(editedQuery, '81');
    fixture.changeExternally();
    const submit = canvas.getByRole('button', { name: 'Save smart shelf' });
    editedQuery.focus();
    await userEvent.keyboard('{Enter}');
    const conflict = await canvas.findByRole('heading', { name: 'This smart shelf changed' });
    await waitFor(() => expect(conflict).toHaveFocus());
    const current = canvas.getByRole('region', { name: 'This smart shelf changed' });
    await expect(within(current).getByText('Edited elsewhere')).toBeVisible();
    await expect(editedName).toHaveValue('My evening pick');
    await expect(editedQuery).toHaveValue('81');
    await expect(submit).toHaveAttribute('aria-disabled', 'true');
    await expect(fixture.edit).toHaveBeenLastCalledWith(fixture.id, fixture.initialRevision, {
      name: 'My evening pick',
      systemId: 4,
      query: '81',
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Keep my draft' }));
    await expect(editedName).toHaveFocus();
    await expect(editedName).toHaveValue('My evening pick');
    await userEvent.click(canvas.getByRole('button', { name: 'Save smart shelf' }));
    await expect(await canvas.findByRole('heading', { name: 'My evening pick' })).toBeVisible();
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
    await expect(canvas.queryByRole('link', { name: second.title })).not.toBeInTheDocument();
    await expect(fixture.edit).toHaveBeenLastCalledWith(fixture.id, fixture.externalRevision, {
      name: 'My evening pick',
      systemId: 4,
      query: '81',
    });
    await expect(fixture.history.location.href).toContain(fixture.id);

    await userEvent.click(canvas.getByRole('button', { name: 'Edit rule' }));
    fixture.changeExternally();
    await userEvent.click(canvas.getByRole('button', { name: 'Save smart shelf' }));
    await expect(
      await canvas.findByRole('heading', { name: 'This smart shelf changed' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Cancel' }));
    await expect(await canvas.findByRole('heading', { name: 'Edited elsewhere' })).toBeVisible();
    await expect(await canvas.findByRole('link', { name: second.title })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Edit rule' }));
    await expect(canvas.getByRole('textbox', { name: 'Shelf name' })).toHaveValue(
      'Edited elsewhere',
    );
    await expect(canvas.getByRole('textbox', { name: 'Game title or RA ID' })).toHaveValue('82');
  },
};

export const UnconfirmedCreateRequiresCheckingSavedShelves: Story = {
  loaders: [() => ({ fixture: authoringFixture('unconfirmed') })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Smart shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'New smart shelf' }));
    const name = canvas.getByRole('textbox', { name: 'Shelf name' });
    await userEvent.type(name, 'Evening shelf');
    await userEvent.click(canvas.getByRole('button', { name: 'Save smart shelf' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Couldn’t confirm the new shelf.',
    );
    await userEvent.type(name, ' draft');
    await userEvent.keyboard('{Enter}');
    await expect(canvas.getByRole('button', { name: 'Save smart shelf' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await expect(fixture.create).toHaveBeenCalledTimes(1);
    await userEvent.click(canvas.getByRole('button', { name: 'Check saved shelves' }));
    await expect(await canvas.findByRole('button', { name: 'Evening shelf' })).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Save smart shelf' }),
    ).not.toBeInTheDocument();
  },
};

export const AFinishedCreateKeepsTheUsersBackDestination: Story = {
  loaders: [() => ({ fixture: authoringFixture('delayed') })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof authoringFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Smart shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await expect(
      await canvas.findByRole('button', { name: 'Second saved shelf page' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'New smart shelf' }));
    await userEvent.type(canvas.getByRole('textbox', { name: 'Shelf name' }), 'Saved after Back');
    await userEvent.click(canvas.getByRole('button', { name: 'Save smart shelf' }));
    await waitFor(() => expect(fixture.create).toHaveBeenCalledTimes(1));
    fixture.history.back();
    await expect(await canvas.findByRole('button', { name: 'Evening games' })).toBeVisible();
    await expect(canvas.queryByRole('textbox', { name: 'Shelf name' })).not.toBeInTheDocument();
    fixture.finishCreate();
    await expect(await canvas.findByRole('button', { name: 'Saved after Back' })).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Saved smart shelves' })).toBeVisible();
    await expect(fixture.history.location.href).not.toContain(fixture.id);
  },
};

function previewFixture() {
  const base = authoringFixture();
  const preview = fn<SmartShelves['preview']>(async (systemId, query, after) => {
    const matches = [first, second].filter(
      (game) =>
        (systemId === null || game.systemId === systemId) &&
        (after === null || game.gameId > after) &&
        (query === null || game.title.includes(query) || String(game.gameId) === query),
    );
    return {
      games: matches.slice(0, 1),
      nextAfterGameId: matches.length > 1 ? (matches[0]?.gameId ?? null) : null,
    };
  });
  return {
    ...base,
    client: {
      ...base.client,
      smartShelves: { ...base.client.smartShelves, preview },
    },
    preview,
  };
}

export const PreviewsOnlyTheUncommittedCurrentRule: Story = {
  loaders: [() => ({ fixture: previewFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof previewFixture>;
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof previewFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Smart shelves' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'New smart shelf' }));
    const query = canvas.getByRole('textbox', { name: 'Game title or RA ID' });
    await userEvent.type(query, 'Evening');
    await expect(fixture.preview).not.toHaveBeenCalled();
    const trigger = canvas.getByRole('button', { name: 'Preview matches' });
    trigger.focus();
    await userEvent.keyboard('{Enter}');
    const preview = within(await canvas.findByRole('region', { name: 'Draft matches' }));
    await expect(preview.getByRole('heading', { name: 'Draft matches' })).toHaveFocus();
    await expect(await preview.findByText('Evening Colors · RA 81')).toBeVisible();
    await expect(fixture.preview).toHaveBeenLastCalledWith(null, 'Evening', null);
    await userEvent.click(preview.getByRole('button', { name: 'Next page' }));
    await expect(await preview.findByText('Evening Walk · RA 82')).toBeVisible();
    await expect(fixture.preview).toHaveBeenLastCalledWith(null, 'Evening', 81);

    const system = canvas.getByRole('spinbutton', { name: 'RetroAchievements system ID' });
    await fireEvent.input(system);
    await expect(canvas.queryByRole('region', { name: 'Draft matches' })).not.toBeInTheDocument();
    await userEvent.click(trigger);
    await expect(await canvas.findByText('Evening Colors · RA 81')).toBeVisible();

    await userEvent.clear(query);
    await userEvent.type(query, '82');
    await expect(canvas.queryByRole('region', { name: 'Draft matches' })).not.toBeInTheDocument();
    await userEvent.type(
      canvas.getByRole('spinbutton', { name: 'RetroAchievements system ID' }),
      '4',
    );
    fixture.preview.mockRejectedValueOnce(new Error('The preview read was interrupted.'));
    await userEvent.click(trigger);
    const exact = within(await canvas.findByRole('region', { name: 'Draft matches' }));
    await expect(await exact.findByRole('alert')).toHaveTextContent('Couldn’t preview the draft.');
    await userEvent.click(exact.getByRole('button', { name: 'Retry preview' }));
    await expect(await exact.findByText('Evening Walk · RA 82')).toBeVisible();
    await expect(fixture.preview).toHaveBeenLastCalledWith(4, '82', null);

    await userEvent.clear(query);
    await userEvent.type(query, 'No matching game');
    await userEvent.click(trigger);
    await expect(await canvas.findByText('No Library games match this draft.')).toBeVisible();
    await expect(canvas.getByRole('textbox', { name: 'Shelf name' })).toHaveValue('');
    await expect(fixture.create).not.toHaveBeenCalled();
    await expect(fixture.edit).not.toHaveBeenCalled();
  },
};
