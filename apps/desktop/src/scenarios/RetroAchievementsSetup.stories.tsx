import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';
import {
  notificationDefaults,
  notifications,
  resetNotificationProfiles,
  saveNotification,
  storeNotification,
} from './notification-profiles.fixture';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/retroachievements' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type Credentials = NonNullable<ApplicationClient['retroAchievementsCredentials']>;
type LaunchModePreference = NonNullable<ApplicationClient['launchModePreference']>;

let savedMode: Parameters<LaunchModePreference['save']>[1] = null;
const readMode = fn<LaunchModePreference['read']>(async (gameId) => ({
  gameId,
  workspaceDefault: savedMode,
  gameOverride: null,
  preferredMode: savedMode,
}));
const saveMode = fn<LaunchModePreference['save']>(async (_gameId, mode) => {
  savedMode = mode;
});
const desktopFixture = createFixtureClient('default-launch-mode', emptyLibrary);

const gameChecklistLink =
  'https://retroachievements.org/user/Example/game-checklist?' +
  new URLSearchParams({ list: `First: group:${Array(29).fill('42').join(',')}|Second:7-105,7,7` });
const achievementChecklistLink =
  'https://retroachievements.org/user/Example/achievement-checklist?list=Practice:31,31,433';
const previewChecklist = fn<NonNullable<ApplicationClient['previewRaChecklistLink']>>(
  async (link) => {
    if (link === achievementChecklistLink) {
      return {
        kind: 'achievement',
        targetAccount: 'Example',
        groups: [
          {
            heading: 'Practice',
            references: [31, 31, 433].map((achievementId) => ({
              kind: 'achievement',
              achievementId,
            })),
          },
        ],
      };
    }
    if (link === gameChecklistLink) {
      return {
        kind: 'game',
        targetAccount: 'Example',
        groups: [
          {
            heading: 'First: group',
            references: Array.from({ length: 29 }, () => ({ kind: 'game', gameId: 42 })),
          },
          {
            heading: 'Second',
            references: [
              { kind: 'game_set', gameId: 7, setId: 105 },
              { kind: 'game', gameId: 7 },
              { kind: 'game', gameId: 7 },
            ],
          },
        ],
      };
    }
    throw new ApplicationError({
      code: 'invalid_ra_checklist_link',
      message: 'Choose a RetroAchievements game or achievement checklist link',
    });
  },
);

export const PreviewChecklistLinksWithoutAProgressProfile: Story = {
  args: {
    client: {
      ...desktopFixture,
      readCapabilities: async () => ({
        ...(await desktopFixture.readCapabilities()),
        localInventory: true,
      }),
      previewRaChecklistLink: previewChecklist,
    },
  },
  beforeEach: () => {
    previewChecklist.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const input = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    input.focus();
    await userEvent.paste('https://example.invalid/user/Example/game-checklist?list=42');
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('alert')).toHaveTextContent(
      'Choose a RetroAchievements game or achievement checklist link',
    );
    await expect(input).toHaveAttribute('aria-invalid', 'true');
    await expect(input).toHaveFocus();
    await expect(input).toHaveValue('https://example.invalid/user/Example/game-checklist?list=42');
    await userEvent.clear(input);
    await userEvent.paste(gameChecklistLink);
    previewChecklist.mockRejectedValueOnce(new Error('Could not read the link. Try again.'));
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('alert')).toHaveTextContent(
      'Could not read the link. Try again.',
    );
    await expect(input).not.toHaveAttribute('aria-invalid');
    await expect(input).toHaveValue(gameChecklistLink);
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('heading', { name: 'First: group' })).toBeVisible();
    await expect(panel.getByRole('status')).toHaveTextContent(
      'Game checklist for Example · 1–30 of 32',
    );
    const items = panel.getAllByRole('listitem');
    await expect(items).toHaveLength(30);
    await expect(items.slice(0, 29).every((item) => item.textContent === 'Game 42')).toBe(true);
    await expect(items[29]).toHaveTextContent('Game 7 · Set 105');
    const next = panel.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(next).toHaveFocus();
    await expect(panel.getByRole('status')).toHaveTextContent(
      'Game checklist for Example · 31–32 of 32',
    );
    await expect(panel.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'Game 7',
      'Game 7',
    ]);
    await expect(panel.getByRole('list')).toHaveAttribute('start', '2');

    await userEvent.clear(input);
    await expect(panel.queryByRole('list')).not.toBeInTheDocument();
    await userEvent.paste(achievementChecklistLink);
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('heading', { name: 'Practice' })).toBeVisible();
    await expect(panel.getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'Achievement 31',
      'Achievement 31',
      'Achievement 433',
    ]);
    await expect(previewChecklist).toHaveBeenLastCalledWith(achievementChecklistLink);
  },
};

