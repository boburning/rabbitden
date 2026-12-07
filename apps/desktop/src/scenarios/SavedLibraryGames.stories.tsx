import type { Meta, StoryObj } from '@storybook/react-vite';
import { focusManager } from '@tanstack/react-query';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fireEvent, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario, unavailableAchievementDates } from './library-scenarios';
import {
  addMemory,
  blindMode,
  changeElsewhere,
  editMemory,
  exportMemoryImage,
  memories,
  removeMemory,
  resetMemories,
  saveBlindMode,
  seedMemory,
  setBlindElsewhere,
} from './memories.fixture';
import {
  listNotifications,
  noNotificationChoices,
  notifications,
  resetNotificationProfiles,
  saveNotification,
  storeNotification,
} from './notification-profiles.fixture';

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
const page = fn<SavedGames['page']>(async (after, query) => {
  const remaining = active.filter(
    (item) =>
      item.gameId > (after ?? 0) &&
      (!query ||
        item.title.toLowerCase().includes(query.toLowerCase()) ||
        String(item.gameId) === query),
  );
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

type RetroAchievements = NonNullable<ApplicationClient['retroAchievements']>;
type RetainedIdentity = NonNullable<Awaited<ReturnType<RetroAchievements['readSavedGame']>>>;
const retainedIdentity = (game: SavedGame): RetainedIdentity => ({
  gameId: game.gameId,
  title: game.title,
  sourceUrl: game.sourceUrl,
  capturedAt: game.capturedAt,
  captureSha256: game.pageSha256,
  source: { kind: 'saved_library_page' },
});
const readSavedGame = fn<RetroAchievements['readSavedGame']>(async (gameId) =>
  gameId === first.gameId ? retainedIdentity(first) : null,
);
const savedGameClient: ApplicationClient & { retroAchievements: RetroAchievements } = {
  ...client,
  retroAchievements: {
    read: async (copyId, systemId) => ({
      identity: { copyId, systemId, observation: null, state: 'unobserved' },
      ownership: { state: 'hash_unavailable' },
    }),
    check: async () => {
      throw new Error('This fixture has no local files.');
    },
    readSavedGame,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {
      throw new Error('This fixture has no selected profile.');
    },
  },
};

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/library', client },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

type LaunchModePreference = NonNullable<ApplicationClient['launchModePreference']>;
let gameMode: Parameters<LaunchModePreference['save']>[1] = null;
const readLaunchMode = fn<LaunchModePreference['read']>(async (gameId) => ({
  gameId,
  workspaceDefault: 'hardcore',
  gameOverride: gameMode,
  preferredMode: gameMode ?? 'hardcore',
}));
const saveLaunchMode = fn<LaunchModePreference['save']>(async (_gameId, mode) => {
  gameMode = mode;
});

export const ChooseLaunchModeForTheSavedGame: Story = {
  args: {
    client: {
      ...savedGameClient,
      launchModePreference: { read: readLaunchMode, save: saveLaunchMode },
    },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    gameMode = null;
    readLaunchMode.mockClear();
    saveLaunchMode.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: first.title })).toBeVisible();
    const mode = await canvas.findByRole('combobox', { name: 'Game launch mode' });
    await expect(await canvas.findByText('Uses the workspace default of Hardcore.')).toBeVisible();
    await expect(mode).toHaveDisplayValue('Use workspace default');
    await expect(readLaunchMode).toHaveBeenLastCalledWith(first.gameId);
    await expect(
      canvas.getByText('Temporary RetroArch play runs with tracking off.'),
    ).toBeVisible();

    saveLaunchMode.mockRejectedValueOnce(new Error('The game preference could not be written.'));
    await userEvent.selectOptions(mode, 'casual');
    await expect(
      await canvas.findByText('The game preference could not be written.'),
    ).toBeVisible();
    await expect(mode).toHaveValue('unset');

    saveLaunchMode.mockImplementationOnce(async (_gameId, chosenMode) => {
      gameMode = chosenMode;
      readLaunchMode.mockRejectedValueOnce(
        new Error('The saved game preference could not be read.'),
      );
    });
    await userEvent.selectOptions(mode, 'casual');
    await expect(
      await canvas.findByText(/The saved game preference could not be read/),
    ).toBeVisible();
    await expect(mode).toHaveDisplayValue('Unavailable');
    await expect(mode).toBeDisabled();
    await expect(
      canvas.queryByText('Uses the workspace default of Hardcore.'),
    ).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Check launch mode again' }));
    await expect(await canvas.findByText('Launch mode saved for this game.')).toBeVisible();
    await expect(canvas.getByText('Requests Casual for this game.')).toBeVisible();
    await expect(mode).toHaveValue('casual');

    // Another client can replace the override before the readback completes.
    saveLaunchMode.mockImplementationOnce(async () => {
      gameMode = 'hardcore';
    });
    await userEvent.selectOptions(mode, 'unset');
    await expect(await canvas.findByText('Requests Hardcore for this game.')).toBeVisible();
    await expect(mode).toHaveValue('hardcore');
    await waitFor(() => expect(mode).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.queryByText('This game now uses the workspace default.'),
    ).not.toBeInTheDocument();

    await userEvent.selectOptions(mode, 'unset');
    await expect(
      await canvas.findByText('This game now uses the workspace default.'),
    ).toBeVisible();
    await expect(canvas.getByText('Uses the workspace default of Hardcore.')).toBeVisible();
    await expect(mode).toHaveFocus();
    await expect(saveLaunchMode.mock.calls).toEqual([
      [first.gameId, 'casual'],
      [first.gameId, 'casual'],
      [first.gameId, null],
      [first.gameId, null],
    ]);
  },
};

