import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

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