type ChecklistRoutes = NonNullable<ApplicationClient['checkRaChecklistSavedRoutes']>;
const routeLink =
  'https://retroachievements.org/user/Example/game-checklist?' +
  new URLSearchParams({
    list: `Known:724-4827,724-4827|Conflicting:724-4827,${Array(27).fill('42').join(',')},763-4827|Unseen:724-9999`,
  });
const knownPair = { kind: 'game_set', gameId: 724, setId: 4827 } as const;
const backingRoute = {
  kind: 'saved',
  backingGameId: 11632,
  capturedAt: '2026-12-06T16:00:00Z',
} as const;
const checkRoutes = fn<ChecklistRoutes>(async (_link, offset) =>
  offset === 0
    ? [
        { pageIndex: 0, status: backingRoute },
        { pageIndex: 1, status: backingRoute },
        { pageIndex: 2, status: { kind: 'ambiguous_group' } },
      ]
    : [
        { pageIndex: 0, status: { kind: 'ambiguous_group' } },
        { pageIndex: 1, status: { kind: 'no_saved_route' } },
      ],
);

export const CheckSavedChecklistRoutesOnTheVisiblePage: Story = {
  args: {
    client: {
      ...desktopFixture,
      readCapabilities: async () => ({
        ...(await desktopFixture.readCapabilities()),
        localInventory: true,
      }),
      previewRaChecklistLink: async () => ({
        kind: 'game',
        targetAccount: 'Example',
        groups: [
          { heading: 'Known', references: [knownPair, knownPair] },
          {
            heading: 'Conflicting',
            references: [
              knownPair,
              ...Array.from({ length: 27 }, () => ({ kind: 'game' as const, gameId: 42 })),
              { ...knownPair, gameId: 763 },
            ],
          },
          { heading: 'Unseen', references: [{ ...knownPair, setId: 9999 }] },
        ],
      }),
      checkRaChecklistSavedRoutes: checkRoutes,
    },
  },
  beforeEach: () => {
    checkRoutes.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const input = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    input.focus();
    await userEvent.paste(routeLink);
    await userEvent.keyboard('{Enter}');
    const action = await panel.findByRole('button', {
      name: 'Check saved set routes on this page',
    });
    await expect(checkRoutes).not.toHaveBeenCalled();
    checkRoutes.mockRejectedValueOnce(new Error('Could not read the saved workspace.'));
    await userEvent.click(action);
    await expect(await panel.findByRole('alert')).toHaveTextContent(
      'Could not read the saved workspace.',
    );
    const retry = panel.getByRole('button', { name: 'Retry saved set routes' });
    await expect(retry).toHaveFocus();
    await userEvent.click(retry);
    await expect(await panel.findAllByText(/Saved backing game 11632/)).toHaveLength(2);
    await expect(
      panel.getByText('This group names more than one game for this set.'),
    ).toBeVisible();
    await expect(checkRoutes).toHaveBeenLastCalledWith(routeLink, 0, 30);

    let finishEarlierCheck: (() => void) | undefined;
    checkRoutes.mockImplementationOnce(
      async () =>
        new Promise((resolve) => {
          finishEarlierCheck = () => resolve([{ pageIndex: 0, status: backingRoute }]);
        }),
    );
    await userEvent.click(action);
    await userEvent.click(panel.getByRole('button', { name: 'Next page' }));
    await expect(panel.queryByText(/Saved backing game/)).not.toBeInTheDocument();
    await userEvent.click(
      panel.getByRole('button', { name: 'Check saved set routes on this page' }),
    );
    await expect(await panel.findByText('No saved route for this game and set.')).toBeVisible();
    finishEarlierCheck?.();
    await expect(
      panel.getByText('This group names more than one game for this set.'),
    ).toBeVisible();
    await expect(panel.queryByText(/Saved backing game/)).not.toBeInTheDocument();
    await expect(checkRoutes).toHaveBeenLastCalledWith(routeLink, 30, 30);
    await userEvent.clear(input);
    await expect(panel.queryByRole('list')).not.toBeInTheDocument();
  },
};

type AdoptChecklist = NonNullable<ApplicationClient['adoptRaGameChecklist']>;
const adoptedShelf = { shelfId: 'b'.repeat(32), name: 'Weekend shelf' };
const adoption = { shelf: adoptedShelf, archived: false };
const adoptChecklist = fn<AdoptChecklist>(async (name) => {
  if (name.length > 120) {
    throw new ApplicationError({
      code: 'invalid_ra_library_shelf',
      message: 'Choose a shelf name of 1 to 120 characters without control characters',
    });
  }
  return adoption;
});