export const SetNotificationChoicesForTheSavedGame: Story = {
  args: {
    client: { ...savedGameClient, notificationProfiles: notifications },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetNotificationProfiles();
    // A broader profile that this game inherits from.
    storeNotification(null, null, { ...noNotificationChoices, placement: 'top_left' });
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: first.title })).toBeVisible();
    const section = within(
      await canvas.findByRole('region', { name: 'Achievement notifications' }),
    );
    const effective = (name: string) =>
      section.getByText(name, { selector: 'dt' }).nextElementSibling;
    await expect(await section.findByRole('heading', { name: 'This game' })).toBeVisible();
    await expect(effective('Placement')).toHaveTextContent('Top left · Everywhere profile');
    // The game is fixed here; other profiles are listed on the RetroAchievements screen.
    await expect(section.queryByRole('textbox', { name: /game ID/ })).not.toBeInTheDocument();
    await expect(
      section.queryByRole('heading', { name: 'Saved profiles' }),
    ).not.toBeInTheDocument();
    await expect(listNotifications).not.toHaveBeenCalled();

    await userEvent.click(section.getByRole('button', { name: 'Create profile' }));
    await expect(section.getByRole('heading', { name: 'Draft for this game' })).toHaveFocus();
    await userEvent.selectOptions(section.getByRole('combobox', { name: 'Size' }), 'large');
    await userEvent.click(section.getByRole('button', { name: 'Save profile' }));
    await expect(await section.findByText('Notification profile saved.')).toBeVisible();
    await expect(effective('Size')).toHaveTextContent('Large · Game profile');

    // A device name narrows the profile to this game on that device.
    await userEvent.type(section.getByRole('textbox', { name: 'Device name' }), 'Handheld');
    await userEvent.click(section.getByRole('button', { name: 'Open profile' }));
    await expect(
      await section.findByRole('heading', { name: 'This game on Handheld' }),
    ).toBeVisible();
    await expect(effective('Size')).toHaveTextContent('Large · Game profile');
    await expect(section.getByRole('button', { name: 'Create profile' })).toBeVisible();
    // An empty device name returns to the game on every device.
    await userEvent.clear(section.getByRole('textbox', { name: 'Device name' }));
    await userEvent.click(section.getByRole('button', { name: 'Open profile' }));
    await expect(await section.findByRole('heading', { name: 'This game' })).toBeVisible();
    await expect(saveNotification.mock.calls.map((call) => [call[0], call[1]])).toEqual([
      [first.gameId, null],
    ]);
  },
};

const memoryFields = (
  day: string,
  title: string,
  extra: { spoiler?: boolean; favorite?: boolean; gameId?: number } = {},
) => ({
  day,
  gameId: extra.gameId ?? first.gameId,
  title,
  note: '',
  favorite: extra.favorite ?? false,
  spoiler: extra.spoiler ?? false,
});

