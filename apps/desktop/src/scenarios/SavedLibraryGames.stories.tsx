import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario } from './library-scenarios';

type SavedGames = NonNullable<ApplicationClient['savedLibraryGames']>;
type SavedGame = Awaited<ReturnType<SavedGames['page']>>['games'][number];

function game(gameId: number, title: string): SavedGame {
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

const first = game(228, 'Synthetic first game');
const second = game(9172, 'Synthetic second game');
const added = game(30164, 'Synthetic added game');
let active = [first, second];
const receipt = 'b'.repeat(32);
const page = fn<SavedGames['page']>(async (after) => {
  const remaining = active.filter((item) => item.gameId > (after ?? 0));
  return {
    games: remaining.slice(0, 1),
    nextAfterGameId: remaining.length > 1 ? (remaining[0]?.gameId ?? null) : null,
  };
});
const save = fn<SavedGames['save']>(async () => {
  active = [...active, added];
  return added;
});
const remove = fn<SavedGames['remove']>(async (gameId, savedAt) => {
  const chosen = active.find((item) => item.gameId === gameId && item.savedAt === savedAt);
  if (!chosen) return null;
  active = active.filter((item) => item.gameId !== gameId);
  return { ...chosen, inLibrary: false, removalId: receipt, removedAt: '2026-12-05T12:00:00Z' };
});
const undo = fn<SavedGames['undo']>(async (gameId, removalId) => {
  if (gameId !== second.gameId || removalId !== receipt) return { state: 'unavailable' };
  active = [...active, second].sort((left, right) => left.gameId - right.gameId);
  return { state: 'restored', membership: second };
});
const fixture = createFixtureClient('saved-library-games', emptyLibrary);
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({ ...(await fixture.readCapabilities()), localInventory: true }),
  savedLibraryGames: { page, save, remove, undo },
};

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/library', client },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const OpenAGameWithoutChangingMembership: Story = {
  render: (args) => {
    const service = createPagedLibraryScenario({ raChecks: true }).retroAchievements;
    if (!service) throw new Error('The fixture needs the saved-game index.');
    return (
      <ApplicationScenario
        {...args}
        client={{
          ...client,
          retroAchievements: {
            ...service,
            readIndexedGame: async (gameId) =>
              gameId === first.gameId
                ? {
                    gameId,
                    title: first.title,
                    publishedAchievements: 3,
                    achievementsModifiedAt: null,
                    iconPath: null,
                    sourceUrl:
                      'https://retroachievements.org/API/API_GetGameList.php?i=4&h=1&o=0&c=1',
                    capturedAt: first.capturedAt,
                    captureSha256: first.pageSha256,
                    sourceKind: 'offline_capture',
                  }
                : null,
          },
        }}
      />
    );
  },
  beforeEach: () => {
    active = [first, second];
    save.mockClear();
    remove.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const title = await canvas.findByRole('link', { name: first.title });
    title.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: first.title })).toBeVisible();
    await expect(canvas.getByText(`RetroAchievements game ${first.gameId}`)).toBeVisible();
    await expect(save).not.toHaveBeenCalled();
    await expect(remove).not.toHaveBeenCalled();
  },
};

export const ManageSavedGamesWithNoLocalFiles: Story = {
  beforeEach: () => {
    active = [first, second];
    page.mockClear();
    page.mockRejectedValueOnce(new Error('The workspace could not be read.'));
    save.mockClear();
    remove.mockClear();
    remove.mockRejectedValueOnce(new Error('The game could not be removed.'));
    undo.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const region = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await expect(await region.findByRole('alert')).toHaveTextContent(
      'The workspace could not be read.',
    );
    region.getByRole('button', { name: 'Retry saved games' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(await region.findByText(first.title)).toBeVisible();
    await expect(region.getByRole('heading')).toHaveFocus();
    const next = region.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await region.findByText(second.title)).toBeVisible();
    await expect(next).toHaveFocus();
    await expect(page).toHaveBeenCalledWith(first.gameId);

    const removeGame = region.getByRole('button', { name: `Remove ${second.title} from Library` });
    removeGame.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await region.findByRole('alert')).toHaveTextContent(
      'The game could not be removed.',
    );
    await expect(region.getByText(second.title)).toBeVisible();
    await expect(removeGame).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await region.findByText(`Removed ${second.title} from Library.`)).toBeVisible();
    await expect(region.getByText('No saved games on this page.')).toBeVisible();
    const restore = region.getByRole('button', { name: `Undo removal of ${second.title}` });
    restore.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await region.findByText(`Restored ${second.title} to Library.`)).toBeVisible();
    await expect(region.getByText(second.title)).toBeVisible();
    await expect(remove).toHaveBeenLastCalledWith(second.gameId, second.savedAt);
    await expect(undo).toHaveBeenCalledWith(second.gameId, receipt);
    await expect(region.getByRole('heading')).toHaveFocus();

    await userEvent.click(region.getByText('Save a game from a public page'));
    const field = region.getByLabelText('Game page capture date and time (UTC)');
    await userEvent.type(field, '2026-12-04T14:00');
    await userEvent.click(region.getByRole('button', { name: 'Choose game page and save' }));
    await expect(await region.findByText(`Saved ${added.title} to Library.`)).toBeVisible();
    await expect(save).toHaveBeenCalledWith('2026-12-04T14:00:00Z');
    await userEvent.click(region.getByRole('button', { name: 'Next page' }));
    await expect(await region.findByText(added.title)).toBeVisible();
  },
};

export const OpenSavedGamePageFromLibraryUrl: Story = {
  args: {
    client: {
      ...createPagedLibraryScenario(),
      savedLibraryGames: { page, save, remove, undo },
    },
    initialEntry: '/library?savedAfter=228&q=NothingMatchesThis',
  },
  beforeEach: () => {
    active = [first, second];
  },
  play: async ({ canvas, userEvent }) => {
    const region = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await expect(await region.findByText(second.title)).toBeVisible();
    await expect(region.queryByText(first.title)).not.toBeInTheDocument();
    await userEvent.click(await canvas.findByRole('button', { name: 'Clear filters' }));
    await expect(await canvas.findByText('Synthetic file 001.bin')).toBeVisible();
    await expect(region.getByText(second.title)).toBeVisible();
    await userEvent.click(region.getByRole('button', { name: 'First page' }));
    await expect(await region.findByText(first.title)).toBeVisible();
  },
};

export const SavedGameRemainsConfirmedIfTheListCannotRefresh: Story = {
  args: {
    client: {
      ...client,
      savedLibraryGames: {
        page,
        remove,
        undo,
        save: async () => {
          active = [added];
          page.mockRejectedValueOnce(new Error('Unable to refresh.'));
          return added;
        },
      },
    },
  },
  beforeEach: () => {
    active = [];
  },
  play: async ({ canvas, userEvent }) => {
    const region = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await expect(await region.findByText('No saved games yet.')).toBeVisible();
    await userEvent.click(region.getByText('Save a game from a public page'));
    await userEvent.type(
      region.getByLabelText('Game page capture date and time (UTC)'),
      '2026-12-04T14:00',
    );
    await userEvent.click(region.getByRole('button', { name: 'Choose game page and save' }));
    await expect(await region.findByText(`Saved ${added.title} to Library.`)).toBeVisible();
    await expect(await region.findByRole('alert')).toHaveTextContent('Unable to refresh.');
    await expect(region.queryByText('No saved games yet.')).not.toBeInTheDocument();
    await userEvent.click(region.getByRole('button', { name: 'Retry saved games' }));
    await expect(await region.findByText(added.title)).toBeVisible();
  },
};