const shelfFixture: NonNullable<ApplicationClient['manualShelves']> = {
  notes: null,
  addGame: async () => {
    throw new Error('Adding games is unavailable in this scenario.');
  },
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
  create: async () => {
    throw new Error('Shelf creation is unavailable in this scenario.');
  },
  checklistSource: async () => null,
  restore: async () => false,
  archive: async () => false,
  list: async () => ({ shelves: [adoptedShelf], nextAfterShelfId: null }),
  games: async () => ({
    shelf: adoptedShelf,
    games: [{ gameId: 42, title: 'A saved game', inLibrary: true }],
    nextAfterPosition: null,
  }),
};

const adoptionClient: ApplicationClient = {
  ...desktopFixture,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await desktopFixture.readCapabilities()),
    localInventory: true,
  }),
  previewRaChecklistLink: previewChecklist,
  adoptRaGameChecklist: adoptChecklist,
  manualShelves: shelfFixture,
};

export const SaveAPreviewedChecklistAsAManualShelf: Story = {
  args: { client: adoptionClient },
  beforeEach: () => {
    previewChecklist.mockReset();
    adoptChecklist.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const link = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    await expect(panel.queryByRole('button', { name: 'Save as a manual shelf' })).toBeNull();
    link.focus();
    await userEvent.paste(gameChecklistLink);
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await panel.findByRole('button', { name: 'Save as a manual shelf' }));
    await expect(adoptChecklist).not.toHaveBeenCalled();
    const name = panel.getByRole('textbox', { name: 'Shelf name' });
    const save = panel.getByRole('button', { name: 'Save checklist to shelf' });
    await expect(save).toHaveAttribute('aria-disabled', 'true');
    name.focus();
    await userEvent.paste('x'.repeat(121));
    await userEvent.click(save);
    await expect(await panel.findByRole('alert')).toHaveTextContent('1 to 120 characters');
    await expect(name).toHaveAttribute('aria-invalid', 'true');
    await expect(name).toHaveFocus();

    await userEvent.clear(name);
    await userEvent.paste(adoptedShelf.name);
    adoptChecklist.mockRejectedValueOnce(new Error('The workspace could not be saved. Try again.'));
    await userEvent.click(save);
    await expect(await panel.findByRole('alert')).toHaveTextContent(
      'The workspace could not be saved.',
    );
    await expect(name).not.toHaveAttribute('aria-invalid');
    await expect(name).toHaveValue(adoptedShelf.name);
    let finishSave: (() => void) | undefined;
    adoptChecklist.mockImplementationOnce(
      async () =>
        new Promise((resolve) => {
          finishSave = () => resolve(adoption);
        }),
    );
    await userEvent.click(save);
    await expect(name).toHaveAttribute('readonly');
    await expect(link).toHaveAttribute('readonly');
    await expect(save).toHaveAttribute('aria-disabled', 'true');
    await expect(adoptChecklist).toHaveBeenLastCalledWith(adoptedShelf.name, gameChecklistLink);
    finishSave?.();
    const open = await panel.findByRole('link', { name: 'Open shelf' });
    await userEvent.click(open);
    const shelf = within(await canvas.findByRole('region', { name: adoptedShelf.name }));
    await expect(await shelf.findByRole('link', { name: 'A saved game' })).toHaveAttribute(
      'href',
      '/game/42',
    );
  },
};

export const KeepAchievementChecklistAdoptionUnavailable: Story = {
  args: { client: adoptionClient },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const input = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    input.focus();
    await userEvent.paste(achievementChecklistLink);
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('heading', { name: 'Practice' })).toBeVisible();
    await expect(panel.queryByRole('button', { name: 'Save as a manual shelf' })).toBeNull();
  },
};

export const KeepAnArchivedAdoptionArchived: Story = {
  args: {
    client: {
      ...adoptionClient,
      adoptRaGameChecklist: async () => ({ shelf: adoptedShelf, archived: true }),
    },
  },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const link = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    link.focus();
    await userEvent.paste(gameChecklistLink);
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await panel.findByRole('button', { name: 'Save as a manual shelf' }));
    const name = panel.getByRole('textbox', { name: 'Shelf name' });
    name.focus();
    await userEvent.paste(adoptedShelf.name);
    await userEvent.keyboard('{Enter}');
    await expect(
      await panel.findByText(/Checklist already saved to the archived shelf/),
    ).toHaveTextContent(adoptedShelf.name);
    await expect(panel.queryByRole('link', { name: 'Open shelf' })).not.toBeInTheDocument();
  },
};