export const KeepPrivateMemoriesForTheSavedGame: Story = {
  args: {
    client: { ...savedGameClient, memories },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetMemories();
    seedMemory(memoryFields('2026-11-02', 'First clear', { favorite: true }));
    seedMemory(
      {
        ...memoryFields('2026-12-01', 'The narrator was the final boss', { spoiler: true }),
        note: 'Secret ending',
      },
      '/synthetic/sunset.png',
    );
    seedMemory(memoryFields('2026-11-20', 'Another game', { gameId: second.gameId }));
    seedMemory(memoryFields('2026-10-15', 'Found the hidden room'));
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: first.title })).toBeVisible();
    const section = within(await canvas.findByRole('region', { name: 'Memories' }));
    const list = within(await section.findByRole('list', { name: 'Saved memories' }));
    // Newest day first; a spoiler's title and image stay hidden in the list.
    await expect(list.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      expect.stringContaining('Spoiler hidden · 2026-12-01'),
      expect.stringContaining('First clear'),
    ]);
    await expect(section.queryByText('The narrator was the final boss')).not.toBeInTheDocument();
    const thumbnails = () =>
      section.getByRole('list', { name: 'Saved memories' }).querySelectorAll('img');
    await expect(thumbnails()).toHaveLength(0);
    // The other game's memory is not listed; the next page continues this game's list.
    await userEvent.click(section.getByRole('button', { name: 'Show more memories' }));
    await expect(await list.findByRole('button', { name: 'Found the hidden room' })).toBeVisible();
    await expect(section.queryByText('Another game')).not.toBeInTheDocument();

    const showSpoilers = section.getByRole('checkbox', { name: 'Show spoilers in this list' });
    await userEvent.click(showSpoilers);
    await expect(
      await list.findByRole('button', { name: 'The narrator was the final boss' }),
    ).toBeVisible();
    await expect(thumbnails()).toHaveLength(1);
    // Hiding spoilers again hides them at once, even while the kept list is shown.
    await userEvent.click(showSpoilers);
    await expect(thumbnails()).toHaveLength(0);
    await expect(section.queryByText('The narrator was the final boss')).not.toBeInTheDocument();
    await userEvent.click(showSpoilers);

    // Opening a memory is explicit, so it shows the full spoiler with its image.
    await userEvent.click(list.getByRole('button', { name: 'The narrator was the final boss' }));
    await expect(
      await section.findByRole('heading', { name: 'The narrator was the final boss' }),
    ).toHaveFocus();
    await expect(section.getByText('Secret ending')).toBeVisible();
    await expect(section.getByText('2026-12-01 · Spoiler · Has an image')).toBeVisible();
    await userEvent.click(section.getByRole('button', { name: 'Save a copy of the image' }));
    await expect(await section.findByText(/RAbbitDen did not share it\./)).toBeVisible();
    await expect(exportMemoryImage).toHaveBeenCalledTimes(1);

    // Editing keeps the saved image unless another is chosen.
    await userEvent.click(section.getByRole('button', { name: 'Edit memory' }));
    await expect(section.getByRole('heading', { name: 'Edit memory' })).toHaveFocus();
    await expect(section.getByText(/Keeping the saved image\./)).toBeVisible();
    // Clearing a newly chosen image goes back to the saved one, and focus stays on the choice.
    await userEvent.click(section.getByRole('button', { name: 'Choose image' }));
    await expect(section.getByText(/New image: forest\.png\./)).toBeVisible();
    await userEvent.click(section.getByRole('button', { name: 'Clear chosen image' }));
    await expect(section.getByText(/Keeping the saved image\./)).toBeVisible();
    await expect(section.getByRole('button', { name: 'Choose image' })).toHaveFocus();
    await userEvent.click(section.getByRole('checkbox', { name: 'Favorite' }));
    await userEvent.click(section.getByRole('button', { name: 'Save memory' }));
    await expect(await section.findByText('Memory saved.')).toBeVisible();
    await expect(editMemory.mock.calls[0]?.[3]).toEqual({ kind: 'keep' });
    await expect(
      await section.findByText('2026-12-01 · Favorite · Spoiler · Has an image'),
    ).toBeVisible();
    await expect(await list.findByText('2026-12-01 · Favorite · Spoiler')).toBeVisible();

    // A new memory copies the chosen image; the original file is not changed.
    await userEvent.click(section.getByRole('button', { name: 'Add memory' }));
    await expect(section.getByRole('heading', { name: 'New memory' })).toHaveFocus();
    await expect(section.getByText(/No image\./)).toBeVisible();
    await userEvent.clear(section.getByLabelText('Day'));
    await userEvent.type(section.getByLabelText('Day'), '2026-12-05');
    await userEvent.type(section.getByRole('textbox', { name: 'Title' }), 'Speedrun practice');
    await userEvent.type(section.getByRole('textbox', { name: 'Note' }), 'Line one{enter}Line two');
    await userEvent.click(section.getByRole('button', { name: 'Choose image' }));
    await expect(section.getByText(/New image: forest\.png\./)).toBeVisible();
    await userEvent.click(section.getByRole('button', { name: 'Save memory' }));
    await expect(await section.findByRole('heading', { name: 'Speedrun practice' })).toHaveFocus();
    await expect(addMemory).toHaveBeenLastCalledWith(
      { ...memoryFields('2026-12-05', 'Speedrun practice'), note: 'Line one\nLine two' },
      '/synthetic/forest.png',
    );
    await expect(await list.findByRole('button', { name: 'Speedrun practice' })).toBeVisible();

    // Removal asks first, then removes the memory and its image.
    await userEvent.click(section.getByRole('button', { name: 'Remove memory' }));
    await expect(section.getByRole('button', { name: 'Remove memory and image' })).toHaveFocus();
    await userEvent.click(section.getByRole('button', { name: 'Keep memory' }));
    await expect(section.getByRole('button', { name: 'Remove memory' })).toHaveFocus();
    await expect(removeMemory).not.toHaveBeenCalled();
    await userEvent.click(section.getByRole('button', { name: 'Remove memory' }));
    await userEvent.click(section.getByRole('button', { name: 'Remove memory and image' }));
    await expect(await section.findByText('Memory and image removed.')).toBeVisible();
    // Only the latest result is announced.
    await expect(section.queryByText('Memory saved.')).not.toBeInTheDocument();
    await expect(section.getByRole('button', { name: 'Add memory' })).toHaveFocus();
    await waitFor(() =>
      expect(list.queryByRole('button', { name: 'Speedrun practice' })).not.toBeInTheDocument(),
    );
  },
};

export const KeepTheMemoryDraftWhenItChangedElsewhere: Story = {
  args: {
    client: { ...savedGameClient, memories },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetMemories();
    seedMemory(memoryFields('2026-11-02', 'First clear'));
  },
  play: async ({ canvas, userEvent }) => {
    const section = within(await canvas.findByRole('region', { name: 'Memories' }));
    await userEvent.click(await section.findByRole('button', { name: 'First clear' }));
    await userEvent.click(await section.findByRole('button', { name: 'Edit memory' }));
    const title = section.getByRole('textbox', { name: 'Title' });
    await userEvent.clear(title);
    await userEvent.type(title, 'My draft title');
    changeElsewhere('1'.padStart(32, '0'), 'Changed in RADen');
    await userEvent.click(section.getByRole('button', { name: 'Save memory' }));
    await expect(await section.findByText(/This memory changed after you opened it/)).toBeVisible();
    // The draft is kept so the person can copy their changes.
    await expect(section.getByRole('textbox', { name: 'Title' })).toHaveValue('My draft title');
    await userEvent.click(section.getByRole('button', { name: 'Cancel' }));
    await expect(await section.findByRole('heading', { name: 'Changed in RADen' })).toHaveFocus();
  },
};