let finishLeavingSave: (() => void) | undefined;
let shelfCommitted = false;

export const RefreshOpenManualShelvesAfterAdoption: Story = {
  args: {
    client: {
      ...adoptionClient,
      adoptRaGameChecklist: async () =>
        new Promise((resolve) => {
          finishLeavingSave = () => {
            shelfCommitted = true;
            resolve(adoption);
          };
        }),
      manualShelves: {
        ...shelfFixture,
        list: async () => ({
          shelves: shelfCommitted ? [adoptedShelf] : [],
          nextAfterShelfId: null,
        }),
      },
    },
  },
  beforeEach: () => {
    shelfCommitted = false;
    finishLeavingSave = undefined;
  },
  play: async ({ canvas, userEvent }) => {
    const panel = within(await canvas.findByRole('region', { name: 'Preview a checklist link' }));
    const link = panel.getByRole('textbox', { name: 'RetroAchievements checklist link' });
    link.focus();
    await userEvent.paste(gameChecklistLink);
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await panel.findByRole('button', { name: 'Save as a manual shelf' }));
    const name = panel.getByRole('textbox', { name: 'Shelf name' });
    name.focus();
    await userEvent.paste(adoptedShelf.name);
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('button', { name: 'Saving shelf…' })).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: /^Library$/ }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Manual shelves' }));
    await expect(await canvas.findByText('No saved manual shelves.')).toBeVisible();
    finishLeavingSave?.();
    await expect(await canvas.findByRole('button', { name: adoptedShelf.name })).toBeVisible();
  },
};

export const ChangePreferredLaunchModeWhileSignedOut: Story = {
  args: {
    client: {
      ...desktopFixture,
      readCapabilities: async () => ({
        ...(await desktopFixture.readCapabilities()),
        localInventory: true,
      }),
      launchModePreference: { read: readMode, save: saveMode },
    },
  },
  beforeEach: () => {
    savedMode = null;
    readMode.mockClear();
    readMode.mockRejectedValueOnce(new Error('The workspace could not be read.'));
    saveMode.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const select = await canvas.findByRole('combobox', { name: 'Default launch mode' });
    await expect(await canvas.findByText(/The workspace could not be read/)).toBeVisible();
    await expect(select).toBeDisabled();
    await expect(select).toHaveDisplayValue('Unavailable');
    await userEvent.click(canvas.getByRole('button', { name: 'Check launch mode again' }));
    await expect(select).toBeEnabled();
    await expect(select).toHaveDisplayValue('No preference');
    await expect(canvas.getByText(/Temporary RetroArch play runs with tracking off/)).toBeVisible();

    await userEvent.selectOptions(select, 'hardcore');
    await expect(await canvas.findByText('Default launch mode saved.')).toBeVisible();
    await expect(select).toHaveValue('hardcore');

    saveMode.mockRejectedValueOnce(new Error('The workspace could not be written.'));
    await userEvent.selectOptions(select, 'casual');
    await expect(await canvas.findByText('The workspace could not be written.')).toBeVisible();
    await expect(select).toHaveValue('hardcore');
    await userEvent.selectOptions(select, 'casual');
    await expect(await canvas.findByText('Default launch mode saved.')).toBeVisible();
    await expect(select).toHaveValue('casual');

    await userEvent.selectOptions(select, 'unset');
    await expect(await canvas.findByText('Default launch mode cleared.')).toBeVisible();
    await expect(select).toHaveValue('unset');
    await expect(saveMode.mock.calls).toEqual([
      [null, 'hardcore'],
      [null, 'casual'],
      [null, 'casual'],
      [null, null],
    ]);
    await expect(canvas.queryByLabelText('Web API key')).not.toBeInTheDocument();
  },
};

const invalidKey = 'spaces are invalid';
const rejectedInput = fn<(matchesExpected: boolean) => void>();
const store: Credentials['store'] = async (key) => {
  rejectedInput(key === invalidKey);
  throw new ApplicationError({
    code: 'invalid_credential_input',
    message: 'Enter one Web API key without spaces or line breaks',
  });
};
const remove = fn<Credentials['remove']>(async () => 'absent');
const fixture = createFixtureClient('ra-key-setup', emptyLibrary);
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    raWebApiCredentials: true,
  }),
  retroAchievementsCredentials: { status: async () => 'stored', store, remove },
};

export const RejectedReplacementPreservesStoredKey: Story = {
  args: { client },
  beforeEach: () => {
    rejectedInput.mockClear();
    remove.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('A key is stored on this device.')).toBeVisible();
    const field = canvas.getByLabelText('New Web API key');
    await expect(field).toHaveAttribute('type', 'password');
    await expect(field).toHaveValue('');
    field.focus();
    await userEvent.paste(invalidKey);
    canvas.getByRole('button', { name: 'Save key' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Enter one Web API key without spaces or line breaks'),
    ).toBeVisible();
    await expect(field).toHaveAttribute('aria-invalid', 'true');
    await expect(field).toHaveValue('');
    await expect(field).toHaveFocus();
    await expect(rejectedInput).toHaveBeenCalledTimes(1);
    await expect(rejectedInput).toHaveBeenCalledWith(true);
    await expect(canvas.getByText('A key is stored on this device.')).toBeVisible();

    const removeButton = canvas.getByRole('button', { name: 'Remove stored key' });
    removeButton.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Web API key removed.')).toBeVisible();
    await expect(canvas.getByText('No key is stored on this device.')).toBeVisible();
    await expect(remove).toHaveBeenCalledTimes(1);
    await expect(removeButton).toHaveFocus();
  },
};

type Profiles = NonNullable<ApplicationClient['retroAchievementsProfiles']>;
type RaAccountProfile = Awaited<ReturnType<Profiles['find']>>;
const profile: RaAccountProfile = {
  accountUlid: '00000000000000000000000ABC',
  displayName: 'Synthetic progress player',
  hardcorePoints: 190,
  casualPoints: 80,
  rankTracking: 'tracked',
  sourceUrl:
    'https://retroachievements.org/API/API_GetUserProfile.php?u=00000000000000000000000ABC',
  fetchedAt: '2026-12-03T12:00:00Z',
  responseSha256: 'a'.repeat(64),
};
const alternateProfile: RaAccountProfile = {
  ...profile,
  accountUlid: '00000000000000000000000ABD',
  displayName: 'Synthetic alternate player',
  hardcorePoints: 90,
  casualPoints: 110,
  sourceUrl:
    'https://retroachievements.org/API/API_GetUserProfile.php?u=00000000000000000000000ABD',
};
const savedProfiles = [profile, alternateProfile];
let selectedProfile: RaAccountProfile | null = null;
const readSelectedProfile = fn<Profiles['selected']>(async () => selectedProfile);
const selectProfile = fn<Profiles['select']>(async (accountUlid) => {
  const saved = savedProfiles.find((item) => item.accountUlid === accountUlid);
  if (accountUlid !== null && !saved) {
    throw new ApplicationError({
      code: 'invalid_ra_account_identifier',
      message: 'Refresh the RetroAchievements profile before selecting it',
    });
  }
  selectedProfile = saved ?? null;
  return selectedProfile;
});

type TrackedSignIn = NonNullable<ApplicationClient['trackedRetroArchSignIn']>;
let setupPassword: string;
let rejectTrackedSignIn: (error: ApplicationError) => void;
let trackedStatus: Awaited<ReturnType<TrackedSignIn['status']>>;
const trackedSetup =
  fn<(accountUlid: string, username: string, passwordMatches: boolean) => void>();
const removeTrackedSignIn = fn<TrackedSignIn['remove']>(async () => {
  trackedStatus = 'absent';
  return trackedStatus;
});