export const CloseOpenSpoilersWhenBlindTurnsOn: Story = {
  args: {
    client: { ...savedGameClient, memories, blindMode },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetMemories();
    seedMemory(
      {
        ...memoryFields('2026-12-01', 'The narrator was the final boss', { spoiler: true }),
        note: 'Secret ending',
      },
      '/synthetic/sunset.png',
    );
    seedMemory(memoryFields('2026-11-02', 'First clear'));
  },
  play: async ({ canvas, userEvent }) => {
    const section = within(await canvas.findByRole('region', { name: 'Memories' }));
    const list = within(await section.findByRole('list', { name: 'Saved memories' }));
    const showSpoilers = section.getByRole('checkbox', { name: 'Show spoilers in this list' });
    await userEvent.click(showSpoilers);
    await userEvent.click(
      await list.findByRole('button', { name: 'The narrator was the final boss' }),
    );
    await expect(await section.findByText('Secret ending')).toBeVisible();
    await expect(
      canvas.getByRole('region', { name: 'Memories' }).querySelectorAll('img'),
    ).not.toHaveLength(0);

    await userEvent.click(canvas.getByText('Spoilers'));
    const blind = canvas.getByRole('checkbox', { name: 'Blind' });
    await userEvent.click(blind);
    await expect(saveBlindMode).toHaveBeenLastCalledWith(true);
    // The opened spoiler and the list reveal close together, and the reveal cannot be reopened.
    await waitFor(() => expect(section.queryByText('Secret ending')).not.toBeInTheDocument());
    await expect(section.queryByText('The narrator was the final boss')).not.toBeInTheDocument();
    await expect(
      canvas.getByRole('region', { name: 'Memories' }).querySelectorAll('img'),
    ).toHaveLength(0);
    await expect(blind).toHaveFocus();
    await expect(showSpoilers).not.toBeChecked();
    await expect(showSpoilers).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(showSpoilers);
    await expect(showSpoilers).not.toBeChecked();
    await expect(showSpoilers).toHaveAccessibleDescription(
      /Blind is on, so spoiler titles stay hidden in this list/,
    );

    // Opening one memory is still a deliberate choice.
    await userEvent.click(list.getByRole('button', { name: 'Spoiler hidden · 2026-12-01' }));
    await expect(
      await section.findByRole('heading', { name: 'The narrator was the final boss' }),
    ).toHaveFocus();

    // A draft open when Blind turns on is kept, and Cancel returns to the list, not the spoiler.
    await userEvent.click(section.getByRole('button', { name: 'Edit memory' }));
    await userEvent.click(blind);
    await userEvent.click(blind);
    await expect(saveBlindMode).toHaveBeenLastCalledWith(true);
    await expect(section.getByRole('textbox', { name: 'Title' })).toHaveValue(
      'The narrator was the final boss',
    );
    await userEvent.click(section.getByRole('button', { name: 'Cancel' }));
    await expect(section.getByRole('button', { name: 'Add memory' })).toHaveFocus();
    await expect(section.queryByText('Secret ending')).not.toBeInTheDocument();

    // Turning Blind off does not bring back the earlier list reveal.
    await userEvent.click(blind);
    await expect(saveBlindMode).toHaveBeenLastCalledWith(false);
    await waitFor(() => expect(showSpoilers).not.toHaveAttribute('aria-disabled'));
    await expect(showSpoilers).not.toBeChecked();
  },
};

export const CloseOpenSpoilersWhenBlindTurnsOnInRaden: Story = {
  args: {
    client: { ...savedGameClient, memories, blindMode },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetMemories();
    seedMemory({
      ...memoryFields('2026-12-01', 'The narrator was the final boss', { spoiler: true }),
      note: 'Secret ending',
    });
  },
  play: async ({ canvas, userEvent }) => {
    const section = within(await canvas.findByRole('region', { name: 'Memories' }));
    await userEvent.click(
      await section.findByRole('button', { name: 'Spoiler hidden · 2026-12-01' }),
    );
    await expect(await section.findByText('Secret ending')).toBeVisible();
    section.getByRole('button', { name: 'Edit memory' }).focus();
    // RADen turns Blind on while the app is hidden; the desktop reads it when it returns.
    setBlindElsewhere(true);
    focusManager.setFocused(false);
    focusManager.setFocused(undefined);
    await waitFor(() => expect(section.queryByText('Secret ending')).not.toBeInTheDocument());
    // Focus was inside the closed memory, so it moves to Add memory instead of the page.
    await expect(section.getByRole('button', { name: 'Add memory' })).toHaveFocus();
    await expect(
      section.getByRole('checkbox', { name: 'Show spoilers in this list' }),
    ).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(canvas.getByText('Spoilers'));
    await expect(canvas.getByRole('checkbox', { name: 'Blind' })).toBeChecked();
  },
};