export const TrackedSignInClearsPasswordAndAllowsRetry: Story = {
  args: {
    client: {
      ...client,
      id: 'tracked-retroarch-sign-in',
      retroAchievementsProfiles: {
        selected: async () => profile,
        find: async () => profile,
        select: async () => profile,
      },
      trackedRetroArchSignIn: {
        status: async () => trackedStatus,
        setUp: (accountUlid, username, password) => {
          trackedSetup(accountUlid, username, password === setupPassword);
          if (trackedSetup.mock.calls.length === 1) {
            return new Promise((_resolve, reject) => {
              rejectTrackedSignIn = reject;
            });
          }
          trackedStatus = 'stored';
          return Promise.resolve(trackedStatus);
        },
        remove: removeTrackedSignIn,
      },
    },
  },
  beforeEach: () => {
    trackedStatus = 'stored';
    setupPassword = crypto.randomUUID();
    trackedSetup.mockClear();
    removeTrackedSignIn.mockClear();
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    const page = within(canvasElement.ownerDocument.body);
    const opener = await canvas.findByRole('button', { name: 'Set up tracked sign-in' });
    await expect(await canvas.findByText('A sign-in is stored on this device.')).toBeVisible();
    await expect(opener).toBeEnabled();
    opener.focus();
    await userEvent.keyboard('{Enter}');
    let dialog = within(await page.findByRole('dialog', { name: 'Set up tracked sign-in' }));
    await waitFor(() => expect(dialog.getByLabelText('RetroAchievements username')).toHaveFocus());
    await userEvent.tab();
    const cancelled = dialog.getByLabelText('RetroAchievements password');
    await expect(cancelled).toHaveFocus();
    await userEvent.paste(setupPassword);
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(opener).toHaveFocus());
    await expect(trackedSetup).not.toHaveBeenCalled();

    await userEvent.keyboard('{Enter}');
    dialog = within(await page.findByRole('dialog', { name: 'Set up tracked sign-in' }));
    const password = dialog.getByLabelText('RetroAchievements password');
    const submit = dialog.getByRole('button', { name: 'Save sign-in' });
    await expect(dialog.getByText(/Synthetic progress player/)).toBeVisible();
    await expect(password).toHaveValue('');
    await expect(password).toHaveAttribute('type', 'password');
    await expect(password).toHaveAttribute('autocomplete', 'off');
    await userEvent.type(dialog.getByLabelText('RetroAchievements username'), 'fixtureUser');
    password.focus();
    await userEvent.paste(setupPassword);
    await userEvent.click(submit);
    await expect(await dialog.findByText('Saving sign-in…')).toBeVisible();
    await expect(password).toHaveValue('');
    await expect(submit).toHaveAttribute('aria-disabled', 'true');
    await userEvent.keyboard('{Enter}');
    await expect(trackedSetup.mock.calls).toEqual([[profile.accountUlid, 'fixtureUser', true]]);

    rejectTrackedSignIn(
      new ApplicationError({
        code: 'ra_login_rejected',
        message: 'RetroAchievements did not accept this username and password. Nothing was stored',
      }),
    );
    await expect(
      await dialog.findByText(/did not accept this username and password/),
    ).toBeVisible();
    await expect(password).toHaveValue('');
    await expect(password).toHaveFocus();
    await userEvent.paste(setupPassword);
    await userEvent.click(submit);
    await expect(await canvas.findByText('Tracked sign-in saved.')).toBeVisible();
    await waitFor(() => expect(opener).toHaveFocus());
    await expect(trackedSetup.mock.calls).toEqual([
      [profile.accountUlid, 'fixtureUser', true],
      [profile.accountUlid, 'fixtureUser', true],
    ]);

    const removeSignIn = canvas.getByRole('button', { name: 'Remove stored sign-in' });
    removeSignIn.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Tracked sign-in removed.')).toBeVisible();
    await expect(canvas.getByText('No sign-in is stored on this device.')).toBeVisible();
    await expect(canvas.getByText('A key is stored on this device.')).toBeVisible();
    await expect(removeTrackedSignIn).toHaveBeenCalledTimes(1);
    await expect(removeSignIn).toHaveFocus();
  },
};

let trackedProfileRefresh: Promise<RaAccountProfile | null> | null;
let finishTrackedProfileRefresh: (() => void) | undefined;
let trackedStatusReads: number;
const trackedSetupAfterProfileChange = fn<TrackedSignIn['setUp']>(async () => {
  trackedProfileRefresh = new Promise((resolve) => {
    finishTrackedProfileRefresh = () => resolve(null);
  });
  throw new ApplicationError({
    code: 'ra_login_profile_changed',
    message:
      'The selected RetroAchievements profile changed. Choose a profile and start setup again',
  });
});

export const RecheckTrackedSignInAndRecoverFromProfileChange: Story = {
  args: {
    client: {
      ...client,
      id: 'tracked-retroarch-sign-in-recovery',
      retroAchievementsProfiles: {
        selected: async () => trackedProfileRefresh ?? profile,
        find: async () => profile,
        select: async () => profile,
      },
      trackedRetroArchSignIn: {
        status: async () => {
          if (trackedStatusReads++ === 0) throw new Error('The credential store was unavailable.');
          return 'stored';
        },
        setUp: trackedSetupAfterProfileChange,
        remove: async () => 'absent',
      },
    },
  },
  beforeEach: () => {
    trackedProfileRefresh = null;
    finishTrackedProfileRefresh = undefined;
    trackedStatusReads = 0;
    trackedSetupAfterProfileChange.mockClear();
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    const check = await canvas.findByRole('button', { name: 'Check sign-in status again' });
    check.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('A sign-in is stored on this device.')).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Tracked RetroArch sign-in' })).toHaveFocus();
    const opener = canvas.getByRole('button', { name: 'Set up tracked sign-in' });
    await userEvent.click(opener);
    const page = within(canvasElement.ownerDocument.body);
    const dialog = within(await page.findByRole('dialog', { name: 'Set up tracked sign-in' }));
    await userEvent.type(dialog.getByLabelText('RetroAchievements username'), 'fixtureUser');
    const password = dialog.getByLabelText('RetroAchievements password');
    password.focus();
    await userEvent.paste(crypto.randomUUID());
    const submit = dialog.getByRole('button', { name: 'Save sign-in' });
    await userEvent.keyboard('{Enter}');
    const dismiss = await dialog.findByRole('button', { name: 'Close' });
    await waitFor(() => expect(dismiss).toHaveFocus());
    await expect(password).toHaveValue('');
    await expect(submit).toHaveAttribute('aria-disabled', 'true');
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(opener).toHaveFocus());
    await expect(opener).toHaveAttribute('aria-disabled', 'true');
    await userEvent.keyboard('{Enter}');
    await waitFor(() =>
      expect(page.queryByRole('dialog', { name: 'Set up tracked sign-in' })).toBeNull(),
    );
    finishTrackedProfileRefresh?.();
    await expect(
      await canvas.findByText(/The selected RetroAchievements profile changed/),
    ).toBeVisible();
    await expect(canvas.getByText('Choose a Library progress profile above.')).toBeVisible();
    await expect(opener).toHaveAttribute('aria-disabled', 'true');
    await expect(canvas.getByText('A sign-in is stored on this device.')).toBeVisible();
    await expect(trackedSetupAfterProfileChange).toHaveBeenCalledTimes(1);
  },
};

export const ChooseLibraryProgressProfile: Story = {
  args: {
    client: {
      ...client,
      retroAchievementsCredentials: { status: async () => 'absent', store, remove },
      retroAchievementsProfiles: {
        selected: readSelectedProfile,
        find: async (identifier) => {
          const saved = savedProfiles.find((item) => item.accountUlid === identifier);
          if (saved) return saved;
          throw new ApplicationError({
            code: 'ra_web_api_key_missing',
            message: 'No Web API key is stored.',
          });
        },
        select: selectProfile,
      },
    },
  },
  beforeEach: () => {
    selectedProfile = null;
    readSelectedProfile.mockReset();
    readSelectedProfile.mockImplementation(async () => selectedProfile);
    selectProfile.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const username = await canvas.findByRole('textbox', {
      name: 'RetroAchievements username or account ULID',
    });
    await expect(await canvas.findByText('No key is stored on this device.')).toBeVisible();
    await userEvent.type(username, profile.accountUlid);
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic progress player')).toBeVisible();
    await expect(canvas.getByText('No profile is selected.')).toBeVisible();
    await expect(selectProfile).not.toHaveBeenCalled();
    const useProfile = canvas.getByRole('button', { name: 'Use for Library progress' });
    useProfile.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Library progress profile selected.')).toBeVisible();
    await expect(selectProfile).toHaveBeenCalledWith(profile.accountUlid);
    await expect(useProfile).toHaveFocus();

    readSelectedProfile.mockRejectedValueOnce(new Error('The workspace could not be read.'));
    await userEvent.clear(username);
    await userEvent.type(username, alternateProfile.accountUlid);
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic alternate player')).toBeVisible();
    await expect(await canvas.findByText(/Showing the last saved result/)).toBeVisible();
    await expect(canvas.getByText('Synthetic progress player')).toBeVisible();
    await expect(canvas.queryByText('Library progress profile selected.')).not.toBeInTheDocument();
    await expect(selectProfile).toHaveBeenCalledTimes(1);
    const reload = canvas.getByRole('button', { name: 'Reload profile' });
    reload.focus();
    await userEvent.keyboard('{Enter}');
    await expect(canvas.getByRole('heading', { name: 'Library progress profile' })).toHaveFocus();

    await userEvent.clear(username);
    await userEvent.type(username, 'UnknownFixturePlayer');
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText(
        'Save a Web API key below to look up a profile on RetroAchievements.',
      ),
    ).toBeVisible();
    await expect(canvas.getByText('Synthetic progress player')).toBeVisible();
    await expect(selectProfile).toHaveBeenCalledTimes(1);

    await userEvent.clear(username);
    await userEvent.type(username, alternateProfile.accountUlid);
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic alternate player')).toBeVisible();
    const switchProfile = canvas.getByRole('button', { name: 'Use for Library progress' });
    switchProfile.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Library progress profile selected.')).toBeVisible();
    await expect(selectProfile).toHaveBeenLastCalledWith(alternateProfile.accountUlid);
    await expect(canvas.queryByText('Synthetic progress player')).not.toBeInTheDocument();

    const clear = canvas.getByRole('button', { name: 'Clear selected profile' });
    clear.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('No profile is selected.')).toBeVisible();
    await expect(selectProfile).toHaveBeenLastCalledWith(null);
    await expect(clear).toHaveFocus();
  },
};