export const ZoomAMemoryImageAndCloseItWithBlind: Story = {
  args: {
    client: { ...savedGameClient, memories, blindMode },
    initialEntry: `/game/${first.gameId}`,
  },
  beforeEach: () => {
    resetMemories();
    seedMemory(
      memoryFields('2026-12-01', 'The narrator was the final boss', { spoiler: true }),
      '/synthetic/mountains.png',
    );
  },
  play: async ({ canvas, userEvent }) => {
    const section = within(await canvas.findByRole('region', { name: 'Memories' }));
    await userEvent.click(
      await section.findByRole('button', { name: 'Spoiler hidden · 2026-12-01' }),
    );
    const view = await section.findByRole('button', { name: 'View image' });
    await userEvent.click(view);
    const page = within(document.body);
    const viewer = within(
      await page.findByRole('dialog', { name: 'The narrator was the final boss' }),
    );
    const zoom = viewer.getByRole('status');
    const picture = await viewer.findByRole('img', {
      name: 'Saved with the memory “The narrator was the final boss”',
    });
    const width = () => picture.getBoundingClientRect().width;
    await expect(zoom).toHaveTextContent(/^Fitted to the window, \d+%$/);
    const fitted = width();
    await expect(fitted).toBeLessThan(3200);
    // From the fitted view, zooming out makes the image smaller and zooming in larger.
    await userEvent.click(viewer.getByRole('button', { name: 'Zoom out' }));
    await expect(width()).toBeLessThan(fitted);
    await userEvent.keyboard('0');
    await expect(zoom).toHaveTextContent(/^Fitted to the window/);
    await userEvent.click(viewer.getByRole('button', { name: 'Zoom in' }));
    await expect(width()).toBeGreaterThan(fitted);
    await userEvent.click(viewer.getByRole('button', { name: 'Actual size' }));
    await expect(zoom).toHaveTextContent('Zoom 100%');
    await expect(width()).toBeCloseTo(3200, 0);
    await userEvent.keyboard('++++');
    await expect(zoom).toHaveTextContent('Zoom 400%');
    // The largest step stays focusable but does nothing more.
    await expect(viewer.getByRole('button', { name: 'Zoom in' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.keyboard('0');
    await expect(zoom).toHaveTextContent(/^Fitted to the window/);
    // Escape closes the viewer and returns to the button that opened it.
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(page.queryByRole('dialog')).not.toBeInTheDocument());
    await expect(view).toHaveFocus();

    // Blind turned on in RADen closes the opened spoiler and its viewer together.
    await userEvent.click(view);
    await page.findByRole('dialog', { name: 'The narrator was the final boss' });
    setBlindElsewhere(true);
    focusManager.setFocused(false);
    focusManager.setFocused(undefined);
    await waitFor(() => expect(page.queryByRole('dialog')).not.toBeInTheDocument());
    await expect(section.queryByText('The narrator was the final boss')).not.toBeInTheDocument();
    await waitFor(() => expect(section.getByRole('button', { name: 'Add memory' })).toHaveFocus());
  },
};

export const OpenCanonicalSavedGameWithoutFiles: Story = {
  args: { client: savedGameClient },
  beforeEach: () => {
    active = [first, second];
    readSavedGame.mockClear();
    save.mockClear();
    remove.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const link = await canvas.findByRole('link', { name: first.title });
    await expect(link).toHaveAttribute('href', `/game/${first.gameId}`);
    link.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: first.title, level: 1 })).toHaveFocus();
    await expect(readSavedGame).toHaveBeenCalledWith(first.gameId);
    await userEvent.click(canvas.getByText('Saved game details'));
    await expect(canvas.getByText(/Saved public game page/)).toBeVisible();
    await expect(
      canvas.queryByText(/published achievements in the saved index/),
    ).not.toBeInTheDocument();
    await expect(save).not.toHaveBeenCalled();
    await expect(remove).not.toHaveBeenCalled();
  },
};

let savedGameHistory = createMemoryHistory({ initialEntries: ['/library'] });

export const ReturnToTheSavedGameOnItsOriginalLibraryPage: Story = {
  args: {
    client: {
      ...savedGameClient,
      retroAchievements: {
        ...savedGameClient.retroAchievements,
        readSavedGame: async (gameId) =>
          gameId === second.gameId ? retainedIdentity(second) : null,
      },
    },
  },
  render: (args) => <ApplicationScenario {...args} history={savedGameHistory} />,
  beforeEach: () => {
    active = [first, second];
    page.mockClear();
    savedGameHistory = createMemoryHistory({ initialEntries: ['/library'] });
  },
  play: async ({ canvas, userEvent }) => {
    const region = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await userEvent.click(await region.findByRole('button', { name: 'Next page' }));
    const secondLink = await region.findByRole('link', { name: second.title });
    secondLink.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: second.title, level: 1 }),
    ).toHaveFocus();
    savedGameHistory.back();
    const restored = await canvas.findByRole('link', { name: second.title });
    await waitFor(() => expect(restored).toHaveFocus());
    await expect(page).toHaveBeenLastCalledWith(first.gameId, null);
    await expect(canvas.queryByRole('link', { name: first.title })).not.toBeInTheDocument();

    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: second.title, level: 1 }),
    ).toHaveFocus();
    active = [first];
    savedGameHistory.back();
    await expect(await canvas.findByText('No saved games on this page.')).toBeVisible();
    const heading = canvas.getByRole('heading', { name: 'Saved RetroAchievements games' });
    await waitFor(() => expect(heading).toHaveFocus());
    await expect(canvas.queryByRole('link', { name: second.title })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
  },
};

export const FindsSavedGamesAcrossPagesAndKeepsTheSearchOnBack: Story = {
  ...ReturnToTheSavedGameOnItsOriginalLibraryPage,
  play: async ({ canvas, userEvent }) => {
    const search = await canvas.findByRole('searchbox', { name: 'Find a saved game' });
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
    await expect(canvas.queryByRole('link', { name: second.title })).not.toBeInTheDocument();
    await userEvent.type(search, 'Synthetic');
    await expect(search).toHaveFocus();
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    const link = await canvas.findByRole('link', { name: second.title });
    link.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: second.title, level: 1 }),
    ).toHaveFocus();
    savedGameHistory.back();
    const restored = await canvas.findByRole('link', { name: second.title });
    await waitFor(() => expect(restored).toHaveFocus());
    const returnedSearch = canvas.getByRole('searchbox', { name: 'Find a saved game' });
    await expect(returnedSearch).toHaveValue('Synthetic');
    await expect(page).toHaveBeenLastCalledWith(first.gameId, 'Synthetic');

    await userEvent.clear(returnedSearch);
    await userEvent.type(returnedSearch, '%');
    await expect(await canvas.findByText('No saved games match this search.')).toBeVisible();
    await expect(page).toHaveBeenLastCalledWith(null, '%');
    await userEvent.clear(returnedSearch);
    await userEvent.type(returnedSearch, String(second.gameId));
    await expect(await canvas.findByRole('link', { name: second.title })).toBeVisible();
    await expect(page).toHaveBeenLastCalledWith(null, String(second.gameId));
    await userEvent.click(canvas.getByRole('button', { name: 'Clear saved game search' }));
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
    await expect(returnedSearch).toHaveFocus();
  },
};

const corrected = { ...first, title: 'Synthetic corrected game title' };
const saveWhileReading = fn<SavedGames['save']>();
const readWhileSaving = fn<RetroAchievements['readSavedGame']>();