export const KeepNotificationProfilesPerScope: Story = {
  args: {
    client: {
      ...desktopFixture,
      readCapabilities: async () => ({
        ...(await desktopFixture.readCapabilities()),
        localInventory: true,
      }),
      notificationProfiles: notifications,
    },
  },
  beforeEach: resetNotificationProfiles,
  play: async ({ canvas, userEvent }) => {
    const section = within(
      await canvas.findByRole('region', { name: 'Achievement notifications' }),
    );
    await expect(section.getByText(/does not apply them to an emulator/)).toBeVisible();
    await expect(await section.findByText('No notification profiles are saved.')).toBeVisible();
    const effective = (name: string) =>
      section.getByText(name, { selector: 'dt' }).nextElementSibling;
    const placement = () => effective('Placement');
    await expect(placement()).toHaveTextContent('Bottom right · Default');

    // A preset fills the content choices; placement stays as chosen in the draft.
    await userEvent.click(section.getByRole('button', { name: 'Create profile' }));
    await expect(section.getByRole('heading', { name: 'Draft for Everywhere' })).toHaveFocus();
    await userEvent.selectOptions(section.getByRole('combobox', { name: 'Placement' }), 'top_left');
    // Choosing a preset changes nothing until it is applied.
    const presetField = await section.findByRole('combobox', { name: 'Preset' });
    await expect(presetField).toBeEnabled();
    await userEvent.selectOptions(presetField, 'quiet_story');
    await expect(section.getByRole('combobox', { name: 'Sound' })).toHaveValue('inherit');
    await userEvent.click(section.getByRole('button', { name: 'Fill from preset' }));
    await expect(section.getByRole('combobox', { name: 'Sound' })).toHaveValue('false');
    await expect(section.getByText(/Filled the draft from Quiet story/)).toBeVisible();
    await expect(section.getByRole('combobox', { name: 'Placement' })).toHaveValue('top_left');
    await userEvent.click(section.getByRole('button', { name: 'Save profile' }));
    await expect(await section.findByText('Notification profile saved.')).toBeVisible();
    await expect(section.getByRole('button', { name: 'Edit profile' })).toHaveFocus();
    await expect(placement()).toHaveTextContent('Top left · Everywhere profile');

    // A device inherits Everywhere until it sets its own choice.
    await userEvent.type(section.getByRole('textbox', { name: 'Device name' }), 'Handheld');
    await userEvent.click(section.getByRole('button', { name: 'Open profile' }));
    await expect(await section.findByRole('heading', { name: 'Device Handheld' })).toBeVisible();
    await expect(placement()).toHaveTextContent('Top left · Everywhere profile');
    // Unsubmitted scope text is replaced by the open profile's scope when a draft starts.
    await userEvent.type(section.getByRole('textbox', { name: 'RetroAchievements game ID' }), '5');
    await userEvent.click(await section.findByRole('button', { name: 'Create profile' }));
    await expect(section.getByRole('textbox', { name: 'RetroAchievements game ID' })).toHaveValue(
      '',
    );
    await expect(section.getByRole('textbox', { name: 'Device name' })).toHaveValue('Handheld');
    await userEvent.selectOptions(section.getByRole('combobox', { name: 'Size' }), 'large');
    // Another window saves this device first, so the draft is refused and kept.
    storeNotification(null, 'Handheld', { ...notificationDefaults, size: 'small' });
    await userEvent.click(section.getByRole('button', { name: 'Save profile' }));
    await expect(await section.findByText(/your draft was not saved/)).toBeVisible();
    await expect(section.getByRole('combobox', { name: 'Size' })).toHaveValue('large');
    await expect(effective('Size')).toHaveTextContent('Small · Device profile');
    await userEvent.click(section.getByRole('button', { name: 'Cancel' }));
    await expect(section.getByRole('button', { name: 'Edit profile' })).toHaveFocus();

    // Removing the device profile restores inheritance.
    await userEvent.click(await section.findByRole('button', { name: 'Remove profile' }));
    await expect(await section.findByText(/Profile removed/)).toBeVisible();
    await expect(effective('Size')).toHaveTextContent('Medium · Default');
    await userEvent.click(await section.findByRole('button', { name: 'Everywhere' }));
    await expect(await section.findByRole('heading', { name: 'Everywhere' })).toBeVisible();
    await expect(section.getByRole('textbox', { name: 'Device name' })).toHaveValue('');
    await expect(saveNotification.mock.calls.map((call) => call[1])).toEqual([
      null,
      'Handheld',
      'Handheld',
    ]);
  },
};