export const OpenAGameWhileSavingItsNewCapture: Story = {
  args: {
    client: {
      ...savedGameClient,
      savedLibraryGames: { page, remove, undo, save: saveWhileReading },
      retroAchievements: { ...savedGameClient.retroAchievements, readSavedGame: readWhileSaving },
    },
  },
  beforeEach: () => {
    active = [first, second];
    saveWhileReading.mockReset();
    readWhileSaving.mockReset();
    readWhileSaving.mockImplementation(async () => retainedIdentity(corrected));
  },
  play: async ({ canvas, userEvent }) => {
    let publish = () => {};
    const saving = new Promise<SavedGame>((resolve) => {
      publish = () => resolve(corrected);
    });
    let finishStaleRead = () => {};
    const stale = new Promise<RetainedIdentity>((resolve) => {
      finishStaleRead = () => resolve(retainedIdentity(first));
    });
    saveWhileReading.mockImplementationOnce(() => saving);
    readWhileSaving.mockImplementationOnce(() => stale);
    const link = await canvas.findByRole('link', { name: first.title });
    await userEvent.click(canvas.getByText('Save a game from a public page'));
    await fireEvent.change(canvas.getByLabelText('Game page capture date and time (UTC)'), {
      target: { value: '2026-12-05T10:00' },
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Choose game page and save' }));
    await expect(
      await canvas.findByText('Waiting for selection or checking the saved game page…'),
    ).toBeVisible();
    await userEvent.click(link);
    await expect(await canvas.findByText('Opening the saved game…')).toBeVisible();
    await expect(readWhileSaving).toHaveBeenCalledOnce();
    active = [corrected, second];
    publish();
    try {
      await expect(
        await canvas.findByRole('heading', { name: corrected.title, level: 1 }),
      ).toBeVisible();
      await expect(readWhileSaving).toHaveBeenCalledTimes(2);
    } finally {
      finishStaleRead();
    }
    await expect(
      canvas.queryByRole('heading', { name: first.title, level: 1 }),
    ).not.toBeInTheDocument();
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
    await expect(page).toHaveBeenCalledWith(first.gameId, null);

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
    initialEntry: '/library?savedAfter=228&savedQuery=Synthetic&q=NothingMatchesThis',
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
    await expect(region.getByRole('searchbox', { name: 'Find a saved game' })).toHaveValue(
      'Synthetic',
    );
    await userEvent.click(region.getByRole('button', { name: 'First page' }));
    await expect(await region.findByText(first.title)).toBeVisible();
    await expect(page).toHaveBeenLastCalledWith(null, 'Synthetic');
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

type CanonicalMembership = NonNullable<ApplicationClient['savedGameMembership']>;
let canonicalMembership: SavedGame | null = null;
const readCanonicalMembership = fn<CanonicalMembership['read']>(async () => canonicalMembership);
const saveCanonicalMembership = fn<CanonicalMembership['save']>(async (id) => {
  if (id !== first.gameId) return null;
  canonicalMembership = first;
  return first;
});
const removeCanonicalMembership = fn<CanonicalMembership['remove']>(async (id, savedAt) => {
  if (id !== first.gameId || savedAt !== canonicalMembership?.savedAt) return null;
  canonicalMembership = {
    ...first,
    inLibrary: false,
    removalId: receipt,
    removedAt: '2026-12-05T12:00:00Z',
  };
  return canonicalMembership;
});
const undoCanonicalMembership = fn<CanonicalMembership['undo']>(async (id, removalId) => {
  if (id !== first.gameId || removalId !== canonicalMembership?.removalId) {
    return { state: 'unavailable' };
  }
  canonicalMembership = first;
  return { state: 'restored', membership: first };
});

export const ManagesLibraryMembershipFromTheGame: Story = {
  args: {
    initialEntry: `/game/${first.gameId}`,
    client: {
      ...savedGameClient,
      id: 'canonical-game-membership',
      savedGameMembership: {
        read: readCanonicalMembership,
        save: saveCanonicalMembership,
        remove: removeCanonicalMembership,
        undo: undoCanonicalMembership,
      },
      savedLibraryGames: {
        page: async () => ({
          games: canonicalMembership?.inLibrary ? [canonicalMembership] : [],
          nextAfterGameId: null,
        }),
        save,
        remove,
        undo,
      },
    },
  },
  beforeEach: () => {
    canonicalMembership = null;
    readCanonicalMembership.mockClear();
    readCanonicalMembership.mockRejectedValueOnce(
      new Error('Workspace is temporarily unavailable.'),
    );
    saveCanonicalMembership.mockClear();
    saveCanonicalMembership.mockRejectedValueOnce(
      new Error('The saved public page belongs to a different game'),
    );
    removeCanonicalMembership.mockClear();
    undoCanonicalMembership.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: first.title })).toBeVisible();
    const section = canvas.getByRole('region', { name: 'Library membership' });
    const panel = within(section);
    await expect(saveCanonicalMembership).not.toHaveBeenCalled();
    const retry = await panel.findByRole('button', { name: 'Retry Library membership' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByText('Add to Library')).toBeVisible();
    await expect(section).toHaveFocus();
    await userEvent.click(panel.getByText('Add to Library'));
    await fireEvent.change(panel.getByLabelText('Game page capture date and time (UTC)'), {
      target: { value: '2026-12-04T14:00' },
    });
    const add = panel.getByRole('button', { name: 'Choose game page and save' });
    add.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('alert')).toHaveTextContent('belongs to a different game');
    await expect(panel.queryByRole('button', { name: 'In Library' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByText('Added to Library.')).toBeVisible();
    await expect(saveCanonicalMembership).toHaveBeenLastCalledWith(
      first.gameId,
      '2026-12-04T14:00:00Z',
    );
    await expect(section).toHaveFocus();

    const current = panel.getByRole('button', { name: 'In Library' });
    await userEvent.click(current);
    await userEvent.click(panel.getByRole('button', { name: 'Keep in Library' }));
    await expect(removeCanonicalMembership).not.toHaveBeenCalled();
    await expect(current).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    const removeFromGame = panel.getByRole('button', { name: 'Remove from Library' });
    removeFromGame.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByText('Removed from Library.')).toBeVisible();
    await expect(removeCanonicalMembership).toHaveBeenCalledWith(first.gameId, first.savedAt);
    await expect(canvas.getByRole('heading', { name: first.title })).toBeVisible();

    await userEvent.click(panel.getByRole('button', { name: 'Undo removal' }));
    await expect(await panel.findByText('Restored to Library.')).toBeVisible();
    await expect(undoCanonicalMembership).toHaveBeenCalledWith(first.gameId, receipt);
    await userEvent.click(canvas.getByRole('link', { name: 'Open Library' }));
    await expect(await canvas.findByRole('link', { name: first.title })).toBeVisible();
  },
};

type Shelves = NonNullable<ApplicationClient['manualShelves']>;
const earlierShelf = { shelfId: 'a'.repeat(32), name: 'Earlier shelf' };
const changedShelf = { shelfId: 'b'.repeat(32), name: 'Recently archived shelf' };
const targetShelf = { shelfId: 'd'.repeat(32), name: 'For later' };
let shelfArchivedDuringChoice = false;
let gameAddedToShelf = false;
let gameStillInLibrary = true;
let rejectShelfRefresh = false;
let completeShelfAdd: (() => void) | undefined;
const addSavedGameToShelf = fn<Shelves['addGame']>(async (shelfId) => {
  if (!gameStillInLibrary) {
    throw new ApplicationError({
      code: 'invalid_ra_library_shelf',
      message: 'Save this game to Library before adding it to a shelf',
    });
  }
  if (shelfId === changedShelf.shelfId) {
    shelfArchivedDuringChoice = true;
    throw new ApplicationError({
      code: 'invalid_ra_library_shelf',
      message: 'This shelf could not be found in the selected workspace',
    });
  }
  if (gameAddedToShelf) return false;
  return new Promise((resolve) => {
    completeShelfAdd = () => {
      gameAddedToShelf = true;
      resolve(true);
    };
  });
});

export const AddsASavedGameToAManualShelf: Story = {
  args: {
    initialEntry: `/game/${first.gameId}`,
    client: {
      ...savedGameClient,
      savedGameMembership: {
        read: async () => ({ ...first, inLibrary: gameStillInLibrary }),
        save: saveCanonicalMembership,
        remove: removeCanonicalMembership,
        undo: undoCanonicalMembership,
      },
      manualShelves: {
        create: async () => earlierShelf,
        notes: null,
        addGame: addSavedGameToShelf,
        moveGame: async () => {
          throw new Error('Moving games is unavailable in this scenario.');
        },
        undoRemoveGame: async () => {
          throw new Error('Undoing removal is unavailable in this scenario.');
        },
        removeGame: async () => {
          throw new Error('Removing games is unavailable in this scenario.');
        },
        rename: async () => {
          throw new Error('Renaming shelves is unavailable in this scenario.');
        },
        list: async (after, archived) => {
          if (rejectShelfRefresh) {
            rejectShelfRefresh = false;
            throw new Error('The saved shelves could not refresh.');
          }
          return archived
            ? { shelves: shelfArchivedDuringChoice ? [changedShelf] : [], nextAfterShelfId: null }
            : after
              ? {
                  shelves: shelfArchivedDuringChoice ? [targetShelf] : [changedShelf, targetShelf],
                  nextAfterShelfId: null,
                }
              : { shelves: [earlierShelf], nextAfterShelfId: earlierShelf.shelfId };
        },
        games: async () => ({
          shelf: targetShelf,
          games: gameAddedToShelf
            ? [{ gameId: first.gameId, title: first.title, inLibrary: true }]
            : [],
          nextAfterPosition: null,
        }),
        archive: async () => false,
        restore: async () => false,
        checklistSource: async () => null,
      },
    },
  },
  beforeEach: () => {
    shelfArchivedDuringChoice = false;
    gameAddedToShelf = false;
    gameStillInLibrary = true;
    rejectShelfRefresh = false;
    completeShelfAdd = undefined;
    addSavedGameToShelf.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const membership = await canvas.findByRole('region', { name: 'Library membership' });
    const panel = within(membership);
    const open = await panel.findByRole('button', { name: 'Add to shelf' });
    open.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('button', { name: 'Add game' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(await panel.findByRole('button', { name: 'Next page' }));
    const choices = await panel.findByRole('combobox', { name: 'Manual shelf' });
    await userEvent.selectOptions(choices, changedShelf.shelfId);
    await userEvent.click(panel.getByRole('button', { name: 'Add game' }));
    await expect(await panel.findByRole('alert')).toHaveTextContent(
      'This shelf could not be found',
    );
    await expect(choices).toHaveValue(changedShelf.shelfId);
    rejectShelfRefresh = true;
    await userEvent.click(panel.getByRole('button', { name: 'Reload shelves' }));
    await expect(membership).toHaveFocus();
    await expect(await panel.findByText(/Showing the last loaded choices/)).toBeVisible();
    await expect(choices).toHaveValue('');
    await expect(panel.getByRole('option', { name: changedShelf.name })).toBeInTheDocument();
    await expect(panel.getByRole('button', { name: 'Previous page' })).toBeEnabled();
    await userEvent.click(panel.getByRole('button', { name: 'Reload shelves' }));
    await waitFor(() =>
      expect(panel.queryByRole('option', { name: changedShelf.name })).not.toBeInTheDocument(),
    );
    await userEvent.selectOptions(choices, targetShelf.shelfId);
    const submit = panel.getByRole('button', { name: 'Add game' });
    submit.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('button', { name: 'Adding game…' })).toBeVisible();
    await userEvent.click(open);
    await expect(panel.queryByRole('combobox', { name: 'Manual shelf' })).toBeNull();
    await userEvent.click(open);
    await expect(panel.getByRole('button', { name: 'Adding game…' })).toBeVisible();
    completeShelfAdd?.();
    await expect(await panel.findByText(`Added to ${targetShelf.name}.`)).toBeVisible();
    await expect(addSavedGameToShelf.mock.lastCall?.slice(0, 2)).toEqual([
      targetShelf.shelfId,
      first.gameId,
    ]);
    await expect(open).toHaveFocus();
    submit.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByText(`Already on ${targetShelf.name}.`)).toBeVisible();
    await userEvent.click(panel.getByRole('link', { name: 'Open shelf' }));
    const shelf = within(await canvas.findByRole('region', { name: targetShelf.name }));
    await expect(await shelf.findByRole('link', { name: first.title })).toHaveAttribute(
      'href',
      `/game/${first.gameId}`,
    );
  },
};

export const RecoversFromARemovedGameDuringShelfChoice: Story = {
  ...AddsASavedGameToAManualShelf,
  play: async ({ canvas, userEvent }) => {
    const membership = await canvas.findByRole('region', { name: 'Library membership' });
    const panel = within(membership);
    await userEvent.click(await panel.findByRole('button', { name: 'Add to shelf' }));
    const choices = await panel.findByRole('combobox', { name: 'Manual shelf' });
    await userEvent.selectOptions(choices, earlierShelf.shelfId);
    gameStillInLibrary = false;
    await userEvent.click(panel.getByRole('button', { name: 'Add game' }));
    await expect(await panel.findByRole('alert')).toHaveTextContent('Save this game to Library');
    await userEvent.click(panel.getByRole('button', { name: 'Reload shelves' }));
    await expect(await panel.findByText('Add to Library', { exact: true })).toBeVisible();
    await expect(panel.queryByRole('button', { name: 'In Library' })).toBeNull();
    await expect(panel.queryByRole('button', { name: 'Add to shelf' })).toBeNull();
    await expect(membership).toHaveFocus();
    await expect(gameAddedToShelf).toBe(false);
  },
};
