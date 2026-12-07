import type { LibraryEntry, LibrarySnapshot, RaGameOwner, RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { focusManager } from '@tanstack/react-query';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fireEvent, fn, waitFor, within } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { fixtureLibraryReads } from '../lib/fixture-library';
import {
  GAME_BOY_ADVANCE_SYSTEM_ID,
  GAME_BOY_COLOR_SYSTEM_ID,
  GAME_BOY_SYSTEM_ID,
  type RetroArchPlayTarget,
} from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import {
  createLibraryScenario,
  createScanActivityScenario,
  fixtureScanReport,
  unavailableAchievementDates,
} from './library-scenarios';
import { confirmRetroArchLaunch, findRetroArchLaunchReview } from './retroarch-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type RetroAchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;

const copyId = 'sample-2';
const systemId = 7;
const owningGameId = 910000002;
const accountUlid = '00000000000000000000000ABC';
const observedAt = '2026-12-03T12:00:00Z';
const observation = {
  raHash: 'e'.repeat(32),
  fileSha256: '2'.repeat(64),
  engineVersion: 'fixture',
  readerVersion: 'fixture',
  validatorVersion: 'fixture',
  observedAt,
};
const compatible = {
  copyId,
  systemId,
  observation,
  state: 'listed_compatible',
  listing: {
    title: 'Synthetic Orbit Runner',
    pageGameId: 910000001,
    sourceUrl: 'https://retroachievements.org/game/910000001/hashes',
    capturedAt: observedAt,
    captureSha256: 'a'.repeat(64),
    labels: [],
  },
} satisfies RaIdentity;
const indexedGame = {
  gameId: owningGameId,
  title: 'Synthetic Orbit Runner base game',
  publishedAchievements: 3,
  achievementsModifiedAt: null,
  iconPath: null,
  sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=1',
  capturedAt: observedAt,
  captureSha256: 'b'.repeat(64),
  sourceKind: 'web_api',
} satisfies RaGameOwner;

let checked = false;
let readUnavailable = false;
const savedProgress = {
  accountUlid,
  displayName: 'Synthetic player',
  progress: {
    accountUlid,
    gameId: owningGameId,
    systemId,
    title: 'Synthetic Orbit Runner base game',
    publishedAchievements: 3,
    unlockedAchievements: 3,
    hardcoreUnlocks: 2,
    highestAward: { kind: 'beaten_casual', awardedAt: observedAt },
    sourceUrl: `https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=${owningGameId}&u=${accountUlid}&a=1`,
    fetchedAt: observedAt,
    responseSha256: 'c'.repeat(64),
  },
} satisfies NonNullable<Awaited<ReturnType<RetroAchievementsClient['readProgress']>>>;
const readProgress = fn<RetroAchievementsClient['readProgress']>(async () => savedProgress);
const refreshProgress = fn<RetroAchievementsClient['refreshProgress']>(async () => {});
const check = fn<RetroAchievementsClient['check']>(async (copy, system) => {
  if (checked) {
    return {
      probe: { copyId: copy, systemId: system, result: { state: 'copy_changed' } },
      identity: null,
    };
  }
  checked = true;
  return {
    probe: {
      copyId: copy,
      systemId: system,
      result: {
        state: 'computed',
        raHash: observation.raHash,
        fileSha256: observation.fileSha256,
        engineVersion: observation.engineVersion,
        readerVersion: observation.readerVersion,
        validatorVersion: observation.validatorVersion,
      },
    },
    identity: compatible,
  };
});

const progressClient = {
  ...createLibraryScenario('offline'),
  refreshRoot: fn<ApplicationClient['refreshRoot']>(async () => {
    readUnavailable = true;
    throw new Error('The registered folder could not be rescanned.');
  }),
  retroAchievements: {
    read: async (copy, system) => {
      if (copy !== copyId || system !== systemId) {
        return {
          identity: { copyId: copy, systemId: system, observation: null, state: 'unobserved' },
          ownership: { state: 'hash_unavailable' },
        };
      }
      if (readUnavailable) throw new Error('The saved check read is unavailable.');
      return {
        identity: compatible,
        ownership: {
          state: 'matched',
          game: indexedGame,
        },
      };
    },
    readSavedGame: async (gameId) =>
      gameId === owningGameId
        ? {
            gameId,
            title: indexedGame.title,
            sourceUrl: indexedGame.sourceUrl,
            capturedAt: indexedGame.capturedAt,
            captureSha256: indexedGame.captureSha256,
            source: {
              kind: 'game_index',
              captureKind: indexedGame.sourceKind,
              publishedAchievements: indexedGame.publishedAchievements,
            },
          }
        : null,
    check,
    readProgress,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress,
  },
} satisfies ApplicationClient;

function resetProgressScenario() {
  checked = false;
  readUnavailable = false;
  check.mockClear();
  readProgress.mockClear();
  refreshProgress.mockClear();
  progressClient.refreshRoot.mockClear();
}

type SetClient = NonNullable<ApplicationClient['retroAchievementsSets']>;
const setCapture = (gameId: number): Awaited<ReturnType<SetClient['refresh']>> => ({
  gameId,
  sourceUrl: `https://retroachievements.org/api/v2/games/${gameId}?include=achievementSets`,
  capturedAt: observedAt,
  captureSha256: 'b'.repeat(64),
  sourceKind: 'offline_capture',
  sets: [
    { setId: 70, kind: 'base', title: null, publishedAchievements: 3, updatedAt: null },
    {
      setId: 71,
      kind: 'challenge',
      title: 'Synthetic time trial',
      publishedAchievements: 1,
      updatedAt: observedAt,
    },
  ],
});
const readSavedSets = fn<SetClient['read']>(async (gameId) => setCapture(gameId));
const refreshSets = fn<SetClient['refresh']>(async () => {
  throw new ApplicationError({
    code: 'ra_web_api_key_missing',
    message: 'Save a Web API key.',
  });
});

export const SavedSetsRemainVisibleWithoutAProfile: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        raWebApiCredentials: true,
      }),
      retroAchievements: {
        ...progressClient.retroAchievements,
        readProgress: async () => null,
      },
      retroAchievementsSets: { read: readSavedSets, refresh: refreshSets },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    readSavedSets.mockClear();
    refreshSets.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(await canvas.findByRole('region', { name: 'Achievement sets' })).toBeVisible();
    await expect(await canvas.findByText('Synthetic time trial')).toBeVisible();
    await expect(readSavedSets).toHaveBeenCalledWith(owningGameId);
    await expect(readSavedSets).not.toHaveBeenCalledWith(compatible.listing.pageGameId);
    await expect(canvas.getByText(/Imported capture/)).toBeVisible();
    await expect(
      await canvas.findByRole('link', { name: 'Choose a progress profile' }),
    ).toBeVisible();

    const button = canvas.getByRole('button', { name: 'Refresh sets' });
    button.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Could not refresh achievement sets/)).toBeVisible();
    await expect(refreshSets).toHaveBeenCalledWith(owningGameId);
    await expect(canvas.getByText('Synthetic time trial')).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'Manage Web API key' })).toBeVisible();
    await expect(button).toHaveFocus();
  },
};

const readRefreshedSets = fn<SetClient['read']>(async (gameId) => setCapture(gameId));

export const RefreshedSetsSurviveLocalReadFailure: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        raWebApiCredentials: true,
      }),
      retroAchievementsSets: {
        read: readRefreshedSets,
        refresh: async (gameId) => setCapture(gameId),
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    readRefreshedSets.mockReset();
    readRefreshedSets.mockResolvedValueOnce(null);
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(await canvas.findByText('No saved achievement sets for this game.')).toBeVisible();
    readRefreshedSets.mockRejectedValueOnce(new Error('Saved catalog read failed.'));
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh sets' }));
    await expect(await canvas.findByText(/Could not read saved sets/)).toBeVisible();
    await expect(canvas.getByText('Synthetic time trial')).toBeVisible();
    await expect(canvas.queryByText('No saved achievement sets for this game.')).toBeNull();

    const retry = canvas.getByRole('button', { name: 'Reload saved sets' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: 'Achievement sets' })).toHaveFocus();
    await expect(canvas.getByText('Synthetic time trial')).toBeVisible();
  },
};

export const SavedResultAndChangedFile: Story = {
  args: { client: progressClient },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    file.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Indexed RetroAchievements game 910000002')).toBeVisible();
    await expect(canvas.getByText('Index source')).toBeVisible();
    await expect(canvas.getByText(/Web API response/)).toBeVisible();
    await expect(canvas.getByText('Public listing page 910000001')).toBeVisible();
    await expect(await canvas.findByText('Beaten (Casual)')).toBeVisible();
    await expect(canvas.getByText('Synthetic player')).toBeVisible();
    await expect(canvas.getByText('2 of 3')).toBeVisible();
    await expect(readProgress).toHaveBeenCalledWith(owningGameId);
    await expect(readProgress).not.toHaveBeenCalledWith(compatible.listing.pageGameId);
    const reload = canvas.getByRole('button', { name: 'Reload saved progress' });
    let failReload: (() => void) | undefined;
    readProgress.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          failReload = () => reject(new Error('Saved progress is unavailable.'));
        }),
    );
    await userEvent.click(reload);
    try {
      await expect(
        await canvas.findByRole('progressbar', { name: 'Reloading saved progress' }),
      ).toBeVisible();
      await expect(reload).toHaveAttribute('aria-disabled', 'true');
      await expect(canvas.getByText('Beaten (Casual)')).toBeVisible();
    } finally {
      failReload?.();
    }
    await expect(await canvas.findByText(/Couldn’t reload saved progress/)).toBeVisible();
    await expect(canvas.getByText('Beaten (Casual)')).toBeVisible();
    await expect(reload).toHaveFocus();
    readProgress.mockResolvedValueOnce(null);
    await userEvent.click(reload);
    await expect(await canvas.findByText(/Choose a saved profile in RADen/)).toBeVisible();
    await expect(canvas.queryByText('Beaten (Casual)')).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('button', { name: 'Refresh progress' }),
    ).not.toBeInTheDocument();
    await expect(canvas.queryByText('RetroAchievements progress saved.')).not.toBeInTheDocument();
    readProgress.mockRejectedValueOnce(new Error('Saved progress is unavailable.'));
    await userEvent.click(reload);
    await expect(await canvas.findByText(/Couldn’t reload saved progress/)).toBeVisible();
    await expect(canvas.getByText(/Choose a saved profile in RADen/)).toBeVisible();
    readProgress.mockResolvedValueOnce({
      accountUlid,
      displayName: 'Synthetic player',
      progress: null,
    });
    await userEvent.click(reload);
    await expect(await canvas.findByText(/No saved progress for this game/)).toBeVisible();
    const folder = await canvas.findByRole('group', { name: '/example/Games/Console' });
    await userEvent.click(within(folder).getByRole('button', { name: 'Rescan' }));
    await expect(progressClient.refreshRoot).toHaveBeenCalledWith('console');
    await expect(await canvas.findByText(/Couldn’t read the saved check/)).toBeVisible();
    await expect(
      canvas.queryByText('Indexed RetroAchievements game 910000002'),
    ).not.toBeInTheDocument();
    await expect(canvas.queryByText('Public listing page 910000001')).not.toBeInTheDocument();
    await expect(canvas.queryByRole('region', { name: 'Saved progress' })).not.toBeInTheDocument();
    const action = canvas.getByRole('button', { name: 'Check file' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.getByText('Synthetic Orbit Runner')).toBeVisible();
    await expect(
      canvas.getByText(/Couldn’t refresh the saved check. Showing the most recent result/),
    ).toBeVisible();
    await expect(
      canvas.queryByText('Indexed RetroAchievements game 910000002'),
    ).not.toBeInTheDocument();
    await expect(check).toHaveBeenCalledWith(copyId, systemId);
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('File changed. Rescan its folder before checking again.'),
    ).toBeVisible();
    await expect(canvas.queryByText('Listed as compatible')).not.toBeInTheDocument();
    await expect(action).toHaveFocus();
  },
};

const compatibilityGuideLink = 'Read player compatibility testing guidelines';

export const OpensCompatibilityGuidanceFromAnUnmatchedFile: Story = {
  loaders: [
    async () => {
      const history = createMemoryHistory({ initialEntries: ['/library?q=Orbit'] });
      let identity: RaIdentity = {
        copyId,
        systemId,
        observation: null,
        state: 'unobserved',
      };
      const client: ApplicationClient = {
        ...progressClient,
        retroAchievements: {
          ...progressClient.retroAchievements,
          read: async () => ({
            identity,
            ownership: { state: identity.observation ? 'unknown' : 'hash_unavailable' },
          }),
          check: async (copy, system) => {
            identity = { copyId: copy, systemId: system, observation, state: 'unknown' };
            return {
              identity,
              probe: {
                copyId: copy,
                systemId: system,
                result: { state: 'computed', ...observation },
              },
            };
          },
        },
      };
      return { client, history };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      client={loaded.client as ApplicationClient}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    await userEvent.click(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ }));
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    await expect(canvas.queryByRole('link', { name: compatibilityGuideLink })).toBeNull();

    await userEvent.click(canvas.getByRole('button', { name: 'Check file' }));
    await expect(await canvas.findByText('No match in imported public listings')).toBeVisible();
    const guide = await canvas.findByRole('link', { name: compatibilityGuideLink });
    guide.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: 'Player Compatibility Testing' }),
    ).toHaveFocus();
    await expect(
      canvas.getByText(
        'https://docs.retroachievements.org/guidelines/content/player-compatibility-testing.html',
      ),
    ).toBeVisible();

    history.back();
    await expect(
      await canvas.findByRole('heading', { name: 'Orbit Runner.nes', level: 3 }),
    ).toHaveFocus();
    await expect(canvas.getByRole('searchbox', { name: 'Search files' })).toHaveValue('Orbit');
    await expect(await canvas.findByRole('link', { name: compatibilityGuideLink })).toBeVisible();
  },
};

export const KeepsCompatibilityGuidanceOffChangedAndMatchedChecks: Story = {
  loaders: [
    async () => {
      let identity: RaIdentity = { copyId, systemId, observation: null, state: 'copy_changed' };
      const client: ApplicationClient = {
        ...progressClient,
        retroAchievements: {
          ...progressClient.retroAchievements,
          read: async () => ({
            identity,
            ownership: { state: identity.observation ? 'unknown' : 'hash_unavailable' },
          }),
          check: async (copy, system) => {
            identity = compatible;
            return {
              identity,
              probe: {
                copyId: copy,
                systemId: system,
                result: { state: 'computed', ...observation },
              },
            };
          },
        },
      };
      return { client };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ }));
    await expect(
      await canvas.findByText('File changed since its saved check. Check it again.'),
    ).toBeVisible();
    await expect(canvas.queryByRole('link', { name: compatibilityGuideLink })).toBeNull();
    await userEvent.click(canvas.getByRole('button', { name: 'Check file' }));
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.queryByRole('link', { name: compatibilityGuideLink })).toBeNull();
  },
};

const pagedMatchingListings: NonNullable<ApplicationClient['readSavedMatchingListings']> = async (
  system,
  raHash,
  cursor,
) => ({
  systemId: system,
  raHash,
  revision: '1',
  listings: cursor
    ? [
        {
          ...compatible.listing,
          title: 'Another saved listing',
          pageGameId: 910000003,
          sourceUrl: 'https://retroachievements.org/game/910000003/hashes',
        },
      ]
    : [compatible.listing],
  nextCursor: cursor ? null : 'next-listings',
});
const readMatchingListings = fn(pagedMatchingListings);

const ambiguousMatchingIdentity: RetroAchievementsClient['read'] = async (copy, system) => ({
  identity: { copyId: copy, systemId: system, observation, state: 'multiple_listings' },
  ownership: { state: 'unknown' },
});
const readMatchingIdentity = fn(ambiguousMatchingIdentity);

export const ReviewsMatchingListingsAfterACatalogChange: Story = {
  args: {
    client: {
      ...progressClient,
      retroAchievements: {
        ...progressClient.retroAchievements,
        read: readMatchingIdentity,
      },
      readSavedMatchingListings: readMatchingListings,
    },
  },
  beforeEach: () => {
    readMatchingListings.mockReset().mockImplementation(pagedMatchingListings);
    readMatchingIdentity.mockReset().mockImplementation(ambiguousMatchingIdentity);
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(await canvas.findByText('Listed on multiple pages')).toBeVisible();
    await expect(readMatchingListings).not.toHaveBeenCalled();
    await userEvent.click(
      canvas.getByText('View saved matching listings', { selector: 'summary' }),
    );
    const list = await canvas.findByRole('list', { name: 'Saved matching listings' });
    await expect(within(list).getByText(compatible.listing.title)).toBeVisible();
    await expect(readMatchingListings).toHaveBeenCalledWith(systemId, observation.raHash, null);

    readMatchingListings.mockRejectedValueOnce(new Error('Saved listings could not be refreshed.'));
    focusManager.setFocused(false);
    focusManager.setFocused(true);
    try {
      await expect(await canvas.findByText('Saved listings could not be refreshed.')).toBeVisible();
      await expect(within(list).getByText(compatible.listing.title)).toBeVisible();
    } finally {
      focusManager.setFocused(undefined);
    }
    await userEvent.click(canvas.getByRole('button', { name: 'Reload saved listings' }));
    await waitFor(() =>
      expect(canvas.getByRole('button', { name: 'Next page' })).not.toHaveAttribute(
        'aria-disabled',
        'true',
      ),
    );

    readMatchingListings.mockRejectedValueOnce(
      new ApplicationError({ code: 'library_changed', message: 'The saved cursor expired.' }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(
      await canvas.findByText('The library changed. Start again from the first page.'),
    ).toBeVisible();
    await expect(list).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'First page' }));
    await expect(await canvas.findByText('Page 1', { selector: 'p[role="status"]' })).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Another saved listing')).toBeVisible();
    await expect(canvas.queryByText(compatible.listing.title)).not.toBeInTheDocument();
    await expect(canvas.queryByRole('link', { name: 'View achievements' })).not.toBeInTheDocument();

    const singleListing = {
      systemId,
      raHash: observation.raHash,
      revision: '2',
      listings: [compatible.listing],
      nextCursor: null,
    };
    readMatchingListings.mockResolvedValueOnce(singleListing);
    await userEvent.click(canvas.getByRole('button', { name: 'First page' }));
    await expect(await canvas.findByText('The saved match changed.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Reload saved listings' }));
    const recovered = await canvas.findByRole('list', { name: 'Saved matching listings' });
    await expect(within(recovered).getByText(compatible.listing.title)).toBeVisible();

    readMatchingListings.mockResolvedValue({
      ...singleListing,
      listings: [
        compatible.listing,
        { ...compatible.listing, title: 'Another saved listing', pageGameId: 910000003 },
      ],
    });
    canvas.getByRole('button', { name: 'Next page' }).focus();
    focusManager.setFocused(false);
    focusManager.setFocused(true);
    try {
      await waitFor(() => expect(canvas.queryByRole('button', { name: 'Next page' })).toBeNull());
      await expect(canvas.getByRole('button', { name: 'Check file' })).toHaveFocus();
    } finally {
      focusManager.setFocused(undefined);
    }

    const disclosure = canvas.getByText('View saved matching listings', { selector: 'summary' });
    await userEvent.click(disclosure);
    await waitFor(() =>
      expect(canvas.queryByRole('list', { name: 'Saved matching listings' })).toBeNull(),
    );
    readMatchingListings.mockResolvedValue({ ...singleListing, revision: '3' });
    readMatchingIdentity.mockResolvedValue({
      identity: compatible,
      ownership: { state: 'unknown' },
    });
    await userEvent.click(disclosure);
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.queryByText('View saved matching listings')).not.toBeInTheDocument();
  },
};

export const RefreshAfterReopeningDetails: Story = {
  args: { client: progressClient },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    await userEvent.click(file);
    await expect(await canvas.findByText('Beaten (Casual)')).toBeVisible();
    const refresh = canvas.getByRole('button', { name: 'Refresh progress' });
    let finishFailedRefresh: (() => void) | undefined;
    refreshProgress.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          finishFailedRefresh = () =>
            reject(new Error('RetroAchievements did not complete the request.'));
        }),
    );
    refresh.focus();
    await userEvent.keyboard('{Enter}');
    try {
      await expect(
        await canvas.findByRole('progressbar', {
          name: 'Refreshing progress from RetroAchievements',
        }),
      ).toBeVisible();
      await expect(refresh).toHaveAttribute('aria-disabled', 'true');
      await userEvent.keyboard('{Enter}');
      await expect(refreshProgress).toHaveBeenCalledTimes(1);
      await expect(refreshProgress).toHaveBeenCalledWith(owningGameId, accountUlid);
      await expect(canvas.getByText('Beaten (Casual)')).toBeVisible();
      await expect(refresh).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(file);
      await expect(
        await canvas.findByRole('progressbar', {
          name: 'Refreshing progress from RetroAchievements',
        }),
      ).toBeVisible();
      await expect(await canvas.findByText('Beaten (Casual)')).toBeVisible();
    } finally {
      finishFailedRefresh?.();
    }
    await expect(await canvas.findByText(/Could not refresh progress/)).toBeVisible();
    await expect(canvas.getByText('Beaten (Casual)')).toBeVisible();
    const retry = canvas.getByRole('button', { name: 'Refresh progress' });
    retry.focus();
    readProgress.mockResolvedValueOnce({
      ...savedProgress,
      progress: { ...savedProgress.progress, hardcoreUnlocks: 3, highestAward: null },
    });
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroAchievements progress saved.')).toBeVisible();
    await expect(canvas.getByText('No award reported')).toBeVisible();
    await expect(canvas.queryByText('Beaten (Casual)')).not.toBeInTheDocument();
    await expect(retry).toHaveFocus();
  },
};

export const ReaderChangeAndReadLimit: Story = {
  args: {
    client: {
      ...createLibraryScenario('offline'),
      retroAchievements: {
        read: async (copy, system) => ({
          identity: { copyId: copy, systemId: system, observation, state: 'reader_changed' },
          ownership: { state: 'hash_unavailable' },
        }),
        readSavedGame: async () => null,
        check: async (copy, system) => ({
          probe: {
            copyId: copy,
            systemId: system,
            result: {
              state: 'archive_rejected',
              reason: {
                kind: 'resourceLimit',
                resource: 'decodedBytes',
                limit: String(64 * 1024 * 1024),
              },
            },
          },
          identity: null,
        }),
        readProgress: async () => null,
        readAchievementDates: unavailableAchievementDates,
        refreshProgress: async () => {},
      },
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(
      await canvas.findByText('File reader or validation rules changed. Check the file again.'),
    ).toBeVisible();
    const action = canvas.getByRole('button', { name: 'Check file' });
    await userEvent.click(action);
    await expect(await canvas.findByText(/This file exceeds the current read limit/)).toBeVisible();
    await expect(canvas.queryByText('Listed as compatible')).not.toBeInTheDocument();
    await expect(action).toHaveFocus();
  },
};

const temporaryPlay = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(async () => ({
  state: 'listing_unverified',
}));
const recoveryPath = 'C:\\Example\\retroarch-save-example.srm';
const readRecovery = fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecovery']>(
  async (_copy, _source, kind) => ({
    files:
      kind === 'cartridge_save'
        ? [{ path: recoveryPath, savedSha256: 'b'.repeat(64), sizeBytes: 8192 }]
        : [],
    truncated: false,
    changed: 0,
    unreadable: 0,
  }),
);
const recoveredSavePath = 'C:\\Example\\recovered-cartridge-save.srm';
const exportRecovery = fn<NonNullable<ApplicationClient['retroArchSetup']>['exportRecovery']>(
  async () => ({
    output: recoveredSavePath,
    sha256: 'b'.repeat(64),
    sizeBytes: 8192,
    directorySyncError: null,
  }),
);

const temporaryPlayScenario = createLibraryScenario('offline');

const temporaryPlayClient = {
  ...temporaryPlayScenario,
  readCapabilities: async () => ({
    ...(await temporaryPlayScenario.readCapabilities()),
    retroarchSetup: true,
    retroarchSetupProfile: 'windows_portable',
    emulatorLaunch: true,
  }),
  retroAchievements: {
    read: async () => ({ identity: compatible, ownership: { state: 'hash_unavailable' } }),
    readSavedGame: async () => null,
    check,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
  retroArchSetup: {
    readActiveWindow: async () => null,
    readActivity: async () => ({ state: 'idle' as const }),
    readRecentPlay: async () => null,
    readGamePlayTargets: async () => [],
    returnToWindow: async () => 'unavailable',
    exportSave: async () => null,
    exportSaveReceipt: async () => null,
    exportRecovery,
    keepRecoveredFile: async () => null,
    compareSave: async () => null,
    readSaved: async () => ({
      executable: 'C:\\Example\\retroarch.exe',
      core: 'C:\\Example\\fceumm_libretro.dll',
    }),
    readRecovery,
    readHistory: async () => ({ snapshots: [], nextBefore: null }),
    readCheckpoint: async () => null,
    selectFile: async () => null,
    check: async () => ({ observedAt: null, result: { state: 'unsupported_platform' } }),
    save: async () => ({ observedAt: null, result: { state: 'unsupported_platform' } }),
    play: temporaryPlay,
  },
} satisfies ApplicationClient;

const linuxNesTemporaryPlayClient = {
  ...temporaryPlayClient,
  readCapabilities: async () => ({
    ...(await temporaryPlayClient.readCapabilities()),
    retroarchSetupProfile: 'linux_x11',
    emulatorLaunch: false,
    retroarchGameBoyPlay: true,
    retroarchNesTemporaryPlay: true,
  }),
  retroArchSetup: {
    ...temporaryPlayClient.retroArchSetup,
    readSaved: async () => ({
      executable: '/opt/retroarch',
      core: '/opt/fceumm_libretro.so',
    }),
  },
} satisfies ApplicationClient;

export const LinuxNesTemporaryPlay: Story = {
  args: { client: linuxNesTemporaryPlayClient },
  beforeEach: () => {
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(canvas.getByText(/Cartridge saves from this session are temporary/)).toBeVisible();
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    await expect(canvas.getByText('Cartridge saves', { exact: true })).toBeVisible();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    await userEvent.click(play);
    const review = await findRetroArchLaunchReview();
    const request = within(review);
    await expect(temporaryPlay).not.toHaveBeenCalled();
    await expect(request.getByText('Orbit Runner.nes')).toBeVisible();
    await expect(request.getByText('/opt/fceumm_libretro.so')).toBeVisible();
    await expect(request.getByText('Tracking off')).toBeVisible();
    await expect(request.getByRole('button', { name: 'Back' })).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(play).toHaveFocus());
    await expect(temporaryPlay).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
        reviewedSetup: { executable: '/opt/retroarch', core: '/opt/fceumm_libretro.so' },
      }),
    );
    await expect(
      await canvas.findByText(
        'The public listing could not be confirmed. Check the file again before playing.',
      ),
    ).toBeVisible();
  },
};

export const ControllerSelectsCopyAndPlays: Story = {
  args: { client: temporaryPlayClient },
  beforeEach: () => {
    temporaryPlay.mockClear();
  },
  play: async ({ mount, canvas }) => {
    const nextFrame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    let held: number | undefined = 0;
    let focused = true;
    const buttons = Array.from({ length: 17 }, (_, index) => ({
      get pressed() {
        return held === index;
      },
    }));
    const getGamepads = Object.getOwnPropertyDescriptor(navigator, 'getGamepads');
    const hasFocus = Object.getOwnPropertyDescriptor(document, 'hasFocus');
    const requestFrame = window.requestAnimationFrame;
    const cancelFrame = window.cancelAnimationFrame;
    window.requestAnimationFrame = (callback) =>
      window.setTimeout(() => callback(performance.now()), 16);
    window.cancelAnimationFrame = window.clearTimeout;
    const loadGamepads = fn(() => [{ index: 0, mapping: 'standard', connected: true, buttons }]);
    Object.defineProperty(navigator, 'getGamepads', {
      configurable: true,
      value: loadGamepads,
    });
    Object.defineProperty(document, 'hasFocus', { configurable: true, value: () => focused });
    const press = async (button: number) => {
      held = undefined;
      await nextFrame();
      held = button;
      await nextFrame();
    };
    try {
      await mount();
      const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
      const nextRow = file.closest('tr')?.nextElementSibling;
      if (!(nextRow instanceof HTMLElement))
        throw new Error('The controller fixture needs a row after the target.');
      const neighbour = within(nextRow).getByRole('button', { name: /^View details for / });
      const scrollport = canvas.getByRole('region', {
        name: 'Indexed files and their last observed availability',
      });
      const header = scrollport.querySelector('thead');
      if (!header) throw new Error('The controller fixture needs its sticky table header.');
      scrollport.style.maxBlockSize = '100px';
      neighbour.focus({ preventScroll: true });
      scrollport.scrollTop += file.getBoundingClientRect().top - header.getBoundingClientRect().top;
      await expect(file.getBoundingClientRect().bottom).toBeLessThanOrEqual(
        header.getBoundingClientRect().bottom,
      );
      window.dispatchEvent(new Event('gamepadconnected'));
      await nextFrame();
      await nextFrame();
      await expect(loadGamepads).toHaveBeenCalled();
      await expect(await canvas.findByText(/Controller connected/)).toBeVisible();
      await expect(neighbour).toHaveFocus();
      await expect(
        canvas.queryByRole('button', { name: 'Close file details' }),
      ).not.toBeInTheDocument();

      await press(12);
      await expect(file).toHaveFocus();
      await expect(file).toHaveAttribute('data-controller-focus');
      await expect(file.getBoundingClientRect().top).toBeGreaterThan(
        header.getBoundingClientRect().bottom,
      );
      scrollport.style.removeProperty('max-block-size');
      await press(0);
      const play = await canvas.findByRole('button', { name: 'Play temporarily' });
      const keep = canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' });
      keep.focus();
      await press(13);
      await expect(play).toHaveFocus();

      held = undefined;
      await nextFrame();
      // A WebView frame can see lost focus before it receives a blur event.
      focused = false;
      await nextFrame();
      held = 0;
      focused = true;
      window.dispatchEvent(new Event('focus'));
      await nextFrame();
      await expect(temporaryPlay).not.toHaveBeenCalled();
      await press(0);
      const earlierReview = await findRetroArchLaunchReview();
      await waitFor(() =>
        expect(within(earlierReview).getByRole('button', { name: 'Back' })).toHaveFocus(),
      );
      await press(1);
      await waitFor(() => expect(earlierReview).not.toBeInTheDocument());
      await expect(play).toHaveFocus();
      await expect(temporaryPlay).not.toHaveBeenCalled();
      await press(0);
      const review = within(await findRetroArchLaunchReview());
      await waitFor(() => expect(review.getByRole('button', { name: 'Back' })).toHaveFocus());
      await press(14);
      await expect(review.getByRole('button', { name: 'Start RetroArch' })).toHaveFocus();
      await press(0);
      await expect(
        await canvas.findByText(
          'The public listing could not be confirmed. Check the file again before playing.',
        ),
      ).toBeVisible();
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: null,
        }),
      );
      canvas.getByRole('button', { name: 'Close file details' }).focus();
      await press(0);
      await expect(file).toHaveFocus();
    } finally {
      if (getGamepads) Object.defineProperty(navigator, 'getGamepads', getGamepads);
      else Reflect.deleteProperty(navigator, 'getGamepads');
      if (hasFocus) Object.defineProperty(document, 'hasFocus', hasFocus);
      else Reflect.deleteProperty(document, 'hasFocus');
      window.dispatchEvent(new Event('gamepaddisconnected'));
      await nextFrame();
      window.requestAnimationFrame = requestFrame;
      window.cancelAnimationFrame = cancelFrame;
    }
  },
};

const windowSessionId = 17;
let windowOpen = false;
const readActiveWindow = fn<NonNullable<ApplicationClient['retroArchSetup']>['readActiveWindow']>(
  async () => (windowOpen ? windowSessionId : null),
);
const returnToWindow = fn<NonNullable<ApplicationClient['retroArchSetup']>['returnToWindow']>(
  async () => 'denied',
);

export const ReturnToTheOpenRetroArchWindow: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: { ...temporaryPlayClient.retroArchSetup, readActiveWindow, returnToWindow },
    },
  },
  beforeEach: () => {
    windowOpen = false;
    temporaryPlay.mockClear();
    readActiveWindow.mockClear();
    returnToWindow.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    file.focus();
    await userEvent.keyboard('{Enter}');
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () => resolve({ state: 'interrupted' });
        }),
    );
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    try {
      const active = await canvas.findByRole('button', { name: 'Return to session' });
      await expect(active).toBe(play);
      await expect(active).toHaveFocus();
      await expect(readActiveWindow).toHaveBeenCalledWith(
        copyId,
        observation.fileSha256,
        compatible.listing.pageGameId,
      );
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText('Select RetroArch on the Windows taskbar.'),
      ).toBeVisible();
      await expect(returnToWindow).toHaveBeenCalledTimes(1);
      await expect(returnToWindow).toHaveBeenCalledWith(
        copyId,
        observation.fileSha256,
        compatible.listing.pageGameId,
        windowSessionId,
      );
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(active).toHaveFocus();
      windowOpen = false;
      await expect(await canvas.findByText('Waiting for RetroArch.')).toBeVisible();
      await expect(canvas.queryByText('Select RetroArch on the Windows taskbar.')).toBeNull();
      await expect(play).toHaveAccessibleName('Play temporarily');
      await expect(play).toHaveAttribute('aria-disabled', 'true');
      await expect(play).toHaveFocus();
    } finally {
      windowOpen = false;
      finish?.();
    }
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveAccessibleName('Play temporarily');
    await expect(play).toHaveFocus();
  },
};

const homeTarget = {
  copyId,
  sourceSha256: observation.fileSha256,
  fileName: 'Orbit Runner.nes',
  system: 'nes_famicom' as const,
  pageGameId: compatible.listing.pageGameId,
  raHash: observation.raHash,
};
const readRecentPlay = fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecentPlay']>(
  async () => homeTarget,
);

export const DesktopExplainsAnUnconfirmedRetroArchRun: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
        play: async () => ({
          state: 'process_exited',
          completed: false,
          receipt: {
            session: 'temporary_play',
            copyId,
            sourceSha256: observation.fileSha256,
            contentSha256: observation.fileSha256,
            pageGameId: compatible.listing.pageGameId,
            raHash: observation.raHash,
            listingCaptureSha256: 'd'.repeat(64),
            executable: 'retroarch.exe',
            core: 'fceumm_libretro.dll',
            exitCode: null,
            exitSuccess: false,
            observation: {
              retroarchVersion: null,
              contentLoadReported: true,
              differentContentLoadReported: true,
              coreInitializationReported: true,
              windowsDisplayServerReported: true,
              contentRunReported: true,
              logTruncated: true,
            },
          },
        }),
      },
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Play' }));
    await confirmRetroArchLaunch(userEvent);
    await expect(
      await canvas.findByText('RetroArch closed before RAbbitDen could confirm play.'),
    ).toBeVisible();
    const summary = await canvas.findByText('Session details', { selector: 'summary' });
    await userEvent.click(summary);
    const details = within(summary.closest('details') ?? summary);
    await waitFor(() => expect(details.getByText('Different cartridge reported')).toBeVisible());
    await expect(details.getByText('RetroArch’s log was incomplete.')).toBeVisible();
    await expect(
      details.getByText('The reported activity may belong to a different cartridge.'),
    ).toBeVisible();
    for (const label of ['RetroArch version', 'Exit code']) {
      await expect(details.getByText(label).nextElementSibling).toHaveTextContent('Not reported');
    }
    for (const label of ['Core initialization', 'Content execution']) {
      await expect(details.getByText(label).nextElementSibling).toHaveTextContent(/^Reported$/);
    }
    await expect(details.getByText('Win32 reported')).toBeVisible();
  },
};

export const LinuxHomeReopensTheVerifiedNesCopy: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxNesTemporaryPlayClient,
      retroArchSetup: {
        ...linuxNesTemporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
      },
    },
  },
  beforeEach: () => {
    temporaryPlay.mockClear();
    temporaryPlay.mockResolvedValueOnce({
      state: 'copy_rejected',
      reason: { state: 'copy_changed' },
    });
  },
  play: async ({ canvas, userEvent }) => {
    await expect(
      await canvas.findByRole('heading', { name: 'Orbit Runner.nes', level: 2 }),
    ).toBeVisible();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    await userEvent.click(await canvas.findByRole('button', { name: 'Play temporarily' }));
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: homeTarget.copyId,
        sourceSha256: homeTarget.sourceSha256,
        pageGameId: homeTarget.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await expect(await canvas.findByText(/The selected copy could not be verified/)).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes', level: 2 })).toBeVisible();
  },
};

export const HomeReturnsToTheLibrarySession: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readActiveWindow,
        returnToWindow,
        readRecentPlay,
      },
    },
  },
  beforeEach: () => {
    windowOpen = false;
    temporaryPlay.mockClear();
    returnToWindow.mockClear();
    readRecentPlay.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const copy = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    await userEvent.click(copy);
    let finish: (() => void) | undefined;
    let resolveRecent = () => {};
    const pendingRead = new Promise<null>((resolve) => {
      resolveRecent = () => resolve(null);
    });
    readRecentPlay.mockReturnValueOnce(pendingRead);
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () =>
            resolve({
              state: 'process_exited',
              completed: true,
              receipt: {
                session: 'temporary_play',
                copyId,
                sourceSha256: observation.fileSha256,
                contentSha256: observation.fileSha256,
                pageGameId: compatible.listing.pageGameId,
                raHash: observation.raHash,
                listingCaptureSha256: 'd'.repeat(64),
                executable: 'retroarch.exe',
                core: 'fceumm_libretro.dll',
                exitCode: 0,
                exitSuccess: true,
                observation: {
                  retroarchVersion: '1.22.2',
                  contentLoadReported: true,
                  differentContentLoadReported: false,
                  coreInitializationReported: true,
                  contentRunReported: true,
                  logTruncated: false,
                },
              },
            });
        }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Play temporarily' }));
    await confirmRetroArchLaunch(userEvent);
    try {
      await userEvent.click(canvas.getByRole('link', { name: 'Home' }));
      await expect(await canvas.findByRole('heading', { name: 'Home' })).toBeVisible();
      await expect(
        await canvas.findByRole('heading', { name: 'Orbit Runner.nes', level: 2 }),
      ).toBeVisible();
      const active = await canvas.findByRole('link', { name: 'Return to session' });
      await expect(canvas.queryByRole('button', { name: 'Return to session' })).toBeNull();
      active.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toHaveFocus();
      await expect(canvas.getByText('Orbit Runner.nes')).toBeVisible();
      await expect(returnToWindow).not.toHaveBeenCalled();
      await userEvent.click(await canvas.findByRole('button', { name: 'Show RetroArch window' }));
      await expect(
        await canvas.findByText('Select RetroArch on the Windows taskbar.'),
      ).toBeVisible();
      await expect(returnToWindow).toHaveBeenCalledWith(
        copyId,
        observation.fileSha256,
        compatible.listing.pageGameId,
        windowSessionId,
      );
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(readRecentPlay).toHaveBeenCalledTimes(1);
      await userEvent.click(canvas.getByRole('link', { name: 'Return to Home' }));
      await expect(await canvas.findByRole('link', { name: 'Return to session' })).toBeVisible();
      windowOpen = false;
      finish?.();
      await expect(
        await canvas.findByText('RetroArch ran the selected cartridge and closed.'),
      ).toBeVisible();
      await expect(readRecentPlay).toHaveBeenCalledTimes(2);
      await userEvent.click(canvas.getByText('Session details', { selector: 'summary' }));
      await expect(canvas.getByText('Selected cartridge reported')).toBeVisible();
      await expect(canvas.getByText('Exit code').nextElementSibling).toHaveTextContent(/^0$/);
    } finally {
      windowOpen = false;
      finish?.();
      resolveRecent();
    }
  },
};

export const HomeStartsARecentCopyWithoutACheckpoint: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      retroAchievements: { ...temporaryPlayClient.retroAchievements, readProgress },
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
      },
    },
  },
  beforeEach: () => {
    temporaryPlay.mockClear();
    readProgress.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const play = await canvas.findByRole('button', { name: /^Play$/ });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await expect(canvas.queryByText('Saved achievement progress')).not.toBeInTheDocument();
    await expect(readProgress).not.toHaveBeenCalled();
  },
};

export const HomeRefreshesProgressForTheOwningGame: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        raWebApiCredentials: true,
      }),
      retroAchievements: progressClient.retroAchievements,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    refreshProgress.mockRejectedValueOnce(
      new ApplicationError({
        code: 'ra_web_api_key_missing',
        message: 'Save a Web API key.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const summary = await canvas.findByText('Saved achievement progress');
    await userEvent.click(summary);
    await expect(summary.closest('details')).toHaveAttribute('open');
    await expect(summary).toHaveFocus();
    const panel = within(await canvas.findByRole('region', { name: 'Saved achievement progress' }));
    await expect(await panel.findByText('Synthetic player')).toBeVisible();
    await expect(panel.getByText('3 of 3')).toBeVisible();
    await expect(readProgress).toHaveBeenCalledWith(owningGameId);
    await expect(readProgress).not.toHaveBeenCalledWith(homeTarget.pageGameId);

    const refresh = panel.getByRole('button', { name: 'Refresh progress' });
    refresh.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await panel.findByRole('link', { name: 'Manage Web API key' })).toBeVisible();
    await expect(panel.getByText('3 of 3')).toBeVisible();
    await expect(refresh).toHaveFocus();
    await expect(refreshProgress).toHaveBeenCalledTimes(1);
    await expect(refreshProgress).toHaveBeenCalledWith(owningGameId, accountUlid);
  },
};

export const HomeKeepsKeyboardFocusWhileReloadingRecentPlay: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      retroArchSetup: { ...temporaryPlayClient.retroArchSetup, readRecentPlay },
    },
  },
  beforeEach: () => {
    readRecentPlay.mockReset();
    readRecentPlay.mockRejectedValueOnce(new Error('The workspace could not be read.'));
  },
  play: async ({ canvas, userEvent }) => {
    const reload = await canvas.findByRole('button', { name: 'Reload recent play' });
    let resolveRecent = () => {};
    const pendingRead = new Promise<typeof homeTarget>((resolve) => {
      resolveRecent = () => resolve(homeTarget);
    });
    readRecentPlay.mockReturnValueOnce(pendingRead);
    const heading = canvas.getByRole('heading', { name: 'Home', level: 1 });
    try {
      reload.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Loading recent play…')).toBeVisible();
      await expect(heading).toHaveFocus();
    } finally {
      resolveRecent();
    }
    await expect(await canvas.findByRole('button', { name: /^Play$/ })).toBeVisible();
    await expect(heading).toHaveFocus();
  },
};

const readSavedAchievementDates = fn<RetroAchievementsClient['readAchievementDates']>(
  unavailableAchievementDates,
);
const datesRequestScope = { accountUlid, gameId: owningGameId };
const dateSource = {
  sourceUrl: savedProgress.progress.sourceUrl,
  responseSha256: savedProgress.progress.responseSha256,
  fetchedAt: savedProgress.progress.fetchedAt,
};

const readSavedGame = fn<RetroAchievementsClient['readSavedGame']>(
  progressClient.retroAchievements.readSavedGame,
);
const readGamePageProgress = fn<RetroAchievementsClient['readProgress']>(async () => savedProgress);
const gamePageClient = {
  ...temporaryPlayClient,
  retroAchievements: {
    ...progressClient.retroAchievements,
    readSavedGame,
    readProgress: readGamePageProgress,
    readAchievementDates: async (gameId, selectedAccount) => ({
      gameId,
      accountUlid: selectedAccount,
      state: 'captured',
      source: dateSource,
      entries: [
        {
          achievementId: 501,
          title: 'Lantern Gate',
          achievementType: 'progression',
          earnedAt: '2026-11-20 18:25:30',
          hardcoreEarnedAt: null,
        },
      ],
      nextCursor: null,
    }),
  },
  retroArchSetup: {
    ...temporaryPlayClient.retroArchSetup,
    readRecentPlay: async () => homeTarget,
    readGamePlayTargets: async (gameId) => (gameId === owningGameId ? [homeTarget] : []),
  },
} satisfies ApplicationClient;

type ReadGameCredits = NonNullable<ApplicationClient['readSavedGameCredits']>;
const readGameCredits = fn<ReadGameCredits>(async (gameId) => ({
  sourceUrl: `https://retroachievements.org/game/${gameId}?set=70`,
  credits: [
    { role: 'achievement_author', displayName: 'Fixture credited author' },
    { role: 'achievement_set_playtesting', displayName: 'Fixture set playtester' },
    ...Array.from({ length: 24 }, (_, index) => ({
      role: 'achievement_logic' as const,
      displayName: `Fixture extra credit ${index + 1}`,
    })),
  ],
}));

export const ReadsContributorCreditsFromAnExplicitSavedCapture: Story = {
  args: {
    client: { ...gamePageClient, readSavedGameCredits: readGameCredits },
    initialEntry: `/game/${owningGameId}`,
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    readGameCredits.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Contributor credits', { selector: 'summary' }));
    const choose = canvas.getByRole('button', { name: 'Choose saved game page' });
    await userEvent.click(choose);
    await expect(await canvas.findByText('Fixture credited author')).toBeVisible();
    await expect(canvas.getByText(/Achievement set playtesting/)).toBeVisible();
    await expect(
      canvas.getByText(`https://retroachievements.org/game/${owningGameId}?set=70`, {
        exact: true,
      }),
    ).toBeVisible();
    await expect(readGameCredits).toHaveBeenLastCalledWith(owningGameId);

    const pages = within(canvas.getByRole('navigation', { name: 'Contributor credit pages' }));
    await expect(canvas.getByText('1–24 of 26 captured credits')).toBeVisible();
    await expect(canvas.queryByText('Fixture extra credit 24')).not.toBeInTheDocument();
    await userEvent.click(pages.getByRole('button', { name: 'Next page' }));
    await expect(canvas.getByText('25–26 of 26 captured credits')).toBeVisible();
    await expect(canvas.getByText('Fixture extra credit 24')).toBeVisible();
    await userEvent.click(pages.getByRole('button', { name: 'Previous page' }));

    readGameCredits.mockResolvedValueOnce(null);
    await userEvent.click(choose);
    await expect(canvas.getByText('Fixture credited author')).toBeVisible();

    readGameCredits.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_stored_data',
        message: 'Choose a saved RetroAchievements page for this game.',
      }),
    );
    await userEvent.click(choose);
    await expect(
      await canvas.findByText(/Choose a saved RetroAchievements page for this game/),
    ).toBeVisible();
    await expect(choose).toHaveFocus();

    readGameCredits.mockResolvedValueOnce({
      sourceUrl: `https://retroachievements.org/game/${owningGameId}`,
      credits: [],
    });
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Contributor credits are unavailable in this saved page.'),
    ).toBeVisible();
    await expect(canvas.queryByText('Fixture credited author')).not.toBeInTheDocument();
  },
};

let gameHistory = createMemoryHistory({ initialEntries: ['/home'] });
const savedGameId = owningGameId + 10;
const gameReturnClient: ApplicationClient = {
  ...gamePageClient,
  readLibraryPage: async (request) => {
    const page = await gamePageClient.readLibraryPage(request);
    const original = page.entries.find((entry) => entry.id === copyId);
    return original
      ? {
          ...page,
          entries: [
            ...page.entries,
            { ...original, id: 'alternate-orbit-copy', fileName: 'Orbit Runner alternate.nes' },
          ],
        }
      : page;
  },
  savedLibraryGames: {
    page: async (after) => {
      const gameId = after === null ? savedGameId : savedGameId + 1;
      return {
        games: [
          {
            gameId,
            title: 'Synthetic saved game ' + gameId,
            systemId,
            inLibrary: true,
            sourceUrl: `https://retroachievements.org/game/${gameId}`,
            capturedAt: observedAt,
            savedAt: observedAt,
            pageSha256: 'f'.repeat(64),
            removedAt: null,
            removalId: null,
          },
        ],
        nextAfterGameId: after === null ? savedGameId : null,
      };
    },
    save: async () => null,
    remove: async () => null,
    undo: async () => ({ state: 'unavailable' }),
  },
};

export const OpenTheSameGameFromHomeAndLibrary: Story = {
  args: { initialEntry: '/home', client: gameReturnClient },
  render: (args) => <ApplicationScenario {...args} history={gameHistory} />,
  beforeEach: () => {
    gameHistory = createMemoryHistory({ initialEntries: ['/home'] });
    resetProgressScenario();
    readSavedGame.mockReset();
    readGamePageProgress.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const gamePath = `/game/${owningGameId}`;
    const homeLink = await canvas.findByRole('link', { name: 'View achievements' });
    await expect(homeLink).toHaveAttribute('href', gamePath);
    homeLink.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: indexedGame.title, level: 1 }),
    ).toHaveFocus();
    await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
    await expect(readSavedGame).toHaveBeenCalledWith(owningGameId);
    await expect(readGamePageProgress).toHaveBeenLastCalledWith(owningGameId);

    await userEvent.click(canvas.getByRole('link', { name: 'Open Library' }));
    const search = await canvas.findByRole('searchbox', { name: 'Search files' });
    await fireEvent.change(search, { target: { value: 'Orbit' } });
    await waitFor(() => expect(search).toHaveValue('Orbit'));
    await waitFor(() => expect(gameHistory.location.search).toBe('?q=Orbit'));
    await waitFor(() =>
      expect(canvas.getByRole('region', { name: 'Library results' })).toHaveAttribute(
        'aria-busy',
        'false',
      ),
    );
    await userEvent.click(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ }));
    const savedGames = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await userEvent.click(savedGames.getByRole('button', { name: 'Next page' }));
    await expect(await savedGames.findByText(`RA ${savedGameId + 1}`)).toBeVisible();
    const libraryLink = await canvas.findByRole('link', { name: 'View achievements' });
    await expect(libraryLink).toHaveAttribute('href', gamePath);
    await userEvent.click(libraryLink);
    await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
    await expect(readSavedGame).not.toHaveBeenCalledWith(compatible.listing.pageGameId);
    await expect(readGamePageProgress).not.toHaveBeenCalledWith(compatible.listing.pageGameId);

    gameHistory.back();
    const file = await canvas.findByRole('heading', { name: 'Orbit Runner.nes', level: 3 });
    await expect(file).toHaveFocus();
    await expect(canvas.getByRole('searchbox', { name: 'Search files' })).toHaveValue('Orbit');
    const returnedGames = within(
      await canvas.findByRole('region', { name: 'Saved RetroAchievements games' }),
    );
    await expect(await returnedGames.findByText(`RA ${savedGameId + 1}`)).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'View achievements' })).toHaveAttribute(
      'href',
      gamePath,
    );

    await userEvent.click(canvas.getByRole('button', { name: /^Orbit Runner alternate\.nes/ }));
    await waitFor(() =>
      expect(gameHistory.location.state.librarySelectedCopy?.id).toBe('alternate-orbit-copy'),
    );
    gameHistory.forward();
    await expect(
      await canvas.findByRole('heading', { name: indexedGame.title, level: 1 }),
    ).toBeVisible();
    gameHistory.back();
    await expect(
      await canvas.findByRole('heading', { name: 'Orbit Runner alternate.nes', level: 3 }),
    ).toHaveFocus();
  },
};

let delayedReturnHistory = createMemoryHistory({ initialEntries: ['/library?q=Orbit'] });
let releaseReturnPage = () => {};
const delayedReturnPage = fn<ApplicationClient['readLibraryPage']>();

export const ChangingSearchCancelsThePendingCopyReturn: Story = {
  args: { client: { ...gameReturnClient, readLibraryPage: delayedReturnPage } },
  render: (args) => <ApplicationScenario {...args} history={delayedReturnHistory} />,
  beforeEach: () => {
    delayedReturnHistory = createMemoryHistory({ initialEntries: ['/library?q=Orbit'] });
    delayedReturnHistory.replace('/library?q=Orbit', {
      librarySelectedCopy: { id: copyId, sha256: observation.fileSha256 },
    });
    const delayed = new Promise<void>((resolve) => {
      releaseReturnPage = resolve;
    });
    delayedReturnPage.mockReset();
    delayedReturnPage.mockImplementation(async (request) => {
      if (request.query === 'Orbit') await delayed;
      return gameReturnClient.readLibraryPage(request);
    });
  },
  play: async ({ canvas, userEvent }) => {
    const search = await canvas.findByRole('searchbox', { name: 'Search files' });
    await waitFor(() =>
      expect(delayedReturnPage).toHaveBeenCalledWith(expect.objectContaining({ query: 'Orbit' })),
    );
    try {
      await userEvent.click(search);
      await fireEvent.change(search, { target: { value: 'Runner' } });
      await expect(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ })).toBeVisible();
      await expect(search).toHaveValue('Runner');
      await expect(search).toHaveFocus();
      await expect(
        canvas.queryByRole('complementary', { name: 'Selected file details' }),
      ).not.toBeInTheDocument();
    } finally {
      releaseReturnPage();
    }
  },
};

function homeGameChoiceFixture() {
  const chosenGame = {
    gameId: owningGameId,
    systemId,
    title: indexedGame.title,
    savedAt: dateSource.fetchedAt,
    sourceUrl: `https://retroachievements.org/game/${owningGameId}`,
    capturedAt: dateSource.fetchedAt,
    pageSha256: dateSource.responseSha256,
    inLibrary: true,
    removedAt: null,
    removalId: null,
  };
  const earlier = { ...chosenGame, gameId: owningGameId - 1, title: 'A different saved game' };
  const recent = { ...homeTarget, copyId: 'recent-copy', fileName: 'Recently played.nes' };
  const options = [earlier, chosenGame];
  let chosen: typeof chosenGame | null = null;
  type HomeChoice = NonNullable<ApplicationClient['homeGameChoice']>;
  const write = fn<HomeChoice['write']>(async (gameId) => {
    chosen = options.find((game) => game.gameId === gameId) ?? null;
    return chosen;
  });
  write.mockRejectedValueOnce(new Error('The workspace is busy.'));
  const client = {
    ...gamePageClient,
    homeGameChoice: { read: async () => chosen, write },
    savedLibraryGames: {
      page: async (after, query) => {
        const matching = options.filter(
          (game) =>
            game.gameId > (after ?? 0) &&
            (!query || game.title.toLowerCase().includes(query.toLowerCase())),
        );
        return {
          games: matching.slice(0, 1),
          nextAfterGameId: matching.length > 1 ? (matching[0]?.gameId ?? null) : null,
        };
      },
      save: async () => null,
      remove: async () => null,
      undo: async () => ({ state: 'unavailable' }),
    },
    retroAchievements: {
      ...gamePageClient.retroAchievements,
      read: async (id, system) =>
        id === recent.copyId
          ? {
              identity: { ...compatible, copyId: id, systemId: system, state: 'unknown' },
              ownership: { state: 'hash_unavailable' },
            }
          : progressClient.retroAchievements.read(id, system),
    },
    retroArchSetup: {
      ...gamePageClient.retroArchSetup,
      readRecentPlay: async () => recent,
      readGamePlayTargets: async (gameId) => (gameId === owningGameId ? [homeTarget] : []),
    },
  } satisfies ApplicationClient;
  return { client, chosenGame, recent, write };
}

export const HomeChoosesACheckedGameAndReturnsToLastPlayed: Story = {
  args: { initialEntry: '/home' },
  loaders: [async () => ({ fixture: homeGameChoiceFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof homeGameChoiceFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: () => {
    resetProgressScenario();
    temporaryPlay.mockReset();
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { chosenGame, recent, write } = loaded.fixture as ReturnType<
      typeof homeGameChoiceFixture
    >;
    await expect(await canvas.findByRole('heading', { name: recent.fileName })).toBeVisible();
    const change = canvas.getByRole('button', { name: 'Change game' });
    change.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('button', { name: 'A different saved game' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    const option = await canvas.findByRole('button', { name: chosenGame.title });
    option.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('alert')).toHaveTextContent('The workspace is busy.');
    await expect(option).toHaveFocus();
    await expect(canvas.getByRole('heading', { name: recent.fileName })).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: chosenGame.title })).toBeVisible();
    const play = await canvas.findByRole('button', { name: 'Play' });
    await waitFor(() => expect(play).toHaveFocus());
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await waitFor(() =>
      expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: chosenGame.gameId,
        }),
      ),
    );
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
    await userEvent.click(change);
    await expect(await canvas.findByRole('button', { name: chosenGame.title })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Use last played game' }));
    await expect(await canvas.findByRole('heading', { name: recent.fileName })).toBeVisible();
    await waitFor(() => expect(canvas.getByRole('button', { name: 'Play' })).toHaveFocus());
    await expect(write.mock.calls).toEqual([[chosenGame.gameId], [chosenGame.gameId], [null]]);
  },
};

async function homeWrapUpFixture() {
  const base = homeGameChoiceFixture();
  base.write.mockReset();
  await base.write(owningGameId);
  const other = {
    ...goalProfile,
    accountUlid: '00000000000000000000000ABD',
    displayName: 'Different fixture profile',
  };
  let active: Awaited<ReturnType<GoalProfiles['selected']>> = goalProfile;
  let failNextProfileRead = false;
  const profile = fn<GoalProfiles['selected']>(async () => {
    if (failNextProfileRead) {
      failNextProfileRead = false;
      throw new Error('The profile could not be read.');
    }
    return active;
  });
  const wrapEntryId = (account: string) => (account === accountUlid ? '1' : '2').repeat(32);
  const page = fn<WrapUpsClient['page']>(async (gameId, account) => ({
    accountUlid: account,
    gameId,
    entries:
      gameId === owningGameId ? [{ entryId: wrapEntryId(account), savedAt: observedAt }] : [],
    nextAfterEntryId: null,
  }));
  const read = fn<WrapUpsClient['read']>(async (gameId, account, entryId) =>
    gameId === owningGameId && entryId === wrapEntryId(account)
      ? {
          entryId,
          savedAt: observedAt,
          leftOff: account === accountUlid ? 'At the blue door.' : 'At the red door.',
          nextStep: account === accountUlid ? 'Check the map.' : 'Check the key.',
        }
      : null,
  );
  const client = {
    ...base.client,
    retroAchievementsProfiles: {
      selected: profile,
      find: async () => goalProfile,
      select: async () => goalProfile,
    },
    raPlayerGoal: {
      assess: readGoalAssessment,
      read: async () => null,
      clear: clearGoal,
      save: writeGoal,
    },
    raGameWrapUps: {
      page,
      read,
      save: async () => {
        throw new Error('Unexpected write from Home');
      },
    },
  } satisfies ApplicationClient;
  return {
    client,
    page,
    read,
    profile,
    other,
    switchProfile: () => {
      active = other;
      failNextProfileRead = true;
    },
  };
}

export const HomeReadsTheFeaturedGamesPrivateWrapUp: Story = {
  args: { initialEntry: '/home' },
  loaders: [async () => ({ fixture: await homeWrapUpFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as Awaited<ReturnType<typeof homeWrapUpFixture>>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as Awaited<ReturnType<typeof homeWrapUpFixture>>;
    const play = await canvas.findByRole('button', { name: 'Play' });
    const first = await canvas.findByText('Read saved wrap-up', { selector: 'summary' });
    await expect(fixture.page).not.toHaveBeenCalled();
    await expect(fixture.read).not.toHaveBeenCalled();
    await userEvent.click(first);
    await expect(await canvas.findByText('Check the map.')).toBeVisible();
    await expect(fixture.read).toHaveBeenLastCalledWith(owningGameId, accountUlid, '1'.repeat(32));
    await expect(play).toBeEnabled();

    const window = first.ownerDocument.defaultView ?? globalThis.window;
    await fireEvent.blur(window);
    await waitFor(() => expect(first.closest('details')).not.toHaveAttribute('open'));
    await expect(canvas.queryByText('Check the map.')).not.toBeInTheDocument();
    fixture.switchProfile();
    await fireEvent.focus(window);
    const retry = await canvas.findByRole('button', { name: 'Retry saved profile' });
    await expect(canvas.queryByText('Check the map.')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Check the key.')).not.toBeInTheDocument();
    await userEvent.click(retry);
    const next = await canvas.findByText('Read saved wrap-up', { selector: 'summary' });
    await expect(next.closest('details')).not.toHaveAttribute('open');
    await expect(canvas.queryByText('Check the map.')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Check the key.')).not.toBeInTheDocument();
    await userEvent.click(next);
    await expect(await canvas.findByText('Check the key.')).toBeVisible();
    await expect(fixture.read).toHaveBeenLastCalledWith(
      owningGameId,
      fixture.other.accountUlid,
      '2'.repeat(32),
    );

    const change = canvas.getByRole('button', { name: 'Change game' });
    await userEvent.click(change);
    await userEvent.click(await canvas.findByRole('button', { name: 'A different saved game' }));
    await expect(
      await canvas.findByRole('heading', { name: 'A different saved game' }),
    ).toBeVisible();
    await expect(canvas.queryByText('Check the key.')).not.toBeInTheDocument();
    await userEvent.click(await canvas.findByText('Read saved wrap-up', { selector: 'summary' }));
    await expect(
      await canvas.findByText('No wrap-up is available for this game and profile.'),
    ).toBeVisible();
    await expect(fixture.page).toHaveBeenLastCalledWith(
      owningGameId - 1,
      fixture.other.accountUlid,
      null,
    );
    await expect(fixture.read).toHaveBeenLastCalledWith(
      owningGameId,
      fixture.other.accountUlid,
      '2'.repeat(32),
    );

    await userEvent.click(change);
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await userEvent.click(await canvas.findByRole('button', { name: indexedGame.title }));
    await expect(await canvas.findByRole('heading', { name: indexedGame.title })).toBeVisible();
    const plan = canvas.getByRole('link', { name: 'View play plan' });
    await expect(plan).toHaveAttribute('href', `/game/${owningGameId}#game-play-plan`);
    plan.focus();
    await userEvent.keyboard('{Enter}');
    const destination = await canvas.findByRole('heading', { name: 'Play plan' });
    await waitFor(() => expect(destination).toHaveFocus());
  },
};

function homeRecoveryFixture() {
  const base = homeGameChoiceFixture();
  base.write.mockReset();
  const recent = fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecentPlay']>(
    async () => base.recent,
  );
  return {
    ...base,
    recent,
    client: {
      ...base.client,
      retroArchSetup: {
        ...base.client.retroArchSetup,
        readSaved: async () => null,
        readRecentPlay: recent,
      },
    } satisfies ApplicationClient,
  };
}

export const HomeChoiceFocusesTheAvailableRecoveryAction: Story = {
  args: { initialEntry: '/home' },
  loaders: [async () => ({ fixture: homeRecoveryFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof homeRecoveryFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent, loaded }) => {
    const { chosenGame, recent } = loaded.fixture as ReturnType<typeof homeRecoveryFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Change game' }));
    const search = await canvas.findByRole('searchbox', { name: 'Find a saved game' });
    await userEvent.type(search, chosenGame.title);
    const option = await canvas.findByRole('button', { name: chosenGame.title });
    option.focus();
    await userEvent.keyboard('{Enter}');
    const setup = await canvas.findByRole('link', { name: 'Set up RetroArch' });
    await waitFor(() => expect(setup).toHaveFocus());
    recent.mockRejectedValue(new Error('Recent play is unavailable.'));
    await userEvent.click(canvas.getByRole('button', { name: 'Change game' }));
    const reset = canvas.getByRole('button', { name: 'Use last played game' });
    reset.focus();
    await userEvent.keyboard('{Enter}');
    const retry = await canvas.findByRole('button', { name: 'Reload recent play' });
    await waitFor(() => expect(retry).toHaveFocus());
  },
};

export const HomeResetWaitsForTheRecentPlayRetry: Story = {
  args: { initialEntry: '/home' },
  loaders: [async () => ({ fixture: homeRecoveryFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof homeRecoveryFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent, loaded }) => {
    const { chosenGame, recent } = loaded.fixture as ReturnType<typeof homeRecoveryFixture>;
    await userEvent.click(await canvas.findByRole('button', { name: 'Change game' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await userEvent.click(await canvas.findByRole('button', { name: chosenGame.title }));
    await expect(await canvas.findByRole('link', { name: 'Set up RetroArch' })).toBeVisible();
    let finish: (() => void) | undefined;
    const pending = new Promise<null>((resolve) => {
      finish = () => resolve(null);
    });
    try {
      recent.mockRejectedValue(new Error('Recent play is unavailable.'));
      await userEvent.click(canvas.getByRole('button', { name: 'Change game' }));
      const reset = canvas.getByRole('button', { name: 'Use last played game' });
      reset.focus();
      await userEvent.keyboard('{Enter}');
      const retry = await canvas.findByRole('button', { name: 'Reload recent play' });
      await waitFor(() => expect(retry).toHaveFocus());
      recent.mockReturnValue(pending);
      await userEvent.keyboard('{Enter}');
      await expect(retry).toHaveAttribute('aria-disabled', 'true');
      await expect(canvas.getByRole('heading', { name: 'Home', level: 1 })).toHaveFocus();
      finish?.();
      await expect(
        await canvas.findByText('Play a checked game from Library to find it here.'),
      ).toBeVisible();
      await expect(canvas.getByRole('heading', { name: 'Home', level: 1 })).toHaveFocus();
    } finally {
      finish?.();
    }
  },
};

function homeChoiceRemovalFixture() {
  const base = homeGameChoiceFixture();
  const game = base.chosenGame;
  let chosen: typeof game | null = null;
  let removed = false;
  let deliver: (() => void) | undefined;
  type HomeChoice = NonNullable<ApplicationClient['homeGameChoice']>;
  const read = fn<HomeChoice['read']>(async () => chosen);
  const write = fn<HomeChoice['write']>(() => {
    chosen = game;
    return new Promise((resolve) => {
      deliver = () => resolve(game);
    });
  });
  return {
    ...base,
    read,
    write,
    deliver: () => deliver?.(),
    client: {
      ...base.client,
      homeGameChoice: { read, write },
      savedLibraryGames: {
        ...base.client.savedLibraryGames,
        page: async () => ({ games: removed ? [] : [game], nextAfterGameId: null }),
        remove: async () => {
          removed = true;
          chosen = null;
          return {
            ...game,
            inLibrary: false,
            removedAt: dateSource.fetchedAt,
            removalId: 'b'.repeat(32),
          };
        },
      },
    } satisfies ApplicationClient,
  };
}

export const LateHomeChoiceCannotRestoreRemovedMembership: Story = {
  args: { initialEntry: '/home' },
  loaders: [async () => ({ fixture: homeChoiceRemovalFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof homeChoiceRemovalFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent, loaded }) => {
    const { chosenGame, recent, read, write, deliver } = loaded.fixture as ReturnType<
      typeof homeChoiceRemovalFixture
    >;
    await userEvent.click(await canvas.findByRole('button', { name: 'Change game' }));
    try {
      await userEvent.click(await canvas.findByRole('button', { name: chosenGame.title }));
      await waitFor(() => expect(write).toHaveBeenCalledTimes(1));
      await userEvent.click(canvas.getByRole('link', { name: 'Open Library' }));
      await userEvent.click(
        await canvas.findByRole('button', { name: `Remove ${chosenGame.title} from Library` }),
      );
      await expect(
        await canvas.findByText(`Removed ${chosenGame.title} from Library.`),
      ).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: /^Home$/ }));
      await expect(await canvas.findByRole('heading', { name: recent.fileName })).toBeVisible();
      const previousReads = read.mock.calls.length;
      deliver();
      await waitFor(() => expect(read.mock.calls.length).toBeGreaterThan(previousReads));
      await expect(await canvas.findByRole('heading', { name: recent.fileName })).toBeVisible();
      await expect(
        canvas.queryByRole('heading', { name: chosenGame.title }),
      ).not.toBeInTheDocument();
    } finally {
      deliver();
    }
  },
};

const readGamePlayCopy = fn<RetroAchievementsClient['read']>(progressClient.retroAchievements.read);

function gameReturnAfterRecheck(
  afterRecheck: Awaited<ReturnType<RetroAchievementsClient['read']>>,
) {
  let checked = true;
  return {
    args: {
      initialEntry: `/game/${owningGameId}`,
      client: {
        ...gamePageClient,
        retroAchievements: { ...gamePageClient.retroAchievements, read: readGamePlayCopy },
        retroArchSetup: {
          ...gamePageClient.retroArchSetup,
          readGamePlayTargets: async () => (checked ? [homeTarget] : []),
          readActiveWindow,
          returnToWindow,
        },
      },
    },
    beforeEach: () => {
      resetProgressScenario();
      readSavedGame.mockReset();
      readGamePlayCopy.mockReset();
      checked = true;
      windowOpen = false;
      temporaryPlay.mockClear();
      returnToWindow.mockClear();
    },
    play: async ({ canvas, userEvent }) => {
      let finish: (() => void) | undefined;
      temporaryPlay.mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            windowOpen = true;
            finish = () => resolve({ state: 'interrupted' });
          }),
      );
      const play = await canvas.findByRole('button', { name: 'Play' });
      play.focus();
      await userEvent.keyboard('{Enter}');
      await confirmRetroArchLaunch(userEvent);
      try {
        const active = await canvas.findByRole('button', { name: 'Return to session' });
        await expect(active).toBe(play);
        await expect(active).toHaveFocus();
        const readsBeforeWithdrawal = readGamePlayCopy.mock.calls.length;
        checked = false;
        readGamePlayCopy.mockResolvedValue(afterRecheck);
        focusManager.setFocused(false);
        focusManager.setFocused(true);
        await waitFor(() =>
          expect(readGamePlayCopy.mock.calls.length).toBeGreaterThan(readsBeforeWithdrawal),
        );
        await expect(canvas.getByRole('button', { name: 'Return to session' })).toBe(active);
        await expect(active).toHaveFocus();
        await userEvent.keyboard('{Enter}');
        await waitFor(() =>
          expect(returnToWindow).toHaveBeenCalledWith(
            copyId,
            observation.fileSha256,
            compatible.listing.pageGameId,
            windowSessionId,
          ),
        );
        await expect(returnToWindow).toHaveBeenCalledTimes(1);
        await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      } finally {
        windowOpen = false;
        finish?.();
        focusManager.setFocused(undefined);
      }
      await waitFor(() =>
        expect(canvas.queryByRole('region', { name: 'Play setup' })).not.toBeInTheDocument(),
      );
      await expect(
        canvas.getByRole('heading', { name: indexedGame.title, level: 1 }),
      ).toHaveFocus();
    },
  } satisfies Story;
}

export const PlayAndReturnFromTheOwningGame = gameReturnAfterRecheck({
  identity: { ...compatible, state: 'unknown' },
  ownership: { state: 'matched', game: indexedGame },
});

export const ReturnToTheGameSessionAfterTheSourceChanges = gameReturnAfterRecheck({
  identity: { ...compatible, state: 'copy_changed' },
  ownership: { state: 'hash_unavailable' },
});

export const ANonOwningGameDoesNotBorrowTheRecentCopy: Story = {
  args: {
    initialEntry: `/game/${owningGameId + 1}`,
    client: {
      ...gamePageClient,
      retroAchievements: {
        ...gamePageClient.retroAchievements,
        readSavedGame: async (gameId) => ({
          gameId,
          title: 'Synthetic game without a verified copy',
          sourceUrl: `https://retroachievements.org/game/${gameId}`,
          capturedAt: dateSource.fetchedAt,
          captureSha256: dateSource.responseSha256,
          source: { kind: 'saved_library_page' },
        }),
        readProgress: async () => null,
      },
    },
  },
  play: async ({ canvas }) => {
    await expect(
      await canvas.findByRole('heading', {
        name: 'Synthetic game without a verified copy',
        level: 1,
      }),
    ).toBeVisible();
    await expect(canvas.queryByRole('region', { name: 'Play setup' })).not.toBeInTheDocument();
    await expect(canvas.getByRole('link', { name: 'Open Library' })).toBeVisible();
  },
};

const gamePlayTargets = fn<NonNullable<ApplicationClient['retroArchSetup']>['readGamePlayTargets']>(
  async () => [homeTarget],
);
const directGamePlayClient = {
  ...gamePageClient,
  retroArchSetup: {
    ...gamePageClient.retroArchSetup,
    readRecentPlay: async () => null,
    readGamePlayTargets: gamePlayTargets,
  },
} satisfies ApplicationClient;

type RetroArchActivity = Awaited<
  ReturnType<NonNullable<ApplicationClient['retroArchSetup']>['readActivity']>
>;

async function checkedLaunchFixture() {
  const history = createMemoryHistory({ initialEntries: ['/library'] });
  let activity: RetroArchActivity = { state: 'idle' };
  let end = () => {};
  let observedState: RetroArchActivity['state'] | undefined;
  let reads = 0;
  const readActivity = async () => {
    observedState = activity.state;
    reads += 1;
    return activity;
  };
  const play = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(() => {
    activity = { state: 'preparing' };
    return new Promise((resolve) => {
      end = () => {
        activity = { state: 'idle' };
        resolve({ state: 'interrupted' });
      };
    });
  });
  const reviewed = await temporaryPlayClient.retroArchSetup.readSaved();
  // Core reports canonical Windows paths after verifying the paths from setup.
  const prefix = String.fromCharCode(92, 92, 63, 92);
  const setup = { executable: prefix + reviewed.executable, core: prefix + reviewed.core };
  return {
    history,
    client: {
      ...temporaryPlayClient,
      id: 'session-opens-after-checked-launch',
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readActivity,
        play,
      },
    } satisfies ApplicationClient,
    play,
    observedState: () => observedState,
    readCount: () => reads,
    end: () => end(),
    run: (sourceSha256: string) => {
      activity = {
        state: 'running',
        request: {
          scope: { copyId, sourceSha256, pageGameId: compatible.listing.pageGameId },
          fileName: 'Orbit Runner.nes',
          system: 'nes_famicom',
          raHash: observation.raHash,
          listingCaptureSha256: null,
          ownerGameId: null,
          setup,
          session: 'temporary_play',
          inputSnapshotId: null,
        },
      };
    },
  };
}

export const ACheckedLaunchOpensSessionWithoutInterruptingNavigation: Story = {
  loaders: [async () => ({ fixture: await checkedLaunchFixture() })],
  render: (args, { loaded }) => {
    const { client, history } = loaded.fixture as Awaited<ReturnType<typeof checkedLaunchFixture>>;
    return <ApplicationScenario {...args} client={client} history={history} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { history, play, observedState, readCount, run, end } = loaded.fixture as Awaited<
      ReturnType<typeof checkedLaunchFixture>
    >;
    const waitForActivity = (state: RetroArchActivity['state']) =>
      waitFor(() => expect(observedState()).toBe(state));

    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    try {
      await userEvent.click(await canvas.findByRole('button', { name: 'Play temporarily' }));
      await confirmRetroArchLaunch(userEvent);
      await waitForActivity('preparing');
      await expect(history.location.pathname).toBe('/library');

      const beforeWrongActivity = readCount();
      run('e'.repeat(64));
      await waitFor(() => expect(readCount()).toBeGreaterThan(beforeWrongActivity + 1), {
        timeout: 4_000,
      });
      await expect(observedState()).toBe('running');
      await expect(history.location.pathname).toBe('/library');

      run(observation.fileSha256);
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toHaveFocus();
      await expect(canvas.getByText('Orbit Runner.nes')).toBeVisible();
      await expect(play).toHaveBeenCalledTimes(1);
      await userEvent.click(canvas.getByRole('button', { name: 'Back to Library' }));
      await expect(await canvas.findByRole('button', { name: 'Close file details' })).toBeVisible();
      await expect(history.location.pathname).toBe('/library');
      end();
      await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
      await waitForActivity('idle');

      await userEvent.click(await canvas.findByRole('button', { name: 'Play temporarily' }));
      await confirmRetroArchLaunch(userEvent);
      await waitForActivity('preparing');
      await userEvent.click(canvas.getByRole('link', { name: 'Home' }));
      await expect(await canvas.findByRole('heading', { name: 'Home' })).toHaveFocus();
      run(observation.fileSha256);
      await waitForActivity('running');
      await expect(history.location.pathname).toBe('/home');
      await expect(canvas.getByRole('link', { name: 'Return to session' })).toBeVisible();
      await expect(play).toHaveBeenCalledTimes(2);
    } finally {
      end();
    }
  },
};

const readRecoveredSession = fn<NonNullable<ApplicationClient['retroArchSetup']>['readActivity']>();

export const SessionReadsTheRunningRequestWithoutASubmission: Story = {
  args: {
    initialEntry: '/session',
    client: {
      ...directGamePlayClient,
      retroArchSetup: {
        ...directGamePlayClient.retroArchSetup,
        readActivity: readRecoveredSession,
      },
    },
  },
  beforeEach: () => {
    readRecoveredSession
      .mockReset()
      .mockRejectedValueOnce(new Error('Session read failed'))
      .mockResolvedValueOnce({ state: 'preparing' });
    readRecoveredSession.mockResolvedValue({
      state: 'running',
      request: {
        scope: {
          copyId: homeTarget.copyId,
          sourceSha256: homeTarget.sourceSha256,
          pageGameId: homeTarget.pageGameId,
        },
        fileName: homeTarget.fileName,
        system: homeTarget.system,
        raHash: homeTarget.raHash,
        listingCaptureSha256: null,
        ownerGameId: owningGameId,
        setup: { executable: 'retroarch.exe', core: 'fceumm_libretro.dll' },
        session: 'record_checkpoint',
        inputSnapshotId: 'earlier-checkpoint',
      },
    });
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Could not check for a current session.')).toBeVisible();
    const retry = await canvas.findByRole('button', { name: 'Check current session again' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Preparing the RetroArch launch.')).toBeVisible();
    await expect(await canvas.findByText('Load the checkpoint and keep a new one')).toBeVisible();
    const heading = canvas.getByRole('heading', { name: 'Session' });
    await expect(heading).toHaveFocus();
    readRecoveredSession.mockRejectedValue(new Error('Session refresh failed'));
    await expect(
      await canvas.findByRole('heading', { name: 'Last checked launch request' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to Home' }));
    const active = await canvas.findByRole('link', { name: 'Return to session' });
    await expect(
      canvas.getByText('Could not check the current session. Open Session to check again.'),
    ).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Play' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(active);
    const game = await canvas.findByRole('link', { name: `Open Game ${owningGameId}` });
    await expect(game).toHaveAttribute('href', `/game/${owningGameId}`);
    game.focus();
    readRecoveredSession.mockResolvedValue({ state: 'idle' });
    await expect(await canvas.findByText('No current RetroArch session.')).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Session' })).toHaveFocus();
  },
};

const readShortLaunch = fn<NonNullable<ApplicationClient['retroArchSetup']>['readActivity']>();
const readShortLaunchSnapshot =
  fn<NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']>();

export const HomeRefreshesWhenTheSessionEndsBetweenReads: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...directGamePlayClient,
      retroArchSetup: {
        ...directGamePlayClient.retroArchSetup,
        readActivity: readShortLaunch,
        readRecentPlay: async () => homeTarget,
        readCheckpoint: readShortLaunchSnapshot,
      },
    },
  },
  beforeEach: () => {
    readShortLaunch.mockReset().mockResolvedValue({ state: 'preparing' });
    readShortLaunchSnapshot.mockReset().mockResolvedValue(null);
  },
  play: async ({ canvas }) => {
    const play = await canvas.findByRole('button', { name: 'Play' });
    await expect(play).toHaveAttribute('aria-disabled', 'true');
    await expect(readShortLaunchSnapshot).toHaveBeenCalled();
    readShortLaunchSnapshot.mockResolvedValue(checkpoint);
    readShortLaunch.mockResolvedValue({ state: 'idle' });
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await expect(resume).not.toHaveAttribute('aria-disabled', 'true');
  },
};

export const PlayTheUniqueCheckedCopyFromADirectGameLink: Story = {
  args: { initialEntry: `/game/${owningGameId}`, client: directGamePlayClient },
  beforeEach: () => {
    resetProgressScenario();
    readSavedGame.mockReset();
    temporaryPlay.mockReset();
    gamePlayTargets.mockReset();
    gamePlayTargets.mockRejectedValueOnce(new Error('The workspace could not be read.'));
  },
  play: async ({ canvas, userEvent }) => {
    const retry = await canvas.findByRole('button', { name: 'Retry copy lookup' });
    await expect(canvas.queryByRole('button', { name: 'Play' })).not.toBeInTheDocument();
    retry.focus();
    await userEvent.keyboard('{Enter}');
    const setup = within(await canvas.findByRole('region', { name: 'Play setup' }));
    await expect(setup.getByText(homeTarget.fileName)).toBeVisible();
    await expect(canvas.getByRole('heading', { name: indexedGame.title, level: 1 })).toHaveFocus();

    const play = setup.getByRole('button', { name: 'Play' });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await waitFor(() =>
      expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: owningGameId,
        }),
      ),
    );
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
    await expect(play).toHaveFocus();
  },
};

export const MultipleCheckedCopiesRequireAChoiceInLibrary: Story = {
  args: { initialEntry: `/game/${owningGameId}`, client: directGamePlayClient },
  beforeEach: () => {
    resetProgressScenario();
    readSavedGame.mockReset();
    gamePlayTargets.mockReset();
    gamePlayTargets.mockResolvedValueOnce([
      homeTarget,
      { ...homeTarget, copyId: 'another-orbit-copy', fileName: 'Orbit Runner alternate.nes' },
    ]);
  },
  play: async ({ canvas, userEvent }) => {
    const choose = await canvas.findByRole('link', { name: 'Choose a copy in Library' });
    await expect(canvas.queryByRole('button', { name: 'Play' })).not.toBeInTheDocument();
    choose.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: 'Your library', level: 1 }),
    ).toBeVisible();
  },
};

export const ReassignedGameDoesNotBorrowTheActiveSession: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [
    async () => {
      const otherGame = { ...indexedGame, gameId: owningGameId + 1, title: 'New checked owner' };
      const history = createMemoryHistory({ initialEntries: [`/game/${owningGameId}`] });
      let owner = indexedGame;
      const client = {
        ...gamePageClient,
        retroArchSetup: {
          ...gamePageClient.retroArchSetup,
          readGamePlayTargets: async (gameId) => (gameId === owner.gameId ? [homeTarget] : []),
          readActiveWindow,
        },
        retroAchievements: {
          ...gamePageClient.retroAchievements,
          read: async () => ({
            identity: compatible,
            ownership: { state: 'matched', game: owner },
          }),
          readSavedGame: async (gameId) => ({
            gameId,
            title: gameId === owningGameId ? indexedGame.title : otherGame.title,
            sourceUrl: `https://retroachievements.org/game/${gameId}`,
            capturedAt: dateSource.fetchedAt,
            captureSha256: dateSource.responseSha256,
            source: { kind: 'saved_library_page' },
          }),
        },
      } satisfies ApplicationClient;
      return {
        fixture: {
          client,
          history,
          reassign: () => {
            owner = otherGame;
          },
          otherGame,
        },
      };
    },
  ],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as {
      client: ApplicationClient;
      history: ReturnType<typeof createMemoryHistory>;
    };
    return <ApplicationScenario {...args} client={fixture.client} history={fixture.history} />;
  },
  beforeEach: () => {
    resetProgressScenario();
    windowOpen = false;
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { reassign, otherGame, history } = loaded.fixture as {
      reassign: () => void;
      otherGame: RaGameOwner;
      history: ReturnType<typeof createMemoryHistory>;
    };
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () => resolve({ state: 'interrupted' });
        }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Play' }));
    await confirmRetroArchLaunch(userEvent);
    try {
      await canvas.findByRole('button', { name: 'Return to session' });
      reassign();
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      history.push(`/game/${otherGame.gameId}`);
      await canvas.findByRole('heading', { name: otherGame.title, level: 1 });
      await expect(
        await canvas.findByText('Another RetroArch session is in progress.'),
      ).toBeVisible();
      const play = await canvas.findByRole('button', { name: 'Play' });
      await expect(play).toHaveAttribute('aria-disabled', 'true');
      await expect(
        canvas.queryByRole('button', { name: 'Return to session' }),
      ).not.toBeInTheDocument();
      history.push(`/game/${owningGameId}`);
      await canvas.findByRole('heading', { name: indexedGame.title, level: 1 });
      await expect(await canvas.findByRole('button', { name: 'Return to session' })).toBeVisible();
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
    } finally {
      windowOpen = false;
      finish?.();
      focusManager.setFocused(undefined);
    }
  },
};

function directGameSessionFixture() {
  const scan = createScanActivityScenario(true);
  const lookup = fn<NonNullable<ApplicationClient['retroArchSetup']>['readGamePlayTargets']>(
    async () => [homeTarget],
  );
  const identity = fn<RetroAchievementsClient['read']>(progressClient.retroAchievements.read);
  return {
    scan,
    lookup,
    identity,
    client: {
      ...directGamePlayClient,
      readLibraryOverview: () => scan.readLibraryOverview(),
      readScanActivity: scan.readScanActivity,
      watchScanUpdates: scan.watchScanUpdates,
      retroAchievements: { ...directGamePlayClient.retroAchievements, read: identity },
      retroArchSetup: {
        ...directGamePlayClient.retroArchSetup,
        readGamePlayTargets: lookup,
        readActiveWindow,
      },
    } satisfies ApplicationClient,
  };
}

export const EndingTheSessionWaitsForCurrentCopyEvidence: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [async () => ({ fixture: directGameSessionFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof directGameSessionFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: () => {
    resetProgressScenario();
    readSavedGame.mockReset();
    windowOpen = false;
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { scan, lookup, identity } = loaded.fixture as ReturnType<
      typeof directGameSessionFixture
    >;
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () => resolve({ state: 'interrupted' });
        }),
    );
    let releaseLookup: () => void = () => {};
    try {
      await userEvent.click(await canvas.findByRole('button', { name: 'Play' }));
      await confirmRetroArchLaunch(userEvent);
      const active = await canvas.findByRole('button', { name: 'Return to session' });
      active.focus();
      const previousReads = identity.mock.calls.length;
      identity.mockResolvedValue({
        identity: { ...compatible, state: 'copy_changed' },
        ownership: { state: 'hash_unavailable' },
      });
      scan.finishWithoutEvent();
      await waitFor(() => expect(identity.mock.calls.length).toBeGreaterThan(previousReads));
      await expect(active).toHaveFocus();
      const refreshed = new Promise<RetroArchPlayTarget[]>((resolve) => {
        releaseLookup = () => resolve([]);
      });
      const readsBeforeExit = lookup.mock.calls.length;
      lookup.mockReturnValue(refreshed);
      windowOpen = false;
      finish?.();
      await waitFor(() => expect(lookup.mock.calls.length).toBeGreaterThan(readsBeforeExit));
      const play = await canvas.findByRole('button', { name: 'Play' });
      await expect(play).toHaveAttribute('aria-disabled', 'true');
      await userEvent.keyboard('{Enter}');
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      releaseLookup();
      await expect(
        await canvas.findByRole('link', { name: 'Check files in Library' }),
      ).toBeVisible();
      await expect(
        canvas.getByRole('heading', { name: indexedGame.title, level: 1 }),
      ).toHaveFocus();
    } finally {
      windowOpen = false;
      finish?.();
      releaseLookup();
    }
  },
};

function missedScanCompletionFixture() {
  const scan = createScanActivityScenario(true);
  let copyIsCurrent = true;
  return {
    client: {
      ...directGamePlayClient,
      readLibraryOverview: () => scan.readLibraryOverview(),
      readScanActivity: scan.readScanActivity,
      watchScanUpdates: scan.watchScanUpdates,
      retroArchSetup: {
        ...directGamePlayClient.retroArchSetup,
        readGamePlayTargets: async () => (copyIsCurrent ? [homeTarget] : []),
      },
    } satisfies ApplicationClient,
    completeScan() {
      copyIsCurrent = false;
      scan.finishWithoutEvent();
    },
  };
}

export const GameWithdrawsAStaleCopyAfterAMissedScanEvent: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [async () => ({ fixture: missedScanCompletionFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof missedScanCompletionFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: () => {
    resetProgressScenario();
    readSavedGame.mockReset();
  },
  play: async ({ canvas, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof missedScanCompletionFixture>;
    const setup = within(await canvas.findByRole('region', { name: 'Play setup' }));
    await expect(setup.getByText(homeTarget.fileName)).toBeVisible();
    await expect(await canvas.findByText('3 files examined')).toBeVisible();

    fixture.completeScan();
    await expect(await canvas.findByText(/3 files read/, {}, { timeout: 4000 })).toBeVisible();
    const recovery = await canvas.findByRole('link', { name: 'Check files in Library' });
    await expect(recovery).toBeVisible();
    await expect(canvas.queryByRole('region', { name: 'Play setup' })).not.toBeInTheDocument();
  },
};

export const AnUnavailableGameKeepsLibraryReachable: Story = {
  args: { initialEntry: '/game/910000009', client: gamePageClient },
  beforeEach: () => {
    readSavedGame.mockReset();
    readGamePageProgress.mockClear();
    readSavedGame.mockRejectedValueOnce(new Error('The saved index is unavailable.'));
  },
  play: async ({ canvas, userEvent }) => {
    const retry = await canvas.findByRole('button', { name: 'Retry saved game' });
    await expect(canvas.getByRole('alert')).toHaveTextContent('Couldn’t open the saved game.');
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('No saved game matches this ID.')).toBeVisible();
    await expect(
      canvas.getByRole('heading', { level: 1, name: 'Game achievements' }),
    ).toHaveFocus();
    await expect(readSavedGame).toHaveBeenLastCalledWith(910000009);
    await expect(readGamePageProgress).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('link', { name: 'Open Library' }));
    await expect(
      await canvas.findByRole('heading', { level: 1, name: 'Your library' }),
    ).toBeVisible();
  },
};

const readGameViewSets = fn<SetClient['read']>(async (gameId) => {
  const capture = setCapture(gameId);
  return {
    ...capture,
    sets: [
      ...capture.sets,
      {
        setId: 72,
        kind: 'challenge',
        title: 'Synthetic time trial',
        publishedAchievements: 2,
        updatedAt: observedAt,
      },
    ],
  };
});

const readUnplayedCopy = fn<RetroAchievementsClient['read']>(progressClient.retroAchievements.read);
const readRecentForCheckedCopy = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readRecentPlay']
>(async () => null);
const readCheckedCopyCapabilities = fn<ApplicationClient['readCapabilities']>();
let releaseCheckedCopyCapabilities = () => {};

export const PlayTheCheckedLibraryCopyFromTheGamePage: Story = {
  args: {
    initialEntry: '/library',
    client: {
      ...gamePageClient,
      readCapabilities: readCheckedCopyCapabilities,
      retroAchievements: { ...gamePageClient.retroAchievements, read: readUnplayedCopy },
      retroAchievementsSets: { read: readGameViewSets, refresh: refreshSets },
      retroArchSetup: {
        ...gamePageClient.retroArchSetup,
        readRecentPlay: readRecentForCheckedCopy,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    readUnplayedCopy.mockReset();
    readGameViewSets.mockReset();
    readRecentForCheckedCopy.mockReset();
    temporaryPlay.mockReset();
    readCheckedCopyCapabilities.mockReset();
    const pending = new Promise<void>((resolve) => {
      releaseCheckedCopyCapabilities = resolve;
    });
    readCheckedCopyCapabilities.mockImplementation(async () => {
      await pending;
      return gamePageClient.readCapabilities();
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ }));
    const link = await canvas.findByRole('link', { name: 'View achievements' });
    link.focus();
    await userEvent.keyboard('{Enter}');
    await canvas.findByRole('heading', { name: indexedGame.title, level: 1 });

    readUnplayedCopy.mockRejectedValueOnce(new Error('The workspace could not be read.'));
    releaseCheckedCopyCapabilities();
    await expect(
      await canvas.findByText('Could not check this copy. The workspace could not be read.'),
    ).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Play' })).not.toBeInTheDocument();
    const retry = canvas.getByRole('button', { name: 'Retry copy check' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    const readiness = within(await canvas.findByRole('region', { name: 'Play setup' }));
    const play = readiness.getByRole('button', { name: 'Play' });
    await expect(readiness.getByText(homeTarget.fileName)).toBeVisible();

    const selector = await canvas.findByRole('combobox', { name: 'View set' });
    await userEvent.selectOptions(selector, '71');
    await expect(await canvas.findByText('Challenge · 1 published achievement')).toBeVisible();
    await expect(play).toBeVisible();
    temporaryPlay.mockImplementationOnce(async () => {
      readUnplayedCopy.mockResolvedValue({
        identity: { ...compatible, state: 'unknown' },
        ownership: { state: 'matched', game: indexedGame },
      });
      return { state: 'listing_unverified' };
    });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await waitFor(() =>
      expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: owningGameId,
        }),
      ),
    );

    await expect(
      await canvas.findByText('This copy is no longer ready to play. Check it again in Library.'),
    ).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'Check file in Library' })).toBeVisible();
    await expect(play).not.toBeInTheDocument();
    await expect(canvas.getByRole('heading', { name: indexedGame.title, level: 1 })).toHaveFocus();
    await expect(readRecentForCheckedCopy).not.toHaveBeenCalled();
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
  },
};

export const BrowseTheSavedSetWithoutBorrowingBaseAchievements: Story = {
  args: {
    initialEntry: `/game/${owningGameId}?set=71`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: readGameViewSets, refresh: refreshSets },
    },
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    readGamePageProgress.mockClear();
    readGameViewSets.mockReset();
    refreshSets.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const selector = await canvas.findByRole('combobox', { name: 'View set' });
    await expect(
      await canvas.findByRole('heading', { name: 'Synthetic time trial' }),
    ).toBeVisible();
    await expect(selector).toHaveValue('71');
    await expect(canvas.getByText('Challenge · 1 published achievement')).toBeVisible();
    await expect(
      canvas.getByText('The saved achievement list for this set is unavailable.'),
    ).toBeVisible();
    await expect(readGamePageProgress).not.toHaveBeenCalled();
    await expect(canvas.getByRole('option', { name: 'Set 71 · Synthetic time trial' })).toHaveValue(
      '71',
    );
    await expect(canvas.getByRole('option', { name: 'Set 72 · Synthetic time trial' })).toHaveValue(
      '72',
    );

    selector.focus();
    await userEvent.selectOptions(selector, '72');
    await expect(await canvas.findByText('Challenge · 2 published achievements')).toBeVisible();
    await userEvent.selectOptions(selector, '');
    await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
    await expect(selector).toHaveFocus();

    await userEvent.selectOptions(selector, '71');
    await expect(
      await canvas.findByRole('heading', { name: 'Synthetic time trial' }),
    ).toBeVisible();
    await expect(canvas.queryByRole('rowheader', { name: /Lantern Gate/ })).not.toBeInTheDocument();
    const capture = setCapture(owningGameId);
    readGameViewSets.mockResolvedValue({
      ...capture,
      sets: capture.sets.filter((set) => set.kind === 'base'),
    });
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(
        await canvas.findByText('This set is unavailable in the saved catalog. Showing Base.'),
      ).toBeVisible();
      await expect(selector).toHaveValue('');
      await expect(selector).toHaveFocus();
      await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
      await expect(refreshSets).not.toHaveBeenCalled();

      const reload = canvas.getByRole('button', { name: 'Reload saved progress' });
      reload.focus();
      await expect(reload).toHaveFocus();
      readGameViewSets.mockReset();
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByText('Challenge · 1 published achievement')).toBeVisible();
      await expect(reload).not.toBeInTheDocument();
      await expect(selector).toHaveFocus();
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

type GoalClient = NonNullable<ApplicationClient['raPlayerGoal']>;
type GoalProfiles = NonNullable<ApplicationClient['retroAchievementsProfiles']>;
const goalProfile = {
  accountUlid,
  displayName: 'Synthetic player',
  hardcorePoints: 0,
  casualPoints: 0,
  rankTracking: 'tracked',
  sourceUrl: `https://retroachievements.org/API/API_GetUserProfile.php?u=${accountUlid}`,
  fetchedAt: observedAt,
  responseSha256: 'e'.repeat(64),
} as const;
const goalProfileSelection = fn<GoalProfiles['selected']>(async () => goalProfile);
type WrapUpsClient = NonNullable<ApplicationClient['raGameWrapUps']>;
let storedWrapUp: Awaited<ReturnType<WrapUpsClient['read']>> = null;
const writeWrapUp = fn<WrapUpsClient['save']>(
  async (_game, _profile, entryId, leftOff, nextStep) => {
    storedWrapUp = { entryId, leftOff, nextStep, savedAt: observedAt };
    return { entryId, savedAt: observedAt, added: true };
  },
);
const selectedWrapUpProfile = fn<GoalProfiles['selected']>(async () => goalProfile);
const reselectWrapUpProfile = fn<GoalProfiles['select']>(async () => goalProfile);
const readWrapUp = fn<WrapUpsClient['read']>(async () => storedWrapUp);
const pageWrapUps = fn<WrapUpsClient['page']>(async (gameId, accountUlid) => ({
  gameId,
  accountUlid,
  entries: storedWrapUp ? [{ entryId: storedWrapUp.entryId, savedAt: storedWrapUp.savedAt }] : [],
  nextAfterEntryId: null,
}));

const wrapUpStoryArgs = {
  initialEntry: `/game/${owningGameId}`,
  client: {
    ...gamePageClient,
    retroAchievementsProfiles: {
      selected: selectedWrapUpProfile,
      find: async () => goalProfile,
      select: reselectWrapUpProfile,
    },
    raGameWrapUps: {
      page: pageWrapUps,
      read: readWrapUp,
      save: writeWrapUp,
    },
  },
} satisfies NonNullable<Story['args']>;

export const GameRetriesAPrivateWrapUp: Story = {
  args: wrapUpStoryArgs,
  beforeEach: () => {
    storedWrapUp = null;
    selectedWrapUpProfile.mockReset();
    readWrapUp.mockReset();
    pageWrapUps.mockReset();
    reselectWrapUpProfile.mockReset();
    reselectWrapUpProfile.mockRejectedValueOnce(
      new Error('The profile selection could not be saved.'),
    );
    writeWrapUp.mockReset();
    writeWrapUp
      .mockRejectedValueOnce(
        new ApplicationError({
          code: 'database_error',
          message: 'Could not write to the workspace.',
        }),
      )
      .mockRejectedValueOnce(
        new ApplicationError({
          code: 'invalid_ra_account_identifier',
          message: 'The selected RetroAchievements profile changed.',
        }),
      );
  },
  play: async ({ canvas, userEvent }) => {
    const panel = await canvas.findByRole('region', { name: 'Wrap-ups' });
    const wrapUps = within(panel);
    await fireEvent.focus(panel.ownerDocument.defaultView ?? globalThis.window);
    const write = await wrapUps.findByRole('button', { name: 'Write a wrap-up' });
    await userEvent.click(write);
    const left = await wrapUps.findByRole('textbox', { name: 'Where I left off' });
    await expect(left).toHaveFocus();
    const save = wrapUps.getByRole('button', { name: 'Save wrap-up' });
    await expect(save).toHaveAttribute('aria-disabled', 'true');
    await userEvent.type(left, 'At the blue door.');
    const next = wrapUps.getByRole('textbox', { name: 'My next step' });
    await userEvent.type(next, 'Check the map.');
    await userEvent.tab();
    await expect(save).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await wrapUps.findByRole('alert')).toHaveTextContent('Couldn’t save the wrap-up.');
    await expect(left).toHaveValue('At the blue door.');
    await expect(next).toHaveValue('Check the map.');
    await expect(wrapUps.queryByText('Wrap-up saved.')).not.toBeInTheDocument();
    await expect(save).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await wrapUps.findByRole('alert')).toHaveTextContent(
      'Your draft is ready to resume',
    );
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    const switchBack = wrapUps.getByRole('button', { name: 'Switch back to Synthetic player' });
    await expect(switchBack).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await wrapUps.findByText(/Couldn’t switch profiles/)).toBeVisible();
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    await userEvent.keyboard('{Enter}');
    const restoredLeft = await wrapUps.findByRole('textbox', { name: 'Where I left off' });
    await expect(restoredLeft).toHaveFocus();
    await expect(restoredLeft).toHaveValue('At the blue door.');
    await expect(wrapUps.getByRole('textbox', { name: 'My next step' })).toHaveValue(
      'Check the map.',
    );
    await expect(reselectWrapUpProfile).toHaveBeenNthCalledWith(2, accountUlid);
    await userEvent.tab();
    await userEvent.tab();
    await userEvent.keyboard('{Enter}');
    await expect(await wrapUps.findByText('Wrap-up saved.')).toBeVisible();
    await expect(wrapUps.getByRole('button', { name: 'Write a wrap-up' })).toHaveFocus();
    const entryId = writeWrapUp.mock.calls[0]?.[2];
    await expect(entryId).toMatch(/^[a-f0-9]{32}$/);
    await expect(writeWrapUp).toHaveBeenNthCalledWith(
      2,
      owningGameId,
      accountUlid,
      entryId,
      'At the blue door.',
      'Check the map.',
    );
    await expect(writeWrapUp).toHaveBeenNthCalledWith(
      3,
      owningGameId,
      accountUlid,
      entryId,
      'At the blue door.',
      'Check the map.',
    );
    await expect(pageWrapUps).not.toHaveBeenCalled();
    await expect(wrapUps.queryByRole('button', { name: /^Read wrap-up/ })).not.toBeInTheDocument();
    const history = wrapUps.getByText('Earlier wrap-ups', { selector: 'summary' });
    await userEvent.click(history);
    const open = await wrapUps.findByRole('button', { name: /^Read wrap-up/ });
    await expect(readWrapUp).not.toHaveBeenCalled();
    await expect(wrapUps.queryByText('At the blue door.')).not.toBeInTheDocument();
    await userEvent.click(open);
    await expect(await wrapUps.findByText('At the blue door.')).toBeVisible();
    await expect(wrapUps.getByText('Check the map.')).toBeVisible();
    await expect(readWrapUp).toHaveBeenCalledWith(owningGameId, accountUlid, entryId);
    await userEvent.click(history);
    await waitFor(async () =>
      expect(wrapUps.queryByText('At the blue door.')).not.toBeInTheDocument(),
    );
    let rejectChanged: (error: Error) => void = () => {};
    pageWrapUps.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          rejectChanged = reject;
        }),
    );
    await userEvent.click(history);
    await expect(await wrapUps.findByText('Reading earlier wrap-ups…')).toBeVisible();
    await expect(wrapUps.queryByRole('button', { name: /^Read wrap-up/ })).not.toBeInTheDocument();
    rejectChanged(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    await expect(await wrapUps.findByRole('alert')).toHaveTextContent(
      'The selected RetroAchievements profile changed.',
    );
    await expect(wrapUps.queryByText('At the blue door.')).not.toBeInTheDocument();
  },
};

function gameWrapUpWindowFixture() {
  const other = {
    ...goalProfile,
    accountUlid: '00000000000000000000000ABD',
    displayName: 'Second fixture profile',
  };
  let active: Awaited<ReturnType<GoalProfiles['selected']>> = goalProfile;
  let failNext = false;
  let delayNext = false;
  let finishRead: () => void = () => undefined;
  const selected = fn<GoalProfiles['selected']>(async () => {
    if (delayNext) {
      delayNext = false;
      const captured = active;
      return new Promise((resolve) => {
        finishRead = () => resolve(captured);
      });
    }
    if (failNext) {
      failNext = false;
      throw new Error('Profile check interrupted');
    }
    return active;
  });
  const page = fn<WrapUpsClient['page']>(async (gameId, profile) => ({
    gameId,
    accountUlid: profile,
    entries: [{ entryId: '1'.repeat(32), savedAt: observedAt }],
    nextAfterEntryId: null,
  }));
  const read = fn<WrapUpsClient['read']>(async (_gameId, profile, entryId) => ({
    entryId,
    savedAt: observedAt,
    leftOff:
      profile === accountUlid
        ? 'Blue door from the first profile.'
        : 'Red door from the second profile.',
    nextStep: '',
  }));
  let refuseSave: () => void = () => undefined;
  const save = fn<WrapUpsClient['save']>(
    async () =>
      new Promise((_resolve, reject) => {
        refuseSave = () =>
          reject(
            new ApplicationError({
              code: 'invalid_ra_account_identifier',
              message: 'The selected RetroAchievements profile changed.',
            }),
          );
      }),
  );
  const client = {
    ...wrapUpStoryArgs.client,
    retroAchievementsProfiles: {
      selected,
      find: async () => goalProfile,
      select: async () => goalProfile,
    },
    raGameWrapUps: { page, read, save },
  } satisfies ApplicationClient;
  return {
    client,
    page,
    read,
    save,
    selected,
    delayNextRead: () => {
      delayNext = true;
    },
    finishOldRead: () => finishRead(),
    selectSecondWithFailedRead: () => {
      active = other;
      failNext = true;
    },
    refuseSave: () => refuseSave(),
    selectSecond: () => {
      active = other;
    },
    returnToFirstWithFailedRead: () => {
      active = goalProfile;
      failNext = true;
    },
  };
}

export const GameHidesPrivateWrapUpAcrossWindowRefocus: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [() => ({ fixture: gameWrapUpWindowFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    const panel = await canvas.findByRole('region', { name: 'Wrap-ups' });
    const wrapUps = within(panel);
    const view = panel.ownerDocument.defaultView ?? globalThis.window;
    await userEvent.click(await wrapUps.findByRole('button', { name: 'Write a wrap-up' }));
    await userEvent.type(
      wrapUps.getByRole('textbox', { name: 'Where I left off' }),
      'Hold this first profile draft.',
    );
    const readEarlier = async () => {
      await userEvent.click(wrapUps.getByText('Earlier wrap-ups', { selector: 'summary' }));
      await userEvent.click(await wrapUps.findByRole('button', { name: /^Read wrap-up/ }));
    };
    await readEarlier();
    await expect(await wrapUps.findByText('Blue door from the first profile.')).toBeVisible();
    await userEvent.click(wrapUps.getByRole('button', { name: 'Save wrap-up' }));
    await waitFor(() => expect(fixture.save).toHaveBeenCalledTimes(1));

    await fireEvent.blur(view);
    await waitFor(() => expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument());
    await expect(wrapUps.queryByText('Blue door from the first profile.')).not.toBeInTheDocument();
    fixture.selectSecond();
    fixture.refuseSave();
    await fireEvent.focus(view);
    await expect(await wrapUps.findByText('Second fixture profile')).toBeVisible();
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    await expect(wrapUps.queryByText('Blue door from the first profile.')).not.toBeInTheDocument();
    await expect(fixture.read).toHaveBeenCalledTimes(1);
    await readEarlier();
    await expect(await wrapUps.findByText('Red door from the second profile.')).toBeVisible();

    await fireEvent.blur(view);
    fixture.returnToFirstWithFailedRead();
    await fireEvent.focus(view);
    const retry = await wrapUps.findByRole('button', { name: 'Retry profile' });
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    await expect(wrapUps.queryByText('Red door from the second profile.')).not.toBeInTheDocument();
    await userEvent.click(retry);
    await expect(await wrapUps.findByRole('textbox', { name: 'Where I left off' })).toHaveValue(
      'Hold this first profile draft.',
    );
    await expect(fixture.page).toHaveBeenCalledTimes(2);
    await expect(fixture.read).toHaveBeenCalledTimes(2);
  },
};

export const GameUsesTheLatestWindowReturnForPrivateDrafts: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [() => ({ fixture: gameWrapUpWindowFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    const panel = await canvas.findByRole('region', { name: 'Wrap-ups' });
    const wrapUps = within(panel);
    const view = panel.ownerDocument.defaultView ?? globalThis.window;
    await userEvent.click(await wrapUps.findByRole('button', { name: 'Write a wrap-up' }));
    await userEvent.type(
      wrapUps.getByRole('textbox', { name: 'Where I left off' }),
      'Keep this draft in the first profile.',
    );
    const startingReads = fixture.selected.mock.calls.length;
    fixture.delayNextRead();
    try {
      await fireEvent.blur(view);
      await fireEvent.focus(view);
      await waitFor(() => expect(fixture.selected).toHaveBeenCalledTimes(startingReads + 1));
      await fireEvent.blur(view);
      fixture.selectSecond();
      await fireEvent.focus(view);
      await expect(await wrapUps.findByText('Second fixture profile')).toBeVisible();
      fixture.finishOldRead();
      await new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      );
      await expect(wrapUps.getByText('Second fixture profile')).toBeVisible();
      await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    } finally {
      fixture.finishOldRead();
    }
  },
};

export const GameRevalidatesAfterAnEarlierProfileRejection: Story = {
  args: { initialEntry: `/game/${owningGameId}` },
  loaders: [() => ({ fixture: gameWrapUpWindowFixture() })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof gameWrapUpWindowFixture>;
    const panel = await canvas.findByRole('region', { name: 'Wrap-ups' });
    const wrapUps = within(panel);
    const view = panel.ownerDocument.defaultView ?? globalThis.window;
    fixture.page.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    await userEvent.click(await wrapUps.findByText('Earlier wrap-ups', { selector: 'summary' }));
    await expect(
      await wrapUps.findByRole('button', { name: 'Switch back to Synthetic player' }),
    ).toBeVisible();
    await fireEvent.blur(view);
    fixture.selectSecondWithFailedRead();
    await fireEvent.focus(view);
    const retry = await wrapUps.findByRole('button', { name: 'Retry profile' });
    await expect(
      wrapUps.queryByRole('button', { name: 'Switch back to Synthetic player' }),
    ).not.toBeInTheDocument();
    await userEvent.click(retry);
    await expect(await wrapUps.findByText('Second fixture profile')).toBeVisible();
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
  },
};

export const GameConcealsRejectedWrapUpDuringProfileRefresh: Story = {
  args: wrapUpStoryArgs,
  beforeEach: () => {
    storedWrapUp = null;
    selectedWrapUpProfile.mockReset();
    reselectWrapUpProfile.mockReset();
    pageWrapUps.mockReset();
    pageWrapUps.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const wrapUps = within(await canvas.findByRole('region', { name: 'Wrap-ups' }));
    await userEvent.click(await wrapUps.findByRole('button', { name: 'Write a wrap-up' }));
    await userEvent.type(
      wrapUps.getByRole('textbox', { name: 'Where I left off' }),
      'Hold this draft.',
    );
    await userEvent.click(wrapUps.getByText('Earlier wrap-ups', { selector: 'summary' }));
    await expect(await wrapUps.findByRole('alert')).toHaveTextContent(
      'Your draft is ready to resume',
    );
    await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
    const differentProfile = {
      ...goalProfile,
      accountUlid: '00000000000000000000000ABD',
      displayName: 'Different fixture profile',
    };
    const selectedReads = selectedWrapUpProfile.mock.calls.length;
    let resolveProfile: () => void = () => {};
    selectedWrapUpProfile.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveProfile = () => resolve(differentProfile);
        }),
    );
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await waitFor(() => expect(selectedWrapUpProfile).toHaveBeenCalledTimes(selectedReads + 1));
      await expect(pageWrapUps).toHaveBeenCalledTimes(1);
      await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
      resolveProfile();
      await expect(
        wrapUps.getByRole('button', { name: 'Switch back to Synthetic player' }),
      ).toBeVisible();
      await expect(wrapUps.queryByRole('textbox')).not.toBeInTheDocument();
      await userEvent.click(
        wrapUps.getByRole('button', { name: 'Switch back to Synthetic player' }),
      );
      await expect(await wrapUps.findByRole('textbox', { name: 'Where I left off' })).toHaveValue(
        'Hold this draft.',
      );
      await expect(pageWrapUps).toHaveBeenCalledTimes(1);
    } finally {
      resolveProfile();
      focusManager.setFocused(undefined);
    }
  },
};

let storedGoal: Awaited<ReturnType<GoalClient['read']>> = null;
const readGoal = fn<GoalClient['read']>(async (_gameId, account) =>
  storedGoal?.accountUlid === account ? storedGoal : null,
);
const writeGoal = fn<GoalClient['save']>(async (gameId, account, setId, kind, mode) => {
  const goal = { accountUlid: account, gameId, setId, kind, mode, targetAvailable: true };
  storedGoal = goal;
  return { state: 'saved', goal };
});

const clearGoal = fn<GoalClient['clear']>(async (gameId, account, setId, kind, mode) => {
  if (!storedGoal || storedGoal.accountUlid !== account || storedGoal.gameId !== gameId) {
    return 'already_clear';
  }
  if (storedGoal.setId !== setId || storedGoal.kind !== kind || storedGoal.mode !== mode) {
    return 'goal_changed';
  }
  storedGoal = null;
  return 'cleared';
});

const goalSetEvidence = {
  backingGameId: owningGameId,
  sourceUrl: `https://retroachievements.org/game/${owningGameId}?set=70`,
  capturedAt: observedAt,
  pageSha256: 'a'.repeat(64),
};
const goalProgressSource = {
  sourceUrl: `https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=${owningGameId}&u=${accountUlid}&a=1`,
  fetchedAt: observedAt,
  responseSha256: 'b'.repeat(64),
};
const readGoalAssessment = fn<GoalClient['assess']>(async (gameId, account) => {
  if (storedGoal?.accountUlid !== account || storedGoal.gameId !== gameId) {
    return { state: 'no_goal' };
  }
  return {
    state: 'assessed',
    goal: storedGoal,
    setEvidence: goalSetEvidence,
    progressSource: goalProgressSource,
    remainingRequired: 1,
    winConditionRemaining: true,
    requirementsMet: false,
  };
});

const planWrapUpsEntry = `/game/${owningGameId}?set=71&achievementFilter=casual_to_hardcore`;
let planWrapUpsHistory = createMemoryHistory({ initialEntries: [planWrapUpsEntry] });

export const GameMovesBetweenPlayPlanAndPrivateWrapUps: Story = {
  args: {
    ...wrapUpStoryArgs,
    initialEntry: planWrapUpsEntry,
    client: {
      ...wrapUpStoryArgs.client,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      raPlayerGoal: {
        assess: async () => ({ state: 'no_goal' }),
        read: async () => null,
        save: writeGoal,
        clear: clearGoal,
      },
    },
  },
  render: (args) => <ApplicationScenario {...args} history={planWrapUpsHistory} />,
  beforeEach: () => {
    planWrapUpsHistory = createMemoryHistory({ initialEntries: [planWrapUpsEntry] });
    planWrapUpsHistory.replace(`${planWrapUpsEntry}#game-play-plan`, { gamePlayCopy: homeTarget });
    selectedWrapUpProfile.mockReset();
    pageWrapUps.mockClear();
    readWrapUp.mockClear();
    writeWrapUp.mockReset();
    storedWrapUp = {
      entryId: '1'.repeat(32),
      savedAt: observedAt,
      leftOff: 'An earlier private entry.',
      nextStep: '',
    };
  },
  play: async ({ canvas, userEvent }) => {
    const plan = await canvas.findByRole('region', { name: 'Play plan' });
    const planHeading = within(plan).getByRole('heading', { name: 'Play plan' });
    await waitFor(() => expect(planHeading).toHaveFocus());
    const panel = await canvas.findByRole('region', { name: 'Wrap-ups' });
    const wrapUps = within(panel);
    const back = wrapUps.getByRole('link', { name: 'Back to Play plan' });
    await expect(back).toHaveAttribute('href', `${planWrapUpsEntry}#game-play-plan`);
    back.focus();
    await userEvent.keyboard('{Enter}');
    await expect(planHeading).toHaveFocus();
    const open = within(plan).getByRole('link', { name: 'Go to Wrap-ups' });
    await expect(open).toHaveAttribute('href', `${planWrapUpsEntry}#game-wrap-ups`);
    open.focus();
    await userEvent.keyboard('{Enter}');
    const journalHeading = wrapUps.getByRole('heading', { name: 'Wrap-ups' });
    await waitFor(() => expect(journalHeading).toHaveFocus());
    open.focus();
    await userEvent.keyboard('{Enter}');
    await expect(journalHeading).toHaveFocus();
    await expect(planWrapUpsHistory.location.state.gamePlayCopy).toEqual(homeTarget);
    await expect(canvas.getByRole('combobox', { name: 'View set' })).toHaveValue('71');
    await expect(wrapUps.queryByText('An earlier private entry.')).not.toBeInTheDocument();
    await expect(pageWrapUps).not.toHaveBeenCalled();
    await expect(readWrapUp).not.toHaveBeenCalled();

    await fireEvent.focus(panel.ownerDocument.defaultView ?? globalThis.window);
    await userEvent.click(await wrapUps.findByRole('button', { name: 'Write a wrap-up' }));
    await userEvent.type(
      wrapUps.getByRole('textbox', { name: 'Where I left off' }),
      'At the gate.',
    );
    back.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(planHeading).toHaveFocus());
    await expect(planWrapUpsHistory.location.state.gamePlayCopy).toEqual(homeTarget);
    open.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(journalHeading).toHaveFocus());
    await expect(wrapUps.getByRole('textbox', { name: 'Where I left off' })).toHaveValue(
      'At the gate.',
    );
    await expect(writeWrapUp).not.toHaveBeenCalled();
    await expect(readWrapUp).not.toHaveBeenCalled();
  },
};

export const GameSavesAFinishGoalForAnExactSet: Story = {
  args: {
    initialEntry: `/game/${owningGameId}?set=71`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: goalProfileSelection,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raPlayerGoal: {
        assess: readGoalAssessment,
        read: readGoal,
        save: writeGoal,
        clear: clearGoal,
      },
    },
  },
  beforeEach: () => {
    storedGoal = null;
    readSavedGame.mockReset();
    readGamePageProgress.mockClear();
    goalProfileSelection.mockReset();
    readGoal.mockReset();
    readGoalAssessment.mockReset();
    writeGoal.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'Goal achievement set' }),
      '70',
    );
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Finish goal' }), 'beat');
    const mode = canvas.getByRole('combobox', { name: 'Goal mode' });
    await userEvent.selectOptions(mode, 'hardcore');
    await expect(writeGoal).not.toHaveBeenCalled();
    writeGoal.mockRejectedValueOnce(new Error('The workspace is unavailable.'));
    const save = canvas.getByRole('button', { name: 'Save finish goal' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Couldn’t save the finish goal/)).toBeVisible();
    await expect(mode).toHaveValue('hardcore');
    await expect(save).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Finish goal saved.')).toBeVisible();
    await expect(writeGoal).toHaveBeenLastCalledWith(
      owningGameId,
      accountUlid,
      70,
      'beat',
      'hardcore',
    );
    await expect(await canvas.findByText(/Beat · Hardcore · Set 70/)).toBeVisible();
    await expect(canvas.getByRole('combobox', { name: 'View set' })).toHaveValue('71');
    await expect(readGamePageProgress).not.toHaveBeenCalled();
    await expect(save).toHaveFocus();

    goalProfileSelection.mockRejectedValueOnce(new Error('The profile read failed.'));
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByText(/Showing the last saved profile/)).toBeVisible();
      await expect(canvas.getByText(/Beat · Hardcore · Set 70/)).toBeVisible();
      await userEvent.selectOptions(
        canvas.getByRole('combobox', { name: 'Finish goal' }),
        'complete',
      );
      await expect(save).toHaveAttribute('aria-disabled', 'true');

      const nextAccount = '00000000000000000000000ABD';
      goalProfileSelection.mockResolvedValue({
        ...goalProfile,
        accountUlid: nextAccount,
        displayName: 'Other synthetic profile',
      });
      await userEvent.click(canvas.getByRole('button', { name: 'Reload goal profile' }));
      await waitFor(() => expect(readGoal).toHaveBeenLastCalledWith(owningGameId, nextAccount));
      await expect(canvas.queryByText(/Beat · Hardcore · Set 70/)).not.toBeInTheDocument();
      await expect(writeGoal).toHaveBeenCalledTimes(2);

      readGoal.mockRejectedValueOnce(
        new ApplicationError({
          code: 'invalid_ra_account_identifier',
          message: 'The selected RetroAchievements profile changed. Reopen the goal.',
        }),
      );
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      const reloadGoal = await canvas.findByRole('button', { name: 'Reload finish goal' });
      const finalAccount = '00000000000000000000000ABE';
      goalProfileSelection.mockResolvedValue({
        ...goalProfile,
        accountUlid: finalAccount,
        displayName: 'Third synthetic profile',
      });
      await userEvent.click(reloadGoal);
      await waitFor(() => expect(readGoal).toHaveBeenLastCalledWith(owningGameId, finalAccount));
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const assessedGoal = {
  accountUlid,
  gameId: owningGameId,
  setId: 70,
  kind: 'beat',
  mode: 'hardcore',
  targetAvailable: true,
} as const;

export const GameAssessesTheSavedGoalWithoutChangingTheViewedSet: Story = {
  args: {
    initialEntry: `/game/${owningGameId}?set=71&achievementFilter=casual_to_hardcore`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: goalProfileSelection,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raPlayerGoal: {
        assess: readGoalAssessment,
        read: readGoal,
        save: writeGoal,
        clear: clearGoal,
      },
    },
  },
  beforeEach: () => {
    storedGoal = assessedGoal;
    readSavedGame.mockReset();
    goalProfileSelection.mockReset();
    readGoal.mockReset();
    readGoalAssessment.mockReset();
    writeGoal.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const progress = within(await canvas.findByRole('region', { name: 'Goal progress' }));
    const viewed = canvas.getByRole('combobox', { name: 'View set' });
    await expect(await progress.findByText('1 Progression achievement remaining.')).toBeVisible();
    await expect(progress.getByText('Earn any one Win Condition in Hardcore.')).toBeVisible();
    await expect(viewed).toHaveValue('71');
    await expect(readGoalAssessment).toHaveBeenLastCalledWith(owningGameId, accountUlid);

    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'Finish goal' }),
      'complete',
    );
    await expect(progress.getByText('Earn any one Win Condition in Hardcore.')).toBeVisible();
    await expect(writeGoal).not.toHaveBeenCalled();

    const reload = progress.getByRole('button', { name: 'Reload goal progress' });
    readGoalAssessment.mockResolvedValueOnce({
      state: 'unavailable',
      goal: assessedGoal,
      reason: 'published_catalog_mismatch',
      setEvidence: goalSetEvidence,
      progressSource: null,
    });
    reload.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await progress.findByText(/saved catalog and the set capture disagree/),
    ).toBeVisible();
    await expect(reload).toHaveFocus();
    await userEvent.click(progress.getByText('Saved evidence'));
    await expect(progress.getByText(/Set captured/)).toBeVisible();

    readGoalAssessment.mockResolvedValueOnce({
      state: 'assessed',
      goal: assessedGoal,
      setEvidence: goalSetEvidence,
      progressSource: goalProgressSource,
      remainingRequired: 0,
      winConditionRemaining: false,
      requirementsMet: true,
    });
    await userEvent.click(reload);
    const browse = await progress.findByRole('button', { name: 'Browse achievements' });
    await expect(progress.getByText('Goal requirements met in saved progress.')).toBeVisible();
    browse.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(viewed).toHaveValue(''));
    await expect(canvas.getByRole('heading', { name: /^Achievements$/ })).toHaveFocus();

    readGoalAssessment.mockResolvedValueOnce({ state: 'no_goal' });
    await userEvent.click(reload);
    await expect(await progress.findByText(/The saved goal changed/)).toBeVisible();
    await userEvent.click(reload);
    await expect(await progress.findByText('1 Progression achievement remaining.')).toBeVisible();

    readGoalAssessment.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed. Reopen the goal.',
      }),
    );
    await userEvent.click(reload);
    await expect(await progress.findByText(/Couldn’t assess the saved goal/)).toBeVisible();
    readGamePageProgress.mockClear();
    goalProfileSelection.mockResolvedValue(null);
    await userEvent.click(reload);
    await expect(await canvas.findByText(/Select a saved RetroAchievements profile/)).toBeVisible();
    await expect(canvas.queryByRole('region', { name: 'Goal progress' })).not.toBeInTheDocument();
    await expect(canvas.getByRole('heading', { name: 'Play plan' })).toHaveFocus();
    await waitFor(() => expect(readGamePageProgress).toHaveBeenCalledWith(owningGameId));
  },
};

export const GameShowsTheExactAdditionalGoalSet: Story = {
  ...GameAssessesTheSavedGoalWithoutChangingTheViewedSet,
  args: {
    ...GameAssessesTheSavedGoalWithoutChangingTheViewedSet.args,
    initialEntry: `/game/${owningGameId}`,
  },
  beforeEach: () => {
    const additionalGoal = { ...assessedGoal, kind: 'master', setId: 71 } as const;
    storedGoal = additionalGoal;
    readSavedGame.mockReset();
    goalProfileSelection.mockReset();
    readGoal.mockReset();
    readGoalAssessment.mockReset();
    readGoalAssessment.mockResolvedValue({
      state: 'assessed',
      goal: additionalGoal,
      setEvidence: {
        ...goalSetEvidence,
        sourceUrl: `https://retroachievements.org/game/${owningGameId}?set=71`,
      },
      progressSource: goalProgressSource,
      remainingRequired: 0,
      winConditionRemaining: false,
      requirementsMet: true,
    });
  },
  play: async ({ canvas, userEvent }) => {
    const progress = within(await canvas.findByRole('region', { name: 'Goal progress' }));
    const set = canvas.getByRole('combobox', { name: 'View set' });
    await expect(set).toHaveValue('');
    const browse = await progress.findByRole('button', { name: 'View achievement set' });
    await userEvent.click(progress.getByText('Saved evidence'));
    await expect(
      progress.getByText(`https://retroachievements.org/game/${owningGameId}?set=71`),
    ).toBeVisible();
    browse.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(set).toHaveValue('71'));
    await expect(canvas.getByRole('heading', { name: /^Achievements$/ })).toHaveFocus();
  },
};

let finishSupersededAssessment = () => {};

export const GameReassessesAfterProgressRefreshDuringTheFirstRead: Story = {
  ...GameAssessesTheSavedGoalWithoutChangingTheViewedSet,
  args: {
    ...GameAssessesTheSavedGoalWithoutChangingTheViewedSet.args,
    initialEntry: `/game/${owningGameId}`,
  },
  beforeEach: () => {
    storedGoal = assessedGoal;
    readSavedGame.mockReset();
    goalProfileSelection.mockReset();
    readGoal.mockReset();
    refreshProgress.mockReset();
    writeGoal.mockReset();
    readGamePageProgress.mockReset();
    readGoalAssessment.mockReset();
    readGoalAssessment.mockReturnValueOnce(
      new Promise((resolve) => {
        finishSupersededAssessment = () => resolve({ state: 'no_goal' });
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const progress = within(await canvas.findByRole('region', { name: 'Goal progress' }));
    try {
      await expect(progress.getByText('Checking saved goal progress…')).toBeVisible();
      await waitFor(() => expect(readGoalAssessment).toHaveBeenCalledTimes(1));
      await userEvent.click(await canvas.findByRole('button', { name: 'Refresh progress' }));
      await expect(refreshProgress).toHaveBeenCalledWith(owningGameId, accountUlid);
      await expect(await progress.findByText('1 Progression achievement remaining.')).toBeVisible();
      await expect(readGoalAssessment).toHaveBeenCalledTimes(2);
    } finally {
      finishSupersededAssessment();
    }
    await expect(progress.queryByText(/The saved goal changed/)).not.toBeInTheDocument();

    const nextAccount = '00000000000000000000000ABD';
    goalProfileSelection.mockResolvedValue({
      ...goalProfile,
      accountUlid: nextAccount,
      displayName: 'New progress profile',
    });
    readGamePageProgress.mockResolvedValueOnce({
      ...savedProgress,
      accountUlid: nextAccount,
      displayName: 'New progress profile',
      progress: null,
    });
    writeGoal.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed. Reopen the goal.',
      }),
    );
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'Finish goal' }),
      'complete',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Save finish goal' }));
    await expect(await canvas.findByText('New progress profile', { exact: true })).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Play plan' })).toHaveFocus();
    await expect(canvas.queryByRole('region', { name: 'Goal progress' })).not.toBeInTheDocument();
  },
};

type WorkingOnClient = NonNullable<ApplicationClient['raWorkingOn']>;
const leaveWorkingOnOrder: WorkingOnClient['move'] = async () => 'at_boundary';
const workingOnProfile = fn<GoalProfiles['selected']>(async () => goalProfile);
const nextWorkingOnPage = 'base-working-on-page-2';
const readWorkingOn = fn<WorkingOnClient['read']>(async (gameId, setId, account, cursor) => ({
  gameId,
  setId,
  accountUlid: account,
  entries:
    account !== accountUlid
      ? []
      : [
          {
            achievementId: setId === 71 ? 7112 : cursor ? 7002 : 7001,
            publishedInSavedSet: setId === 71 ? null : true,
          },
        ],
  nextCursor: account === accountUlid && setId === 70 && !cursor ? nextWorkingOnPage : null,
}));

let orderedWorkingOn = [7001, 7002, 7003];
const readOrderedWorkingOn = fn<WorkingOnClient['read']>(async (gameId, setId, account, cursor) => {
  const index = cursor === 'third' ? 2 : cursor === 'second' ? 1 : 0;
  const achievementId = orderedWorkingOn[index]!;
  return {
    gameId,
    setId,
    accountUlid: account,
    entries: [{ achievementId, publishedInSavedSet: achievementId === 7002 ? null : true }],
    nextCursor: index === 0 ? 'second' : index === 1 ? 'third' : null,
  };
});
const moveWorkingOn = fn<WorkingOnClient['move']>(async () => {
  orderedWorkingOn = [7002, 7001, 7003];
  return 'moved';
});

export const ReordersWorkingOnAcrossPages: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: workingOnProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raWorkingOn: {
        read: readOrderedWorkingOn,
        move: moveWorkingOn,
        remove: async () => false,
        add: async () => 'membership_unavailable',
      },
    },
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    workingOnProfile.mockClear();
    readOrderedWorkingOn.mockClear();
    moveWorkingOn.mockClear();
    orderedWorkingOn = [7001, 7002, 7003];
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    await userEvent.click(await plan.findByRole('button', { name: 'Reorder objectives' }));
    await expect(
      plan.getByRole('button', { name: 'Move earlier, achievement 7001' }),
    ).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(plan.getByRole('button', { name: 'Next page' }));
    const move = await plan.findByRole('button', { name: 'Move earlier, achievement 7002' });
    await expect(plan.getByText('Saved set membership unavailable.')).toBeVisible();

    moveWorkingOn.mockRejectedValueOnce(
      new ApplicationError({
        code: 'database_error',
        message: 'The order write was interrupted.',
      }),
    );
    await userEvent.click(move);
    await expect(await plan.findByText(/The order write was interrupted/)).toBeVisible();
    await expect(move).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Moved achievement 7002.')).toBeVisible();
    await expect(plan.getByRole('heading', { name: 'Working on' })).toHaveFocus();
    await expect(moveWorkingOn).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      7002,
      'earlier',
    );
    await expect(readOrderedWorkingOn).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      null,
    );
    await expect(plan.queryByText('Achievement 7001')).not.toBeInTheDocument();
    await expect(
      await plan.findByRole('button', { name: 'Move earlier, achievement 7002' }),
    ).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(plan.getByRole('button', { name: 'Done reordering' }));
    await expect(
      plan.getByRole('button', { name: 'Remove achievement 7002 from Working on' }),
    ).toBeVisible();

    readOrderedWorkingOn.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_library_page',
        message: 'Working on order changed. Start again from the first page.',
      }),
    );
    await userEvent.click(plan.getByRole('button', { name: 'Next page' }));
    await expect(await plan.findByText(/Working on order changed/)).toBeVisible();
    await userEvent.click(plan.getByRole('button', { name: 'Retry objectives' }));
    await expect(await plan.findByText('Achievement 7002')).toBeVisible();
    await expect(readOrderedWorkingOn).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      null,
    );
  },
};

export const GameReadsWorkingOnForTheViewedSetAndProfile: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: workingOnProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raWorkingOn: {
        move: leaveWorkingOnOrder,
        read: readWorkingOn,
        remove: async () => false,
        add: async () => 'membership_unavailable',
      },
    },
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    workingOnProfile.mockReset();
    workingOnProfile.mockRejectedValueOnce(new Error('The profile read failed.'));
    readWorkingOn.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    const heading = plan.getByRole('heading', { name: 'Working on' });
    const retryProfile = await plan.findByRole('button', { name: 'Retry profile' });
    retryProfile.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Achievement 7001')).toBeVisible();
    await expect(heading).toHaveFocus();

    const next = plan.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Achievement 7002')).toBeVisible();
    await expect(getComputedStyle(plan.getByRole('list')).listStyleType).toBe('""');
    await expect(next).toHaveFocus();
    const prev = plan.getByRole('button', { name: 'Previous page' });
    prev.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Achievement 7001')).toBeVisible();
    await expect(prev).toHaveFocus();

    const selector = canvas.getByRole('combobox', { name: 'View set' });
    await userEvent.selectOptions(selector, '71');
    await expect(await plan.findByText('Achievement 7112')).toBeVisible();
    await expect(plan.getByText('Saved set membership unavailable.')).toBeVisible();
    await expect(plan.queryByText('Achievement 7001')).not.toBeInTheDocument();
    await expect(readWorkingOn).toHaveBeenLastCalledWith(owningGameId, 71, accountUlid, null);

    readWorkingOn.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected profile changed.',
      }),
    );
    await userEvent.click(plan.getByRole('button', { name: 'Reload objectives' }));
    await expect(await plan.findByText(/Couldn’t open saved objectives/)).toBeVisible();
    await expect(plan.queryByText('Achievement 7112')).not.toBeInTheDocument();

    const other = '00000000000000000000000ABD';
    workingOnProfile.mockResolvedValue({
      ...goalProfile,
      accountUlid: other,
      displayName: 'Other synthetic profile',
    });
    plan.getByRole('button', { name: 'Retry objectives' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('No saved objectives for this set.')).toBeVisible();
    await expect(heading).toHaveFocus();
    await expect(readWorkingOn).toHaveBeenLastCalledWith(owningGameId, 71, other, null);
    await expect(selector).toHaveValue('71');
    await expect(refreshSets).not.toHaveBeenCalled();
  },
};

const removeWorkingOnObjective = fn<WorkingOnClient['remove']>(async () => true);
let removedSecondObjective = false;
const readWorkingOnRemoval = fn<WorkingOnClient['read']>(
  async (gameId, setId, account, cursor) => ({
    gameId,
    setId,
    accountUlid: account,
    entries:
      account !== accountUlid || (cursor && removedSecondObjective)
        ? []
        : [
            {
              achievementId: setId === 71 ? 7112 : cursor ? 7002 : 7001,
              publishedInSavedSet: true,
            },
          ],
    nextCursor:
      account === accountUlid && setId === 70 && !cursor && !removedSecondObjective
        ? nextWorkingOnPage
        : null,
  }),
);

export const GameRemovesAnObjectiveFromTheExactWorkingOnPage: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: workingOnProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raWorkingOn: {
        move: leaveWorkingOnOrder,
        read: readWorkingOnRemoval,
        remove: removeWorkingOnObjective,
        add: async () => 'membership_unavailable',
      },
    },
  },
  beforeEach: () => {
    removedSecondObjective = false;
    readSavedGame.mockReset();
    workingOnProfile.mockReset();
    readWorkingOnRemoval.mockReset();
    removeWorkingOnObjective.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    const heading = plan.getByRole('heading', { name: 'Working on' });
    const firstRemoval = await plan.findByRole('button', {
      name: 'Remove achievement 7001 from Working on',
    });
    let completeProfileRead = () => {};
    workingOnProfile.mockReturnValueOnce(
      new Promise((resolve) => {
        completeProfileRead = () => resolve(goalProfile);
      }),
    );
    try {
      await userEvent.click(plan.getByRole('button', { name: 'Reload objectives' }));
      await expect(await plan.findByText('Reloading saved objectives…')).toBeVisible();
      await expect(firstRemoval).toHaveAttribute('aria-disabled', 'true');
      firstRemoval.focus();
      await userEvent.keyboard('{Enter}');
      await expect(removeWorkingOnObjective).not.toHaveBeenCalled();
    } finally {
      completeProfileRead();
    }
    await waitFor(() => expect(firstRemoval).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(await plan.findByRole('button', { name: 'Next page' }));
    const remove = await plan.findByRole('button', {
      name: 'Remove achievement 7002 from Working on',
    });
    removeWorkingOnObjective.mockRejectedValueOnce(
      new Error('The workspace could not be updated.'),
    );
    remove.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText(/Couldn’t remove the objective/)).toBeVisible();
    await expect(remove).toHaveFocus();
    await expect(plan.getByText('Achievement 7002')).toBeVisible();

    removeWorkingOnObjective.mockImplementationOnce(async () => {
      removedSecondObjective = true;
      return true;
    });
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Removed achievement 7002 from Working on.')).toBeVisible();
    await expect(await plan.findByText('Achievement 7001')).toBeVisible();
    await expect(plan.queryByText('Achievement 7002')).not.toBeInTheDocument();
    await expect(
      plan.queryByRole('navigation', { name: 'Working on pages' }),
    ).not.toBeInTheDocument();
    await expect(heading).toHaveFocus();
    await expect(removeWorkingOnObjective).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      7002,
    );

    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'View set' }), '71');
    removeWorkingOnObjective.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected profile changed.',
      }),
    );
    const challenge = await plan.findByRole('button', {
      name: 'Remove achievement 7112 from Working on',
    });
    challenge.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText(/The selected profile changed/)).toBeVisible();
    await expect(plan.queryByText('Achievement 7112')).not.toBeInTheDocument();
    await expect(heading).toHaveFocus();
    await expect(removeWorkingOnObjective).toHaveBeenLastCalledWith(
      owningGameId,
      71,
      accountUlid,
      7112,
    );

    const other = '00000000000000000000000ABD';
    workingOnProfile.mockResolvedValue({
      ...goalProfile,
      accountUlid: other,
      displayName: 'Other synthetic profile',
    });
    await userEvent.click(plan.getByRole('button', { name: 'Retry objectives' }));
    await expect(await plan.findByText('No saved objectives for this set.')).toBeVisible();
    await expect(heading).toHaveFocus();
    await expect(readWorkingOnRemoval).toHaveBeenLastCalledWith(owningGameId, 71, other, null);
  },
};

const addedWorkingOnObjectives = new Set<number>();
const readWorkingOnAddition = fn<WorkingOnClient['read']>(async (gameId, setId, account) => ({
  gameId,
  setId,
  accountUlid: account,
  entries:
    account === accountUlid && setId === 70
      ? [...addedWorkingOnObjectives].map((achievementId) => ({
          achievementId,
          publishedInSavedSet: true,
        }))
      : [],
  nextCursor: null,
}));
const addWorkingOnObjective = fn<WorkingOnClient['add']>(async (_, setId, __, achievementId) => {
  if (setId !== 70) return 'membership_unavailable';
  if (achievementId !== 7003 && achievementId !== 7005) return 'achievement_not_published';
  if (addedWorkingOnObjectives.has(achievementId)) return 'already_added';
  addedWorkingOnObjectives.add(achievementId);
  return 'added';
});

export const GameAddsAnObjectiveToTheViewedWorkingOnSet: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: workingOnProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raWorkingOn: {
        move: leaveWorkingOnOrder,
        read: readWorkingOnAddition,
        remove: async () => false,
        add: addWorkingOnObjective,
      },
    },
  },
  beforeEach: () => {
    addedWorkingOnObjectives.clear();
    workingOnProfile.mockReset();
    readWorkingOnAddition.mockReset();
    addWorkingOnObjective.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    await expect(await plan.findByText('No saved objectives for this set.')).toBeVisible();
    const openAdd = async () => {
      await userEvent.click(plan.getByText('Add by achievement ID'));
      return plan.getByRole('textbox', { name: 'Achievement ID' });
    };
    const field = await openAdd();
    await userEvent.type(field, 'abc{Enter}');
    await expect(plan.getByText('Enter a valid achievement ID.')).toBeVisible();
    await expect(addWorkingOnObjective).not.toHaveBeenCalled();
    await userEvent.clear(field);
    await userEvent.paste('00000070034');
    await expect(field).toHaveValue('00000070034');
    await userEvent.keyboard('{Enter}');
    await expect(addWorkingOnObjective).not.toHaveBeenCalled();
    await userEvent.clear(field);
    await userEvent.type(field, '7004{Enter}');
    await expect(
      await plan.findByText('Achievement 7004 is absent from the saved published set.'),
    ).toBeVisible();
    await expect(field).toHaveValue('7004');

    addWorkingOnObjective.mockRejectedValueOnce(new Error('The objective write failed.'));
    await userEvent.clear(field);
    await userEvent.type(field, '7003{Enter}');
    await expect(await plan.findByText(/The objective write failed/)).toBeVisible();
    await expect(field).toHaveFocus();
    await expect(field).toHaveValue('7003');
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Added achievement 7003 to Working on.')).toBeVisible();
    await expect(plan.getByText('Achievement 7003', { exact: true })).toBeVisible();
    await expect(addWorkingOnObjective).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      7003,
    );
    await expect(field).toHaveValue('');
    await userEvent.type(field, '7003{Enter}');
    await expect(await plan.findByText('Achievement 7003 is already in Working on.')).toBeVisible();
    await expect(plan.getAllByText('Achievement 7003', { exact: true })).toHaveLength(1);

    const viewSet = canvas.getByRole('combobox', { name: 'View set' });
    await userEvent.selectOptions(viewSet, '71');
    const otherSetField = await openAdd();
    await expect(otherSetField).toHaveValue('');
    await userEvent.type(otherSetField, '7003{Enter}');
    await expect(
      await plan.findByText('The saved published achievements for this set are unavailable.'),
    ).toBeVisible();
    await expect(addWorkingOnObjective).toHaveBeenLastCalledWith(
      owningGameId,
      71,
      accountUlid,
      7003,
    );
    await expect(plan.queryByText('Achievement 7003', { exact: true })).not.toBeInTheDocument();

    addWorkingOnObjective.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected profile changed.',
      }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText(/The selected profile changed/)).toBeVisible();
    await expect(plan.queryByText('Add by achievement ID')).not.toBeInTheDocument();
    await expect(plan.getByRole('heading', { name: 'Working on' })).toHaveFocus();

    await userEvent.selectOptions(viewSet, '');
    await expect(await plan.findByText('Achievement 7003', { exact: true })).toBeVisible();
    const activeField = await openAdd();
    readWorkingOnAddition.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected profile changed after saving.',
      }),
    );
    await userEvent.type(activeField, '7005{Enter}');
    await expect(await plan.findByText(/The selected profile changed after saving/)).toBeVisible();
    await expect(await plan.findByText('Added achievement 7005 to Working on.')).toBeVisible();
    await expect(plan.queryByText('Add by achievement ID')).not.toBeInTheDocument();
    await expect(plan.getByRole('heading', { name: 'Working on' })).toHaveFocus();
  },
};

type WorkingOnNotes = NonNullable<ApplicationClient['raWorkingOnNotes']>;
let savedObjectiveNote = 'Synthetic private note for the Base objective.';
let noteObjectivePresent = true;
let notifyNoteScanCompleted: (() => void) | undefined;
const readObjectiveNote = fn<WorkingOnNotes['read']>(async (_, setId) =>
  setId === 70 && savedObjectiveNote ? savedObjectiveNote : null,
);
const saveObjectiveNote = fn<WorkingOnNotes['save']>(
  async (_, _set, _account, _id, expected, text) => {
    if (expected !== (savedObjectiveNote || null)) return 'note_changed';
    savedObjectiveNote = text;
    return 'saved';
  },
);

export const GameEditsOnePrivateWorkingOnNote: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: workingOnProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raWorkingOn: {
        move: leaveWorkingOnOrder,
        read: async (gameId, setId, account, cursor) => {
          const page = await readWorkingOn(gameId, setId, account, cursor);
          return setId === 70 && account === accountUlid && cursor === null
            ? {
                ...page,
                entries: [
                  ...page.entries.filter(
                    (entry) => noteObjectivePresent || entry.achievementId !== 7001,
                  ),
                  ...Array.from({ length: 19 }, (_, offset) => ({
                    achievementId: 7201 + offset,
                    publishedInSavedSet: true,
                  })),
                ],
                nextCursor: null,
              }
            : page;
        },
        remove: async () => false,
        add: async () => 'membership_unavailable',
      },
      raWorkingOnNotes: { read: readObjectiveNote, save: saveObjectiveNote },
      watchScanUpdates: async (listener) => {
        notifyNoteScanCompleted = () => listener(null);
        return () => {
          notifyNoteScanCompleted = undefined;
        };
      },
    },
  },
  beforeEach: () => {
    savedObjectiveNote = 'Synthetic private note for the Base objective.';
    noteObjectivePresent = true;
    readWorkingOn.mockReset();
    workingOnProfile.mockReset();
    readObjectiveNote.mockReset();
    saveObjectiveNote.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    const trigger = await plan.findByRole('button', {
      name: 'Edit note for achievement 7001',
    });
    await expect(readObjectiveNote).not.toHaveBeenCalled();
    await expect(plan.queryByText(savedObjectiveNote)).not.toBeInTheDocument();
    trigger.focus();
    await userEvent.keyboard('{Enter}');
    const editor = within(
      await plan.findByRole('region', { name: 'Private note for achievement 7001' }),
    );
    const note = await editor.findByRole('textbox', { name: 'Private note' });
    const row = trigger.closest('li');
    await expect(row).toContainElement(editor.getByRole('heading'));
    await expect(trigger).toHaveAttribute('aria-expanded', 'true');
    await expect(editor.getByRole('heading')).toHaveFocus();
    const inViewport = (element: HTMLElement) => {
      const { top, bottom } = element.getBoundingClientRect();
      return bottom > 0 && top < (element.ownerDocument.defaultView?.innerHeight ?? 0);
    };
    await waitFor(() => expect(inViewport(editor.getByRole('heading'))).toBe(true));
    await expect(note).toHaveValue(savedObjectiveNote);
    await expect(readObjectiveNote).toHaveBeenLastCalledWith(owningGameId, 70, accountUlid, 7001);
    const prior = savedObjectiveNote;
    const draft = 'A new private draft.';
    await userEvent.clear(note);
    await userEvent.type(note, draft);
    saveObjectiveNote.mockRejectedValueOnce(new Error('The workspace write failed.'));
    const save = editor.getByRole('button', { name: 'Save note' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await editor.findByText(/The workspace write failed/)).toBeVisible();
    await expect(note).toHaveValue(draft);
    await expect(save).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await editor.findByText('Private note saved.')).toBeVisible();
    await expect(saveObjectiveNote).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      7001,
      prior,
      draft,
    );

    const otherDraft = 'Draft after a second edit.';
    await userEvent.clear(note);
    await userEvent.type(note, otherDraft);
    savedObjectiveNote = 'Another client edited the saved note.';
    const noteReads = readObjectiveNote.mock.calls.length;
    await waitFor(() => expect(notifyNoteScanCompleted).toBeDefined());
    notifyNoteScanCompleted?.();
    await waitFor(() => expect(readObjectiveNote.mock.calls.length).toBeGreaterThan(noteReads));
    await expect(note).toHaveValue(otherDraft);
    await userEvent.click(save);
    await expect(await editor.findByText(/The saved note changed/)).toBeVisible();
    await expect(note).toHaveValue(otherDraft);
    await userEvent.click(
      editor.getByRole('button', { name: 'Discard draft and load saved note' }),
    );
    await waitFor(() => expect(note).toHaveValue(savedObjectiveNote));
    await userEvent.click(editor.getByRole('button', { name: 'Close note' }));
    await expect(note).not.toBeInTheDocument();
    await expect(trigger).toHaveFocus();
    await waitFor(() => expect(inViewport(trigger)).toBe(true));
    await expect(plan.queryByText(savedObjectiveNote)).not.toBeInTheDocument();

    await userEvent.keyboard('{Enter}');
    const pendingNote = await plan.findByRole('textbox', { name: 'Private note' });
    const lateText = 'An edit that finishes after the set changes.';
    let finishLateSave: () => void = () => {};
    const lateSave = new Promise<void>((resolve) => {
      finishLateSave = resolve;
    });
    saveObjectiveNote.mockImplementationOnce(async () => {
      await lateSave;
      savedObjectiveNote = lateText;
      return 'saved';
    });
    const calls = saveObjectiveNote.mock.calls.length;
    try {
      await userEvent.clear(pendingNote);
      await userEvent.type(pendingNote, lateText);
      await userEvent.click(plan.getByRole('button', { name: 'Save note' }));
      await waitFor(() => expect(saveObjectiveNote).toHaveBeenCalledTimes(calls + 1));
      const viewSet = canvas.getByRole('combobox', { name: 'View set' });
      await userEvent.selectOptions(viewSet, '71');
      await expect(await plan.findByText('Achievement 7112', { exact: true })).toBeVisible();
      await expect(pendingNote).not.toBeInTheDocument();
      finishLateSave();
      await waitFor(() => expect(savedObjectiveNote).toBe(lateText));
      savedObjectiveNote = 'The newer saved version while the note was closed.';
      await userEvent.selectOptions(viewSet, '');
    } finally {
      finishLateSave();
    }
    const reopenedTrigger = await plan.findByRole('button', {
      name: 'Edit note for achievement 7001',
    });
    const readsBeforeReopen = readObjectiveNote.mock.calls.length;
    await userEvent.click(reopenedTrigger);
    await expect(await plan.findByRole('textbox', { name: 'Private note' })).toHaveValue(
      savedObjectiveNote,
    );
    await expect(readObjectiveNote).toHaveBeenCalledTimes(readsBeforeReopen + 1);
    await userEvent.click(plan.getByRole('button', { name: 'Close note' }));
    await expect(reopenedTrigger).toHaveFocus();

    readObjectiveNote.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(
      await plan.findByText(/The selected RetroAchievements profile changed/),
    ).toBeVisible();
    await expect(plan.queryByRole('textbox', { name: 'Private note' })).not.toBeInTheDocument();
    await expect(plan.getByRole('heading', { name: 'Working on' })).toHaveFocus();
  },
};

export const GameKeepsTheDraftWhenItsObjectiveLeavesThePage: Story = {
  ...GameEditsOnePrivateWorkingOnNote,
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    const trigger = await plan.findByRole('button', { name: 'Edit note for achievement 7001' });
    await userEvent.click(trigger);
    const note = await plan.findByRole('textbox', { name: 'Private note' });
    await userEvent.clear(note);
    await userEvent.type(note, 'Keep this unfinished draft.');
    const row = trigger.closest('li');
    noteObjectivePresent = false;
    await userEvent.click(plan.getByRole('button', { name: 'Reload objectives' }));
    await expect(
      await plan.findByText('This objective is no longer on the current page.'),
    ).toBeVisible();
    await expect(row).toContainElement(note);
    await expect(note).toHaveValue('Keep this unfinished draft.');
    await expect(saveObjectiveNote).not.toHaveBeenCalled();

    noteObjectivePresent = true;
    await userEvent.click(plan.getByRole('button', { name: 'Reload objectives' }));
    const restored = await plan.findByRole('button', { name: 'Edit note for achievement 7001' });
    await expect(note).toHaveValue('Keep this unfinished draft.');
    await expect(restored).not.toBe(trigger);
    await userEvent.click(plan.getByRole('button', { name: 'Close note' }));
    await expect(note).not.toBeInTheDocument();
    await expect(restored).toHaveFocus();
  },
};

export const GameClearsOnePrivateWorkingOnNote: Story = {
  ...GameEditsOnePrivateWorkingOnNote,
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Working on' }));
    const trigger = await plan.findByRole('button', {
      name: 'Edit note for achievement 7001',
    });
    await userEvent.click(trigger);
    const editor = within(
      await plan.findByRole('region', { name: 'Private note for achievement 7001' }),
    );
    const note = await editor.findByRole('textbox', { name: 'Private note' });
    const original = savedObjectiveNote;
    await expect(note).toHaveValue(original);
    await userEvent.clear(note);
    const clear = editor.getByRole('button', { name: 'Clear saved note' });
    await expect(saveObjectiveNote).not.toHaveBeenCalled();
    savedObjectiveNote = 'Another client kept a newer note.';
    await userEvent.click(clear);
    await expect(await editor.findByText(/The saved note changed/)).toBeVisible();
    await expect(note).toHaveValue('');
    await expect(savedObjectiveNote).toBe('Another client kept a newer note.');
    await expect(clear).toHaveFocus();
    await expect(saveObjectiveNote).toHaveBeenLastCalledWith(
      owningGameId,
      70,
      accountUlid,
      7001,
      original,
      '',
    );
    await userEvent.click(
      editor.getByRole('button', { name: 'Discard draft and load saved note' }),
    );
    await expect(note).toHaveValue(savedObjectiveNote);
    await userEvent.clear(note);
    await userEvent.click(editor.getByRole('button', { name: 'Clear saved note' }));
    await expect(await editor.findByText('Private note cleared.')).toBeVisible();
    await expect(note).toHaveValue('');
    await expect(editor.queryByRole('button', { name: 'Clear saved note' })).toBeNull();
    await userEvent.click(editor.getByRole('button', { name: 'Close note' }));
    await expect(trigger).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByRole('textbox', { name: 'Private note' })).toHaveValue('');
  },
};

type SavedGoals = NonNullable<ApplicationClient['savedRaGoals']>;
let goalBrowserHistory = createMemoryHistory({ initialEntries: ['/library'] });
let notifyGoalScanCompleted: (() => void) | undefined;
const readLibraryFinishGoals = fn<SavedGoals['page']>(async (account, after, query) => ({
  accountUlid: account,
  goals:
    account !== accountUlid || (query !== null && query.toLowerCase() !== 'game')
      ? []
      : [
          {
            accountUlid: account,
            gameId: after === null ? owningGameId - 1 : owningGameId,
            setId: after === null ? 69 : 71,
            kind: after === null ? 'master' : 'beat',
            mode: after === null ? 'hardcore' : 'casual',
            targetAvailable: after !== null,
            title: after === null ? (query ? 'Earlier Game' : null) : indexedGame.title,
          },
        ],
  nextAfterGameId:
    account === accountUlid && after === null && (query === null || query.toLowerCase() === 'game')
      ? owningGameId - 1
      : null,
}));

const libraryFinishGoalStoryArgs = {
  initialEntry: '/library',
  client: {
    ...gamePageClient,
    savedRaGoals: { page: readLibraryFinishGoals },
    watchScanUpdates: async (listener) => {
      notifyGoalScanCompleted = () => listener(null);
      return () => {
        notifyGoalScanCompleted = undefined;
      };
    },
    retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
    retroAchievementsProfiles: {
      selected: workingOnProfile,
      find: async () => goalProfile,
      select: async () => goalProfile,
    },
  },
} satisfies NonNullable<Story['args']>;

export const LibraryBrowsesTheSelectedProfilesFinishGoals: Story = {
  args: libraryFinishGoalStoryArgs,
  render: (args) => <ApplicationScenario {...args} history={goalBrowserHistory} />,
  beforeEach: () => {
    goalBrowserHistory = createMemoryHistory({ initialEntries: ['/library'] });
    readLibraryFinishGoals.mockReset();
    workingOnProfile.mockReset();
    readSavedGame.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const disclosure = await canvas.findByRole('button', { name: 'Saved finish goals' });
    await expect(readLibraryFinishGoals).not.toHaveBeenCalled();
    disclosure.focus();
    await userEvent.keyboard('{Enter}');
    const goals = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    const fallback = await goals.findByRole('link', {
      name: `RetroAchievements game ${owningGameId - 1}`,
    });
    await expect(fallback).toHaveAttribute('href', `/game/${owningGameId - 1}?set=69`);
    await expect(
      goals.getByText('Master · Hardcore · Set 69 · Saved set unavailable'),
    ).toBeVisible();
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(accountUlid, null, null);

    const next = goals.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await goals.findByText('Beat · Casual · Set 71')).toBeVisible();
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(
      accountUlid,
      owningGameId - 1,
      null,
    );
    await expect(next).toHaveFocus();
    const previous = goals.getByRole('button', { name: 'Previous page' });
    previous.focus();
    readLibraryFinishGoals.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    await userEvent.keyboard('{Enter}');
    const retry = await goals.findByRole('button', { name: 'Reload goal profile' });
    await expect(goals.queryByRole('link', { name: indexedGame.title })).not.toBeInTheDocument();
    const other = '00000000000000000000000ABD';
    workingOnProfile.mockResolvedValue({
      ...goalProfile,
      accountUlid: other,
      displayName: 'Different fixture profile',
    });
    await userEvent.click(retry);
    await expect(await goals.findByText('No saved finish goals.')).toBeVisible();
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(other, null, null);
    await expect(goals.getByRole('heading', { name: 'Finish goals' })).toHaveFocus();

    readLibraryFinishGoals.mockRejectedValueOnce(new Error('The saved goals read failed.'));
    await waitFor(() => expect(notifyGoalScanCompleted).toBeDefined());
    notifyGoalScanCompleted?.();
    await expect(await goals.findByText(/The saved goals read failed/)).toBeVisible();
    await expect(goals.queryByText('No saved finish goals.')).not.toBeInTheDocument();

    workingOnProfile.mockResolvedValue(goalProfile);
    await userEvent.click(disclosure);
    await waitFor(() =>
      expect(canvas.queryByRole('region', { name: 'Finish goals' })).not.toBeInTheDocument(),
    );
    await userEvent.click(disclosure);
    const reopened = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    const more = await reopened.findByRole('button', { name: 'Next page' });
    await userEvent.click(more);
    const game = await reopened.findByRole('link', { name: indexedGame.title });
    await expect(game).toHaveAttribute('href', `/game/${owningGameId}?set=71`);
    game.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: indexedGame.title, level: 1 }),
    ).toBeVisible();
    await expect(canvas.getByRole('combobox', { name: 'View set' })).toHaveValue('71');

    goalBrowserHistory.back();
    const returned = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    const origin = await returned.findByRole('link', { name: indexedGame.title });
    await waitFor(() => expect(origin).toHaveFocus());
    await expect(returned.getByText('Beat · Casual · Set 71')).toBeVisible();
    await expect(goalBrowserHistory.location.state.libraryGoalReturn).toBeUndefined();
    const reopenedDisclosure = canvas.getByRole('button', { name: 'Saved finish goals' });
    await userEvent.click(reopenedDisclosure);
    goalBrowserHistory.push('/home');
    await waitFor(() => expect(reopenedDisclosure).not.toBeInTheDocument());
    goalBrowserHistory.back();
    await expect(await canvas.findByRole('button', { name: 'Saved finish goals' })).toHaveAttribute(
      'aria-expanded',
      'false',
    );
  },
};

export const LibrarySearchesSavedFinishGoalsAndRestoresTheMatchingPage: Story = {
  args: libraryFinishGoalStoryArgs,
  render: (args) => <ApplicationScenario {...args} history={goalBrowserHistory} />,
  beforeEach: () => {
    goalBrowserHistory = createMemoryHistory({ initialEntries: ['/library'] });
    readLibraryFinishGoals.mockReset();
    workingOnProfile.mockReset();
    readSavedGame.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Saved finish goals' }));
    const goals = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    const search = await goals.findByRole('searchbox', { name: 'Search finish goals' });
    await userEvent.type(search, ' Game {Enter}');
    await expect(await goals.findByRole('link', { name: 'Earlier Game' })).toBeVisible();
    await expect(search).toHaveValue('Game');
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(accountUlid, null, 'Game');

    await userEvent.click(goals.getByRole('button', { name: 'Next page' }));
    const game = await goals.findByRole('link', { name: indexedGame.title });
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(
      accountUlid,
      owningGameId - 1,
      'Game',
    );
    game.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { level: 1, name: indexedGame.title }),
    ).toBeVisible();
    goalBrowserHistory.back();

    const returned = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    const origin = await returned.findByRole('link', { name: indexedGame.title });
    await waitFor(() => expect(origin).toHaveFocus());
    const restored = returned.getByRole('searchbox', { name: 'Search finish goals' });
    await expect(restored).toHaveValue('Game');
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(
      accountUlid,
      owningGameId - 1,
      'Game',
    );
    let finishRefresh: () => void = () => {};
    readLibraryFinishGoals.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishRefresh = () =>
            resolve({
              accountUlid,
              goals: [
                {
                  accountUlid,
                  gameId: owningGameId,
                  setId: 71,
                  kind: 'beat',
                  mode: 'casual',
                  targetAvailable: true,
                  title: indexedGame.title,
                },
              ],
              nextAfterGameId: null,
            });
        }),
    );
    await waitFor(() => expect(notifyGoalScanCompleted).toBeDefined());
    notifyGoalScanCompleted?.();
    await expect(await returned.findByText('Reading saved goals…')).toBeVisible();
    await expect(origin).toHaveFocus();
    finishRefresh();
    await waitFor(() =>
      expect(returned.queryByText('Reading saved goals…')).not.toBeInTheDocument(),
    );
    await expect(origin).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { level: 1, name: indexedGame.title }),
    ).toBeVisible();
    readLibraryFinishGoals.mockResolvedValueOnce({ accountUlid, goals: [], nextAfterGameId: null });
    goalBrowserHistory.back();

    const emptyPage = within(await canvas.findByRole('region', { name: 'Finish goals' }));
    await expect(await emptyPage.findByText('No saved goals on this page.')).toBeVisible();
    await expect(
      emptyPage.queryByText('No saved finish goals match this search.'),
    ).not.toBeInTheDocument();
    await expect(emptyPage.getByRole('heading', { name: 'Finish goals' })).toHaveFocus();
    await userEvent.click(emptyPage.getByRole('button', { name: 'First page' }));
    await expect(await emptyPage.findByRole('link', { name: 'Earlier Game' })).toBeVisible();
    const emptyPageInput = emptyPage.getByRole('searchbox', { name: 'Search finish goals' });
    await userEvent.click(emptyPage.getByRole('button', { name: 'Clear search' }));
    await expect(emptyPageInput).toHaveFocus();
    await expect(
      await emptyPage.findByRole('link', { name: `RetroAchievements game ${owningGameId - 1}` }),
    ).toBeVisible();
    await expect(readLibraryFinishGoals).toHaveBeenLastCalledWith(accountUlid, null, null);
    await userEvent.type(emptyPageInput, 'absent title{Enter}');
    await expect(
      await emptyPage.findByText('No saved finish goals match this search.'),
    ).toBeVisible();

    readLibraryFinishGoals.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    await userEvent.clear(emptyPageInput);
    await userEvent.type(emptyPageInput, 'Game{Enter}');
    const reload = await emptyPage.findByRole('button', { name: 'Reload goal profile' });
    await expect(emptyPage.queryByRole('searchbox')).not.toBeInTheDocument();
    await expect(emptyPage.getByRole('heading', { name: 'Finish goals' })).toHaveFocus();
    await expect(emptyPage.queryByRole('link')).not.toBeInTheDocument();
    workingOnProfile.mockResolvedValue({
      ...goalProfile,
      accountUlid: '00000000000000000000000ABD',
      displayName: 'Different fixture profile',
    });
    await userEvent.click(reload);
    await expect(await emptyPage.findByText('No saved finish goals.')).toBeVisible();
    await expect(emptyPage.getByRole('searchbox', { name: 'Search finish goals' })).toHaveValue('');
  },
};

const refreshedDateSource = {
  ...dateSource,
  fetchedAt: '2026-12-04T23:08:12Z',
  responseSha256: 'd'.repeat(64),
};
const emptyDateSource = {
  ...dateSource,
  fetchedAt: '2026-12-04T23:10:25Z',
  responseSha256: 'f'.repeat(64),
};
const datesNextPage = `501:${'a'.repeat(64)}`;
const datesChangedPage = `605:${'a'.repeat(64)}`;
let currentDateSource = dateSource;
let detailsAvailable = true;

export const HomeReadsSelectedAchievementDatesOffline: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      retroAchievements: {
        ...progressClient.retroAchievements,
        readAchievementDates: readSavedAchievementDates,
      },
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    currentDateSource = dateSource;
    detailsAvailable = true;
    readProgress.mockImplementation(async () => ({
      ...savedProgress,
      progress: { ...savedProgress.progress, ...currentDateSource },
    }));
    readSavedAchievementDates
      .mockReset()
      .mockImplementation(async (gameId, selectedAccount, cursor) => {
        if (!detailsAvailable) return unavailableAchievementDates(gameId, selectedAccount);
        if (cursor && currentDateSource !== refreshedDateSource) {
          return { ...datesRequestScope, state: 'snapshot_changed' };
        }
        if (currentDateSource === emptyDateSource) {
          return {
            ...datesRequestScope,
            state: 'captured',
            source: currentDateSource,
            entries: [],
            nextCursor: null,
          };
        }
        return {
          ...datesRequestScope,
          state: 'captured',
          source: currentDateSource,
          entries:
            cursor === datesNextPage
              ? [
                  {
                    achievementId: 604,
                    title: 'A narrow escape through the Lantern Gate',
                    achievementType: 'win_condition',
                    earnedAt: '2026-11-22 21:14:39',
                    hardcoreEarnedAt: '2026-11-22 21:14:39',
                  },
                  {
                    achievementId: 605,
                    title: 'Hidden path',
                    achievementType: 'no_type',
                    earnedAt: null,
                    hardcoreEarnedAt: null,
                  },
                ]
              : [
                  {
                    achievementId: 501,
                    title: null,
                    achievementType: null,
                    earnedAt: '2026-11-20 18:25:30',
                    hardcoreEarnedAt: null,
                  },
                ],
          nextCursor: cursor === datesNextPage ? datesChangedPage : datesNextPage,
        };
      });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Saved achievement progress'));
    const disclosure = await canvas.findByText('Saved achievements');
    await expect(readSavedAchievementDates).not.toHaveBeenCalled();
    currentDateSource = refreshedDateSource;
    await userEvent.click(disclosure);
    const reload = await canvas.findByRole('button', { name: 'Reload saved achievements' });
    await expect(
      canvas.queryByRole('table', { name: 'Saved achievements and earned dates' }),
    ).not.toBeInTheDocument();
    reload.focus();
    await userEvent.keyboard('{Enter}');
    const table = await canvas.findByRole('table', { name: 'Saved achievements and earned dates' });
    const older = within(table).getByRole('rowheader', { name: /Achievement 501/ });
    await expect(older).toHaveTextContent('Type unavailable');
    await expect(within(table).getByText('2026-11-20 18:25:30')).toBeVisible();
    await expect(within(table).getByText('No date reported')).toBeVisible();
    await expect(readSavedAchievementDates).toHaveBeenCalledWith(
      owningGameId,
      accountUlid,
      null,
      'all',
    );
    await expect(reload).toHaveFocus();

    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    const later = await canvas.findByRole('rowheader', { name: /Lantern Gate/ });
    await expect(later).toHaveTextContent('#604 · Win Condition');
    await expect(canvas.getByRole('rowheader', { name: /Hidden path/ })).toHaveTextContent(
      '#605 · No type',
    );
    await expect(
      canvas.queryByRole('rowheader', { name: /Achievement 501/ }),
    ).not.toBeInTheDocument();
    await expect(canvas.getAllByText('2026-11-22 21:14:39')).toHaveLength(2);
    await expect(readSavedAchievementDates).toHaveBeenCalledWith(
      owningGameId,
      accountUlid,
      datesNextPage,
      'all',
    );
    await expect(next).toHaveFocus();

    readSavedAchievementDates.mockRejectedValueOnce(new Error('The saved page could not be read.'));
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('button', { name: 'Retry achievements' })).toHaveFocus();
    const previous = canvas.getByRole('button', { name: 'Previous page' });
    previous.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
    await expect(previous).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('rowheader', { name: /Achievement 501/ })).toBeVisible();
    await expect(previous).toHaveFocus();
    await expect(previous).toHaveAttribute('aria-disabled', 'true');

    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('rowheader', { name: /Lantern Gate/ })).toBeVisible();
    currentDateSource = emptyDateSource;
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText(
        'The saved capture changed. Reload saved achievements to see its first page.',
      ),
    ).toBeVisible();
    await expect(readSavedAchievementDates).toHaveBeenCalledWith(
      owningGameId,
      accountUlid,
      datesChangedPage,
      'all',
    );
    await expect(
      canvas.queryByRole('table', { name: 'Saved achievements and earned dates' }),
    ).not.toBeInTheDocument();
    await expect(canvas.queryByText('This capture lists no achievements.')).not.toBeInTheDocument();
    await expect(
      canvas.queryByText('A narrow escape through the Lantern Gate'),
    ).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Reload saved achievements' }));
    await expect(await canvas.findByText('This capture lists no achievements.')).toBeVisible();
    await expect(previous).toHaveAttribute('aria-disabled', 'true');

    await userEvent.click(disclosure);
    await waitFor(() =>
      expect(canvas.queryByText('This capture lists no achievements.')).not.toBeInTheDocument(),
    );
    detailsAvailable = false;
    await userEvent.click(disclosure);
    await expect(
      await canvas.findByText('No saved achievement details are available.'),
    ).toBeVisible();
    await expect(refreshProgress).not.toHaveBeenCalled();
  },
};

const filteredDates = fn<RetroAchievementsClient['readAchievementDates']>(
  async (gameId, selectedAccount, cursor, filter) => {
    const casualOnly = filter === 'casual_to_hardcore';
    return {
      gameId,
      accountUlid: selectedAccount,
      state: 'captured',
      source: dateSource,
      entries: [
        {
          achievementId: casualOnly ? 700 : cursor ? 605 : 501,
          title: casualOnly ? 'Casual crossing' : cursor ? 'Later path' : 'First path',
          achievementType: null,
          earnedAt: '2026-11-20 18:25:30',
          hardcoreEarnedAt: casualOnly ? null : '2026-11-20 18:25:30',
        },
      ],
      nextCursor: casualOnly || cursor ? null : datesNextPage,
    };
  },
);

const gameWithSet = `/game/${owningGameId}?set=${owningGameId}`;
let achievementFilterHistory = createMemoryHistory({ initialEntries: [gameWithSet] });

export const GameFiltersSavedCasualAchievements: Story = {
  args: {
    initialEntry: gameWithSet,
    client: {
      ...gamePageClient,
      retroAchievements: {
        ...gamePageClient.retroAchievements,
        readAchievementDates: filteredDates,
      },
    },
  },
  render: (args) => <ApplicationScenario {...args} history={achievementFilterHistory} />,
  beforeEach: () => {
    achievementFilterHistory = createMemoryHistory({ initialEntries: [gameWithSet] });
    filteredDates.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('rowheader', { name: /First path/ })).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByRole('rowheader', { name: /Later path/ })).toBeVisible();
    const filter = canvas.getByRole('checkbox', { name: 'Casual to Hardcore' });
    filter.focus();
    await userEvent.keyboard(' ');
    await expect(filter).toBeChecked();
    await expect(await canvas.findByRole('rowheader', { name: /Casual crossing/ })).toBeVisible();
    await expect(canvas.queryByRole('rowheader', { name: /Later path/ })).not.toBeInTheDocument();
    await expect(filteredDates).toHaveBeenLastCalledWith(
      owningGameId,
      accountUlid,
      null,
      'casual_to_hardcore',
    );
    await expect(filter).toHaveFocus();
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    const search = new URLSearchParams(achievementFilterHistory.location.search);
    await expect(search.get('set')).toBe(String(owningGameId));
    await expect(search.get('achievementFilter')).toBe('casual_to_hardcore');
    await userEvent.click(canvas.getByRole('link', { name: 'Open Library' }));
    await waitFor(() => expect(achievementFilterHistory.location.pathname).toBe('/library'));
    await waitFor(() =>
      expect(
        canvas.queryByRole('checkbox', { name: 'Casual to Hardcore' }),
      ).not.toBeInTheDocument(),
    );
    achievementFilterHistory.back();
    const restored = await canvas.findByRole('checkbox', { name: 'Casual to Hardcore' });
    await expect(restored).toBeChecked();
    await expect(await canvas.findByRole('rowheader', { name: /Casual crossing/ })).toBeVisible();
    restored.focus();
    await userEvent.keyboard(' ');
    await expect(await canvas.findByRole('rowheader', { name: /First path/ })).toBeVisible();
    await expect(filteredDates).toHaveBeenLastCalledWith(owningGameId, accountUlid, null, 'all');
    await expect(restored).toHaveFocus();
  },
};

export const ExportVerifiedSaveRecoveryFile: Story = {
  args: { client: temporaryPlayClient },
  beforeEach: () => {
    readRecovery.mockReset();
    exportRecovery.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const summary = await canvas.findByText('Save recovery files');
    await userEvent.click(summary);
    const exportSave = await canvas.findByRole('button', { name: 'Export recovery save' });
    await expect(exportSave).toHaveAccessibleDescription(recoveryPath);
    exportSave.focus();
    exportRecovery.mockResolvedValueOnce(null);
    await userEvent.keyboard('{Enter}');
    await expect(exportRecovery).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'cartridge_save',
      recoveryPath,
    );
    await waitFor(() => expect(exportSave).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.queryByText(/Exported to/)).not.toBeInTheDocument();
    await expect(exportSave).toHaveFocus();

    exportRecovery.mockRejectedValueOnce(
      new ApplicationError({
        code: 'backup_destination_in_use',
        message: 'The destination is occupied.',
      }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Choose a new file. The selected destination is in use.'),
    ).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(`Exported to ${recoveredSavePath}.`)).toBeVisible();
    await expect(exportSave).toHaveFocus();

    readRecovery.mockResolvedValueOnce({ files: [], truncated: false, changed: 0, unreadable: 1 });
    exportRecovery.mockRejectedValueOnce(
      new ApplicationError({
        code: 'filesystem_error',
        message: 'The selected recovery file could not be read.',
      }),
    );
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('The selected recovery file could not be read.'),
    ).toBeVisible();
    await expect(await canvas.findByText('Some recovery files could not be read.')).toBeVisible();
    await expect(exportSave).not.toBeInTheDocument();
    await expect(summary).toHaveFocus();
  },
};

const linuxRecoverySavePath = '/example/cache/retroarch-recovery/verified.srm';
const linuxRecoverySaveOutput = '/example/Saves/recovered.srm';
const exportLinuxRecoverySave = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['exportRecovery']
>(async () => ({
  output: linuxRecoverySaveOutput,
  sizeBytes: cartridgeSave.sizeBytes,
  sha256: cartridgeSave.sha256,
  directorySyncError: null,
}));

export const LinuxExportsACartridgeSaveForAMissingCopy: Story = {
  args: {
    client: {
      ...linuxNesTemporaryPlayClient,
      readLibraryPage: async (request) => {
        const page = await linuxNesTemporaryPlayClient.readLibraryPage(request);
        return {
          ...page,
          entries: page.entries.map((entry) =>
            entry.id === copyId ? { ...entry, availability: 'missing' } : entry,
          ),
        };
      },
      retroArchSetup: {
        ...linuxNesTemporaryPlayClient.retroArchSetup,
        readRecovery: async (id, sha256, kind) => ({
          files:
            id === copyId && sha256 === observation.fileSha256 && kind === 'cartridge_save'
              ? [
                  {
                    path: linuxRecoverySavePath,
                    sizeBytes: cartridgeSave.sizeBytes,
                    savedSha256: cartridgeSave.sha256,
                  },
                ]
              : [],
          truncated: false,
          changed: 0,
          unreadable: 0,
        }),
        exportRecovery: exportLinuxRecoverySave,
      },
    },
  },
  beforeEach: () => {
    exportLinuxRecoverySave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Save recovery files', { selector: 'summary' }));
    const action = canvas.getByRole('button', { name: 'Export recovery save' });
    await expect(action).toHaveAccessibleDescription(linuxRecoverySavePath);
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(exportLinuxRecoverySave).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'cartridge_save',
      linuxRecoverySavePath,
    );
    await expect(await canvas.findByText(`Exported to ${linuxRecoverySaveOutput}.`)).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();
  },
};

export const TemporaryPlayRechecksListing: Story = {
  args: { client: temporaryPlayClient },
  beforeEach: () => {
    temporaryPlay.mockClear();
    readRecovery.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    await userEvent.click(file);
    const recoverySummary = await canvas.findByText('Save recovery files');
    await userEvent.click(recoverySummary);
    await expect(canvas.getByText(recoveryPath)).toBeVisible();
    await expect(readRecovery).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'cartridge_save',
    );
    const copyRecoveryPath = canvas.getByRole('button', { name: 'Copy recovery file path' });
    copyRecoveryPath.focus();
    readRecovery.mockResolvedValueOnce({ files: [], truncated: false, changed: 1, unreadable: 0 });
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(
        await canvas.findByText('Some files failed their saved fingerprint check.'),
      ).toBeVisible();
      await expect(copyRecoveryPath).not.toBeInTheDocument();
      await expect(recoverySummary).toHaveFocus();
    } finally {
      focusManager.setFocused(undefined);
    }
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(play).not.toHaveAttribute('aria-disabled', 'true');
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = () => resolve({ state: 'listing_unverified' });
        }),
    );
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    let reopened: HTMLElement;
    try {
      await expect(await canvas.findByText(/Waiting for RetroArch/)).toBeVisible();
      await expect(play).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(file);
      reopened = await canvas.findByRole('button', { name: 'Play temporarily' });
      await expect(await canvas.findByText(/Waiting for RetroArch/)).toBeVisible();
      reopened.focus();
    } finally {
      finish?.();
    }
    await expect(
      await canvas.findByText(
        'The public listing could not be confirmed. Check the file again before playing.',
      ),
    ).toBeVisible();
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await expect(reopened).toHaveFocus();
    const save = canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' });
    await expect(save).not.toBeChecked();
    save.focus();
    await userEvent.keyboard(' ');
    const keep = canvas.getByRole('button', { name: 'Play and keep a save' });
    keep.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
  },
};

const inputSaveId = 'b'.repeat(32);
const cartridgeSave = {
  id: inputSaveId,
  copyId,
  copySha256: observation.fileSha256,
  fileName: 'cartridge.srm',
  capturedAt: observedAt,
  sizeBytes: 8192,
  sha256: 'f'.repeat(64),
};
const recoveredCartridgeSave = { ...cartridgeSave, id: 'e'.repeat(32), sha256: 'b'.repeat(64) };

export const KeepVerifiedCartridgeSaveWithoutSelectingIt: Story = {
  loaders: [
    async () => {
      let kept = false;
      const record = 'd'.repeat(64);
      const keep = fn<NonNullable<ApplicationClient['retroArchSetup']>['keepRecoveredFile']>(
        async () => {
          kept = true;
          return recoveredCartridgeSave;
        },
      );
      const client = {
        ...temporaryPlayClient,
        id: 'library-keep-recovered-cartridge-save',
        retroArchSetup: {
          ...temporaryPlayClient.retroArchSetup,
          readRecovery: async (_copy: string, _source: string, kind: string) => ({
            files:
              kind === 'cartridge_save'
                ? [
                    {
                      path: recoveryPath,
                      savedSha256: recoveredCartridgeSave.sha256,
                      sizeBytes: recoveredCartridgeSave.sizeBytes,
                      recoveryRecordSha256: record,
                    },
                  ]
                : [],
            truncated: false,
            changed: 0,
            unreadable: 0,
          }),
          readHistory: async () => ({
            snapshots: kept ? [recoveredCartridgeSave, cartridgeSave] : [cartridgeSave],
            nextBefore: null,
          }),
          keepRecoveredFile: keep,
        },
      } satisfies ApplicationClient;
      return { client, keep, record };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Cartridge saves', { selector: 'summary' }));
    const saves = canvas.getByRole('combobox', { name: 'Cartridge save' });
    await waitFor(() =>
      expect(saves.querySelector(`option[value="${cartridgeSave.id}"]`)).toBeInTheDocument(),
    );
    await userEvent.selectOptions(saves, cartridgeSave.id);
    await userEvent.click(await canvas.findByText('Save recovery files', { selector: 'summary' }));
    const action = canvas.getByRole('button', { name: 'Keep save in Save history' });
    await expect(action).toHaveAccessibleDescription(recoveryPath);
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Kept the save in Save history.')).toBeVisible();
    await expect(loaded.keep).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'cartridge_save',
      recoveryPath,
      loaded.record,
    );
    await expect(saves).toHaveValue(cartridgeSave.id);
    await expect(Array.from(saves.querySelectorAll('option'), (option) => option.value)).toEqual([
      '',
      recoveredCartridgeSave.id,
      cartridgeSave.id,
    ]);
    await expect(action).toHaveFocus();
  },
};
const checkpoint = {
  ...cartridgeSave,
  id: 'c'.repeat(32),
  fileName: 'cartridge.state.auto',
  sizeBytes: 21952,
  context: {
    systemId,
    pageGameId: compatible.listing.pageGameId,
    ownerGameId: owningGameId,
    raHash: observation.raHash,
    listingCaptureSha256: compatible.listing.captureSha256,
    contentSha256: observation.fileSha256,
    retroarchVersion: '1.22.2',
    executableSha256: '1'.repeat(64),
    coreSha256: '2'.repeat(64),
    format: 'retroarch_state_auto',
    accountObserved: null,
    modeObserved: null,
  },
};
const checkpointRead = fn<NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']>(
  async () => checkpoint,
);
const checkpointPlay = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(async () => ({
  state: 'interrupted',
}));

const previousCheckpointSetup = {
  executable: 'C:\\Example\\retroarch.exe',
  core: 'C:\\Example\\fceumm_libretro.dll',
};
const replacementCheckpointSetup = {
  executable: 'C:\\Replacement\\retroarch.exe',
  core: 'C:\\Replacement\\fceumm_libretro.dll',
};
const readChangedCheckpointSetup =
  fn<NonNullable<ApplicationClient['retroArchSetup']>['readSaved']>();

export const ReviewAChangedSetupBeforeContinuing: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readSaved: readChangedCheckpointSetup,
        readCheckpoint: async () => checkpoint,
        play: checkpointPlay,
      },
    },
  },
  beforeEach: () => {
    readChangedCheckpointSetup.mockReset().mockResolvedValue(previousCheckpointSetup);
    checkpointPlay.mockReset().mockResolvedValue({ state: 'interrupted' });
    checkpointPlay.mockImplementationOnce(async () => {
      readChangedCheckpointSetup.mockResolvedValue(replacementCheckpointSetup);
      return { state: 'setup_changed' };
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Continue playing' }));
    await expect(
      await canvas.findByText('RetroArch setup changed. Review the launch again.'),
    ).toBeVisible();
    await expect(checkpointPlay).toHaveBeenCalledTimes(1);
    await expect(checkpointPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        reviewedSetup: previousCheckpointSetup,
        inputSnapshotId: checkpoint.id,
      }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Review launch' }));
    const review = within(await findRetroArchLaunchReview());
    await expect(review.getByText(/Replacement.*retroarch\.exe/)).toBeVisible();
    await expect(review.getByText(/^Saved /)).toHaveAttribute('datetime', checkpoint.capturedAt);
    await expect(checkpointPlay).toHaveBeenCalledTimes(1);
    await confirmRetroArchLaunch(userEvent);
    await expect(checkpointPlay).toHaveBeenCalledTimes(2);
    await expect(checkpointPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        reviewedSetup: replacementCheckpointSetup,
        inputSnapshotId: checkpoint.id,
      }),
    );
  },
};

export const ContinueFromVerifiedCheckpoint: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readCheckpoint: checkpointRead,
        play: checkpointPlay,
      },
    },
  },
  beforeEach: () => {
    checkpointRead.mockReset();
    checkpointPlay.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    const next = { ...checkpoint, id: 'd'.repeat(32) };
    checkpointPlay.mockResolvedValueOnce({
      state: 'process_exited',
      completed: true,
      receipt: {
        session: 'record_checkpoint',
        copyId,
        sourceSha256: observation.fileSha256,
        contentSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        raHash: observation.raHash,
        listingCaptureSha256: 'd'.repeat(64),
        executable: 'retroarch.exe',
        core: 'fceumm_libretro.dll',
        exitCode: 0,
        exitSuccess: true,
        observation: {
          retroarchVersion: '1.22.2',
          contentLoadReported: true,
          differentContentLoadReported: false,
          coreInitializationReported: true,
          contentRunReported: true,
          logTruncated: false,
        },
        checkpointCapture: { state: 'stored', snapshot: next },
        checkpointLoadConfirmed: true,
      },
    });
    let readStarted: () => void = () => {};
    let completeRead: () => void = () => {};
    const reading = new Promise<void>((resolve) => {
      readStarted = resolve;
    });
    const finishing = new Promise<void>((resolve) => {
      completeRead = resolve;
    });
    checkpointRead.mockImplementationOnce(async () => {
      readStarted();
      await finishing;
      return next;
    });
    resume.focus();
    await userEvent.keyboard('{Enter}');
    try {
      await reading;
      await expect(resume).toHaveAttribute('aria-disabled', 'true');
      await expect(resume).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(checkpointPlay).toHaveBeenCalledTimes(1);
      await expect(checkpointPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'record_checkpoint',
          inputSnapshotId: checkpoint.id,
          system: 'nes_famicom',
          expectedOwnerGameId: null,
        }),
      );
    } finally {
      completeRead();
    }
    await expect(await canvas.findByText('Saved a checkpoint for this game.')).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(checkpointPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: next.id,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await userEvent.click(await canvas.findByText('Checkpoint', { selector: 'summary' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Play from start' }));
    await confirmRetroArchLaunch(userEvent);
    await expect(checkpointPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
  },
};

export const ReviewADamagedCheckpointBeforeStartingFresh: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroArchSetup: {
        ...gamePageClient.retroArchSetup,
        readCheckpoint: checkpointRead,
        play: checkpointPlay,
      },
    },
  },
  beforeEach: () => {
    checkpointRead.mockReset();
    checkpointRead.mockResolvedValueOnce({
      ...checkpoint,
      context: { ...checkpoint.context, ownerGameId: owningGameId + 1 },
    });
    checkpointPlay.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const start = await canvas.findByRole('button', { name: 'Play' });
    await expect(start).toBeEnabled();
    await expect(canvas.queryByRole('button', { name: 'Continue playing' })).toBeNull();
    focusManager.setFocused(false);
    focusManager.setFocused(true);
    const action = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    action.focus();
    checkpointRead.mockRejectedValue(
      new ApplicationError({
        code: 'invalid_save_snapshot',
        message: 'The saved bytes do not match the snapshot fingerprint.',
      }),
    );
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByRole('button', { name: 'Review checkpoint' })).toBe(action);
      await expect(action).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      const summary = canvas.getByText('Checkpoint', { selector: 'summary' });
      await expect(summary).toHaveFocus();
      await expect(checkpointPlay).not.toHaveBeenCalled();

      const fresh = canvas.getByRole('button', { name: 'Play from start' });
      await expect(fresh).toBeVisible();
      await userEvent.tab();
      await expect(fresh).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await confirmRetroArchLaunch(userEvent);
      await expect(checkpointPlay).toHaveBeenCalledTimes(1);
      await expect(checkpointPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: copyId,
          sourceSha256: observation.fileSha256,
          pageGameId: compatible.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: owningGameId,
        }),
      );
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const retainedCheckpoint = 'C:\\Example\\retroarch-save-failed.state.auto';
const exportedCheckpoint = 'C:\\Example\\recovered-checkpoint.state.auto';
const readCheckpointRecovery = fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecovery']>(
  async (_copy, _source, kind) => ({
    files:
      kind === 'checkpoint'
        ? [
            {
              path: retainedCheckpoint,
              savedSha256: checkpoint.sha256,
              sizeBytes: checkpoint.sizeBytes,
            },
          ]
        : [],
    truncated: false,
    changed: 0,
    unreadable: 0,
  }),
);
const exportCheckpointRecovery = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['exportRecovery']
>(async () => ({
  output: exportedCheckpoint,
  sha256: checkpoint.sha256,
  sizeBytes: checkpoint.sizeBytes,
  directorySyncError: null,
}));

export const ExportARetainedCheckpointFromGame: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroArchSetup: {
        ...gamePageClient.retroArchSetup,
        readRecovery: readCheckpointRecovery,
        exportRecovery: exportCheckpointRecovery,
      },
    },
  },
  beforeEach: () => {
    readCheckpointRecovery.mockClear();
    exportCheckpointRecovery.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const checkpointSummary = await canvas.findByText('Checkpoint', { selector: 'summary' });
    await expect(readCheckpointRecovery).not.toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'checkpoint',
    );
    await userEvent.click(checkpointSummary);
    const recoverySummary = await canvas.findByText('Checkpoint recovery files', {
      selector: 'summary',
    });
    await expect(readCheckpointRecovery).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'checkpoint',
    );
    await expect(canvas.queryByText('Save recovery files')).not.toBeInTheDocument();
    await userEvent.click(recoverySummary);
    const action = canvas.getByRole('button', { name: 'Export recovery checkpoint' });
    await expect(action).toHaveAccessibleDescription(retainedCheckpoint);
    await userEvent.click(action);
    await expect(exportCheckpointRecovery).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'checkpoint',
      retainedCheckpoint,
    );
    await expect(await canvas.findByText(`Exported to ${exportedCheckpoint}.`)).toBeVisible();
    await expect(action).toHaveFocus();
  },
};

export const ExportACheckpointForAMissingLibraryCopy: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      readLibraryPage: async (request) => {
        const page = await temporaryPlayClient.readLibraryPage(request);
        return {
          ...page,
          entries: page.entries.map((entry) =>
            entry.id === copyId ? { ...entry, availability: 'missing' } : entry,
          ),
        };
      },
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readRecovery: readCheckpointRecovery,
        exportRecovery: exportCheckpointRecovery,
      },
    },
  },
  beforeEach: () => {
    readCheckpointRecovery.mockClear();
    exportCheckpointRecovery.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Checkpoint', { selector: 'summary' }));
    await expect(
      canvas.queryByRole('checkbox', { name: /Keep a checkpoint/ }),
    ).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();
    await userEvent.click(
      await canvas.findByText('Checkpoint recovery files', { selector: 'summary' }),
    );
    await userEvent.click(
      await canvas.findByRole('button', { name: 'Export recovery checkpoint' }),
    );
    await expect(exportCheckpointRecovery).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      'checkpoint',
      retainedCheckpoint,
    );
    await expect(await canvas.findByText(`Exported to ${exportedCheckpoint}.`)).toBeVisible();
  },
};

const snapshotHistory = fn<NonNullable<ApplicationClient['retroArchSetup']>['readHistory']>(
  async (_copy, _source, _page, _hash, before) =>
    before
      ? { snapshots: [cartridgeSave], nextBefore: null }
      : { snapshots: [], nextBefore: 'older-saves' },
);

export const PlayTheEarlierCartridgeSaveSelectedInLibraryHistory: Story = {
  loaders: [
    async () => {
      const copy = sampleLibrary().entries.find((entry) => entry.id === copyId);
      if (!copy) throw new Error('The fixture needs the tracked NES copy.');
      const { ownerGameId: _owner, ...recorded } = checkpoint.context;
      const earlier = {
        ...cartridgeSave,
        context: { ...recorded, format: 'srm' },
      };
      const readHistory = fn<NonNullable<ApplicationClient['retroArchSetup']>['readHistory']>(
        async (_copy, _source, _page, _hash, before) =>
          before
            ? { snapshots: [earlier], nextBefore: null }
            : { snapshots: [recoveredCartridgeSave], nextBefore: 'older-saves' },
      );
      const launch = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(async () => ({
        state: 'interrupted',
      }));
      const client: ApplicationClient = {
        ...temporaryPlayClient,
        id: 'play-reviewed-earlier-cartridge-save',
        retroAchievements: {
          ...temporaryPlayClient.retroAchievements,
          read: async () => ({
            identity: compatible,
            ownership: { state: 'matched', game: indexedGame },
          }),
        },
        saveHistory: {
          list: async () => ({
            entries: [
              {
                snapshot: earlier,
                copyFileName: copy.fileName,
                copyPath: copy.path,
                copyState: 'current',
              },
            ],
            nextBefore: null,
          }),
          open: async (id) => (id === earlier.id ? { entry: copy, snapshot: earlier } : null),
        },
        retroArchSetup: { ...temporaryPlayClient.retroArchSetup, readHistory, play: launch },
      };
      return { client, readHistory, launch };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
    const row = await canvas.findByRole('button', { name: /^Review saved copy of Orbit Runner/ });
    row.focus();
    await userEvent.keyboard('{Enter}');
    const start = await canvas.findByRole('button', { name: 'Play from selected save' });
    const choice = await canvas.findByRole('combobox', { name: 'Start with' });
    await expect(choice).toHaveValue(inputSaveId);
    await waitFor(() => expect(start).not.toHaveAttribute('aria-disabled', 'true'));
    start.focus();
    await userEvent.keyboard('{Enter}');
    await expect(loaded.launch).not.toHaveBeenCalled();
    await confirmRetroArchLaunch(userEvent);
    await expect(loaded.launch).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId,
        inputSnapshotId: inputSaveId,
        reviewedSnapshotSha256: cartridgeSave.sha256,
        session: 'record_local_save',
        expectedOwnerGameId: indexedGame.gameId,
      }),
    );
    await expect(loaded.readHistory).not.toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      'older-saves',
    );
    await userEvent.selectOptions(choice, recoveredCartridgeSave.id);
    await userEvent.click(start);
    await confirmRetroArchLaunch(userEvent);
    await expect(loaded.launch).toHaveBeenLastCalledWith(
      expect.objectContaining({
        inputSnapshotId: recoveredCartridgeSave.id,
        reviewedSnapshotSha256: recoveredCartridgeSave.sha256,
      }),
    );
    await userEvent.selectOptions(choice, '');
    await userEvent.click(canvas.getByRole('button', { name: 'Play and keep a save' }));
    await confirmRetroArchLaunch(userEvent);
    await expect(loaded.launch).toHaveBeenLastCalledWith(
      expect.objectContaining({ inputSnapshotId: null, session: 'record_local_save' }),
    );
    const fingerprint: unknown = expect.anything();
    await expect(loaded.launch).toHaveBeenLastCalledWith(
      expect.not.objectContaining({ reviewedSnapshotSha256: fingerprint }),
    );
    row.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(async () => {
      await expect(canvas.getByRole('combobox', { name: 'Start with' })).toHaveValue(inputSaveId);
      await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes' })).toHaveFocus();
    });
  },
};

export const ReceivesAReviewedCartridgeSaveForTheSelectedCopy: Story = {
  loaders: [
    async () => {
      const scope = {
        copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
      };
      const review = {
        copyId: scope.copyId,
        pageGameId: scope.pageGameId,
        owningGameId: indexedGame.gameId,
        copySha256: scope.sourceSha256,
        sourceSnapshotId: 'a'.repeat(32),
        receiptSha256: 'b'.repeat(64),
        saveSha256: 'c'.repeat(64),
        sizeBytes: 8192,
        retroarchVersion: '1.22.2',
      };
      const { ownerGameId: _owner, ...context } = checkpoint.context;
      const received = {
        ...cartridgeSave,
        id: 'received-cartridge-save',
        sha256: review.saveSha256,
        context: {
          ...context,
          format: 'srm',
          handoff: {
            sourceSnapshotId: review.sourceSnapshotId,
            receiptSha256: review.receiptSha256,
            owningGameId: review.owningGameId,
          },
        },
      };
      const receiptPath = '/transfer/old-save.receipt.json';
      const savePath = '/transfer/old-save.srm';
      let kept = false;
      const keep = fn<NonNullable<ApplicationClient['cartridgeSaveHandoff']>['keep']>(async () => {
        kept = true;
        return received;
      }).mockRejectedValueOnce(
        new ApplicationError({
          code: 'invalid_save_snapshot',
          message: 'The save or receipt changed. Review the transfer again',
        }),
      );
      const verify = fn<NonNullable<ApplicationClient['cartridgeSaveHandoff']>['review']>(
        async () => review,
      );
      const client: ApplicationClient = {
        ...temporaryPlayClient,
        id: 'received-managed-cartridge-save',
        retroAchievements: {
          ...temporaryPlayClient.retroAchievements,
          read: async () => ({
            identity: compatible,
            ownership: { state: 'matched', game: indexedGame },
          }),
        },
        retroArchSetup: {
          ...temporaryPlayClient.retroArchSetup,
          readHistory: async () => ({
            snapshots: kept ? [received, recoveredCartridgeSave] : [recoveredCartridgeSave],
            nextBefore: null,
          }),
        },
        cartridgeSaveHandoff: {
          selectReceipt: async () => receiptPath,
          selectSave: async () => savePath,
          review: verify,
          keep,
        },
      };
      return {
        client,
        scope,
        receiptPath,
        savePath,
        verify,
        keep,
        review,
        receivedId: received.id,
      };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Cartridge saves', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByText('Receive a cartridge save', { selector: 'summary' }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Choose save receipt' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose received save' }));
    const verify = canvas.getByRole('button', { name: 'Review save for this copy' });
    const keep = canvas.getByRole('button', { name: 'Keep in Save history' });
    await expect(keep).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(verify);
    const review = await canvas.findByText(/This 8 KiB save matches/);
    await expect(review).toHaveFocus();
    await expect(loaded.verify).toHaveBeenCalledWith(
      loaded.scope,
      loaded.receiptPath,
      loaded.savePath,
    );
    await userEvent.click(keep);
    await expect(await canvas.findByText(/The save or receipt changed/)).toBeVisible();
    await expect(keep).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(verify);
    await expect(await canvas.findByText(/This 8 KiB save matches/)).toBeVisible();
    await userEvent.click(keep);
    await expect(await canvas.findByText(/Kept the received save in Save history/)).toHaveFocus();
    await expect(loaded.keep).toHaveBeenLastCalledWith(
      loaded.scope,
      loaded.receiptPath,
      loaded.savePath,
      loaded.review,
    );
    const choice = canvas.getByRole('combobox', { name: 'Cartridge save' });
    await expect(choice).toHaveValue('');
    await expect(canvas.getByRole('option', { name: /Received save/ })).toHaveValue(
      loaded.receivedId as string,
    );
  },
};

export const RestoreAnEarlierCartridgeSave: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: { ...temporaryPlayClient.retroArchSetup, readHistory: snapshotHistory },
    },
  },
  beforeEach: () => {
    temporaryPlay.mockClear();
    snapshotHistory.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(
      await canvas.findByRole('checkbox', { name: 'Keep a new cartridge save' }),
    );
    const select = await canvas.findByRole('combobox', { name: 'Start with' });
    await expect(select).toHaveValue('');
    const older = await canvas.findByRole('button', { name: 'Show older saves' });
    older.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('group', { name: 'Cartridge saves' })).toBeInTheDocument();
    await expect(older).toHaveFocus();
    await expect(snapshotHistory).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      'older-saves',
    );
    await userEvent.selectOptions(select, inputSaveId);
    const start = canvas.getByRole('button', { name: 'Play from selected save' });
    await expect(temporaryPlay).not.toHaveBeenCalled();
    start.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: copyId,
        sourceSha256: observation.fileSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: inputSaveId,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await expect(start).toHaveFocus();
    try {
      snapshotHistory
        .mockResolvedValueOnce({ snapshots: [], nextBefore: 'refreshed-page' })
        .mockResolvedValueOnce({ snapshots: [], nextBefore: 'another-older-page' });
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(
        await canvas.findByText('Show older saves to check for your selection.'),
      ).toBeVisible();
      await expect(start).toHaveAttribute('aria-disabled', 'true');
      await expect(start).toHaveFocus();
      await userEvent.click(older);
      await expect(start).not.toHaveAttribute('aria-disabled', 'true');
      await expect(select).toHaveValue(inputSaveId);

      start.focus();
      snapshotHistory.mockResolvedValueOnce({ snapshots: [], nextBefore: null });
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(
        await canvas.findByText('Choose another save or start a fresh game.'),
      ).toBeVisible();
      await expect(start).toHaveAttribute('aria-disabled', 'true');
      await expect(start).toHaveFocus();
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const exportedSavePath = 'C:\\Example\\exported-save.srm';
const exportSave = fn<NonNullable<ApplicationClient['retroArchSetup']>['exportSave']>(async () => ({
  snapshotId: inputSaveId,
  output: exportedSavePath,
  sizeBytes: cartridgeSave.sizeBytes,
  sha256: cartridgeSave.sha256,
  directorySyncError: null,
}));

const exportedSaveReceiptPath = 'C:\\Example\\save.receipt.json';
const exportSaveReceipt = fn<NonNullable<ApplicationClient['retroArchSetup']>['exportSaveReceipt']>(
  async () => ({
    output: exportedSaveReceiptPath,
    sizeBytes: 180,
    sha256: '2'.repeat(64),
    directorySyncError: null,
  }),
);

export const ExportSaveWithoutEmulatorSetup: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readSaved: async () => null,
        readHistory: async () => ({ snapshots: [cartridgeSave], nextBefore: null }),
        exportSave,
        exportSaveReceipt,
      },
    },
  },
  beforeEach: () => {
    exportSave.mockClear();
    exportSaveReceipt.mockClear();
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    file.focus();
    await userEvent.keyboard('{Enter}');
    const history = await canvas.findByText('Cartridge saves', { selector: 'summary' });
    await userEvent.click(history);
    const select = await canvas.findByRole('combobox', { name: 'Cartridge save' });
    await userEvent.selectOptions(select, inputSaveId);
    const action = canvas.getByRole('button', { name: 'Export selected save' });
    const receiptName = 'Export save handoff receipt';
    await expect(canvas.queryByRole('button', { name: receiptName })).not.toBeInTheDocument();
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Saved to ' + exportedSavePath + '.')).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(exportSave).toHaveBeenCalledTimes(1);
    await expect(exportSave).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      inputSaveId,
      cartridgeSave.fileName,
    );
    const receiptAction = await canvas.findByRole('button', { name: receiptName });
    exportSaveReceipt.mockResolvedValueOnce(null);
    await userEvent.click(receiptAction);
    await expect(canvas.queryByText(/Saved receipt to/)).not.toBeInTheDocument();
    await waitFor(() => expect(receiptAction).not.toHaveAttribute('aria-disabled', 'true'));
    receiptAction.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Saved receipt to ' + exportedSaveReceiptPath + '.'),
    ).toBeVisible();
    await expect(receiptAction).toHaveFocus();
    await expect(exportSaveReceipt).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      inputSaveId,
    );
    await expect(temporaryPlay).not.toHaveBeenCalled();
  },
};

const compareSave = fn<NonNullable<ApplicationClient['retroArchSetup']>['compareSave']>();
const compareCartridgeSaveClient = {
  ...temporaryPlayClient,
  retroArchSetup: {
    ...temporaryPlayClient.retroArchSetup,
    readSaved: async () => null,
    readHistory: async () => ({ snapshots: [cartridgeSave], nextBefore: null }),
    compareSave,
  },
} satisfies ApplicationClient;

export const CompareCartridgeSaveWithoutStartingAnEmulator: Story = {
  args: { client: compareCartridgeSaveClient },
  beforeEach: () => {
    compareSave.mockReset();
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Cartridge saves', { selector: 'summary' }));
    const select = await canvas.findByRole('combobox', { name: 'Cartridge save' });
    const action = canvas.getByRole('button', { name: 'Compare with a local save' });
    await expect(action).toHaveAttribute('aria-disabled', 'true');
    await userEvent.selectOptions(select, inputSaveId);
    compareSave.mockResolvedValueOnce({
      source: exportedSavePath,
      result: {
        snapshotId: inputSaveId,
        bytesMatch: false,
        sizeBytes: cartridgeSave.sizeBytes,
        sha256: '4'.repeat(64),
      },
    });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('exported-save.srm has different bytes from the selected save.'),
    ).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(compareSave).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      inputSaveId,
    );
    await expect(temporaryPlay).not.toHaveBeenCalled();
  },
};

export const LinuxNesComparesCartridgeSaveWithoutStartingAnEmulator: Story = {
  ...CompareCartridgeSaveWithoutStartingAnEmulator,
  args: {
    client: {
      ...compareCartridgeSaveClient,
      readCapabilities: linuxNesTemporaryPlayClient.readCapabilities,
    },
  },
};

type PatchPreparation = NonNullable<ApplicationClient['nesPatchPreparation']>;
const patchPath = 'C:\\Fixture\\orbit.bps';
const preparedCopyPath = 'C:\\Fixture\\prepared.nes';
const patchReview = {
  copyId,
  pageGameId: compatible.listing.pageGameId,
  listingTitle: 'Synthetic patched Orbit Runner',
  listingCaptureSha256: 'a'.repeat(64),
  sourceSha256: observation.fileSha256,
  patchSha256: 'b'.repeat(64),
  outputSha256: 'c'.repeat(64),
  raHash: 'd'.repeat(32),
};
const preparedEntry = {
  id: 'fixture-prepared-orbit-runner',
  rootId: 'console',
  fileName: 'prepared.nes',
  path: preparedCopyPath,
  relativePath: 'prepared.nes',
  extension: 'nes',
  sizeBytes: 16400,
  sha256: 'c'.repeat(64),
  availability: 'present',
  compatibility: 'not_checked',
  firstSeenAt: observedAt,
  scannedAt: observedAt,
} satisfies LibraryEntry;
const localOpenRequest = {
  sourceCopyId: copyId,
  sourceSha256: patchReview.sourceSha256,
  output: preparedCopyPath,
  outputSha256: patchReview.outputSha256,
  outputBytes: preparedEntry.sizeBytes,
  raHash: patchReview.raHash,
  systemId: 7,
  pageGameId: patchReview.pageGameId,
  listingCaptureSha256: patchReview.listingCaptureSha256,
};
const openNesCopy = fn<PatchPreparation['open']>(async () => ({
  state: 'opened',
  entry: preparedEntry,
}));
const savedNesCopy = {
  state: 'saved',
  output: preparedCopyPath,
  directorySyncError: null,
  openRequest: localOpenRequest,
  copy: {
    copyId,
    systemId: 7,
    sourceSha256: patchReview.sourceSha256,
    output: preparedCopyPath,
    outputSha256: patchReview.outputSha256,
    outputBytes: preparedEntry.sizeBytes,
    directorySyncError: null,
    raHash: patchReview.raHash,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    listing: { ...compatible.listing, title: patchReview.listingTitle },
    patch: {
      format: 'bps',
      patchSha256: patchReview.patchSha256,
      inputRaHash: observation.raHash,
    },
  },
} as const;
const reviewPatch = fn<PatchPreparation['review']>(async () => ({
  state: 'ready',
  review: patchReview,
}));
const savePreparedCopy = fn<PatchPreparation['save']>(async () => savedNesCopy);
const exportLocalPatchReceipt = fn<NonNullable<ApplicationClient['exportPreparedCopyReceipt']>>(
  async () => ({ output: preparedCopyPath + '.receipt.json', directorySyncError: null }),
);

const openReceipt = fn<NonNullable<ApplicationClient['openPreparedCopyReceipt']>>();

export const ReopensThePreparedCopyFromAReceipt: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      openPreparedCopyReceipt: openReceipt,
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    openReceipt.mockReset();
    openReceipt
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ state: 'receipt_for_another_source' })
      .mockResolvedValueOnce({ state: 'opened', entry: preparedEntry });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const action = await canvas.findByRole('button', { name: 'Open prepared copy from receipt' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(action).toHaveFocus();
    await expect(openReceipt).toHaveBeenCalledWith(copyId, observation.fileSha256);
    await expect(
      canvas.queryByText('Opening a prepared copy is unavailable on this device.'),
    ).toBeNull();

    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Choose a preparation receipt for this source file.'),
    ).toBeVisible();
    await expect(action).toHaveFocus();

    await userEvent.keyboard('{Enter}');
    const output = await canvas.findByRole('heading', { name: preparedEntry.fileName });
    await expect(output).toHaveFocus();
    await expect(openReceipt).toHaveBeenCalledTimes(3);
  },
};

type PreparationHistory = NonNullable<ApplicationClient['preparedCopyHistory']>;

function preparedOpenRefreshFixture({
  holdOpen = false,
  holdPage = false,
  remountLibrary = false,
} = {}) {
  const snapshot: LibrarySnapshot = sampleLibrary();
  let finishOpen: (() => void) | undefined;
  let finishPage: (() => void) | undefined;
  let holdNextPage = false;
  let scanCount = 0;
  const publishScan = (jobId: string) => {
    const completedAt = `2026-12-06T00:00:0${++scanCount}Z`;
    snapshot.lastScan = { ...fixtureScanReport(snapshot), jobId, completedAt };
    snapshot.roots = snapshot.roots.map((root) =>
      root.id === preparedEntry.rootId ? { ...root, lastScannedAt: completedAt } : root,
    );
  };
  const open = fn<PreparationHistory['open']>(async () => {
    if (holdOpen) {
      await new Promise<void>((resolve) => {
        finishOpen = resolve;
      });
    }
    snapshot.entries.push(preparedEntry);
    publishScan('earlier-external-scan');
    holdNextPage = holdPage;
    return { state: 'opened', entry: preparedEntry };
  });
  const reads = fixtureLibraryReads(snapshot, []);
  return {
    open,
    remountLibrary,
    publishScan,
    changePreparedCopy: () => {
      snapshot.entries = snapshot.entries.map((entry) =>
        entry.id === preparedEntry.id ? { ...entry, sha256: '9'.repeat(64) } : entry,
      );
      publishScan('prepared-copy-changed');
    },
    releaseOpen: () => finishOpen?.(),
    isPageHeld: () => finishPage !== undefined,
    releasePage: () => finishPage?.(),
    client: {
      ...progressClient,
      ...reads,
      readLibraryPage: async (request) => {
        if (holdNextPage) {
          holdNextPage = false;
          await new Promise<void>((resolve) => {
            finishPage = resolve;
          });
        }
        return reads.readLibraryPage(request);
      },
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      preparedCopyHistory: {
        status: async () => null,
        locate: async () => null,
        list: async () => ({
          copies: [
            {
              output: preparedCopyPath,
              listingTitle: patchReview.listingTitle,
              recordedAt: observedAt,
              sourceSha256: observation.fileSha256,
              relocatedOutput: null,
              recovery: { kind: 'local_nes', format: 'ips' },
            },
          ],
          nextBefore: null,
        }),
        open,
        rebuild: async () => null,
      },
    } satisfies ApplicationClient,
  };
}

export const PreparedCopyStaysSelectedWhenInventoryRefreshes: Story = {
  loaders: [async () => ({ fixture: preparedOpenRefreshFixture({ holdPage: true }) })],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof preparedOpenRefreshFixture>;
    return <ApplicationScenario {...args} client={fixture.client} />;
  },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, loaded, userEvent }) => {
    const { open, publishScan, isPageHeld, releasePage } = loaded.fixture as ReturnType<
      typeof preparedOpenRefreshFixture
    >;
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    const action = await canvas.findByRole('button', {
      name: `Open prepared copy ${preparedCopyPath}`,
    });
    action.focus();
    await userEvent.keyboard('{Enter}');
    try {
      const row = await canvas.findByRole('row', { name: /prepared\.nes/ });
      await expect(within(row).getByRole('button', { name: /^prepared\.nes/ })).toHaveAttribute(
        'aria-pressed',
        'true',
      );
      await expect(canvas.getByRole('heading', { name: preparedEntry.fileName })).toHaveFocus();
      await expect(open).toHaveBeenCalledTimes(1);
      await expect(open).toHaveBeenCalledWith(copyId, observation.fileSha256, preparedCopyPath);
      await expect(isPageHeld()).toBe(true);
      publishScan('later-external-scan');
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await waitFor(() =>
        expect(
          canvas.queryByRole('complementary', { name: 'Selected file details' }),
        ).not.toBeInTheDocument(),
      );
    } finally {
      releasePage();
      focusManager.setFocused(undefined);
    }
  },
};

export const PreparedOpenRefreshKeepsTheNewerSelection: Story = {
  ...PreparedCopyStaysSelectedWhenInventoryRefreshes,
  loaders: [async () => ({ fixture: preparedOpenRefreshFixture({ holdOpen: true }) })],
  play: async ({ canvas, loaded, userEvent }) => {
    const { open, releaseOpen, remountLibrary } = loaded.fixture as ReturnType<
      typeof preparedOpenRefreshFixture
    >;
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: `Open prepared copy ${preparedCopyPath}` }),
    );
    try {
      await expect(open).toHaveBeenCalledTimes(1);
      if (remountLibrary) {
        await userEvent.click(canvas.getByRole('link', { name: 'Discover' }));
        await waitFor(() =>
          expect(
            canvas.queryByRole('button', { name: /^Lantern Valley\.sfc/ }),
          ).not.toBeInTheDocument(),
        );
        await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
      }
      await userEvent.click(await canvas.findByRole('button', { name: /^Lantern Valley\.sfc/ }));
      await expect(
        await canvas.findByRole('heading', { name: 'Lantern Valley.sfc' }),
      ).toBeVisible();
    } finally {
      releaseOpen();
    }
    const row = await canvas.findByRole('row', { name: /prepared\.nes/ });
    await expect(within(row).getByRole('button', { name: /^prepared\.nes/ })).toHaveAttribute(
      'aria-pressed',
      'false',
    );
    await expect(canvas.getByRole('heading', { name: 'Lantern Valley.sfc' })).toBeVisible();
  },
};

export const PreparedOpenRefreshKeepsTheSelectionOnReturningToLibrary: Story = {
  ...PreparedOpenRefreshKeepsTheNewerSelection,
  loaders: [
    async () => ({
      fixture: preparedOpenRefreshFixture({ holdOpen: true, remountLibrary: true }),
    }),
  ],
};

const listSavedPreparations = fn<PreparationHistory['list']>();
const openSavedPreparation = fn<PreparationHistory['open']>();
const rebuildSavedPreparation = fn<PreparationHistory['rebuild']>();

export const PreparedCopyReturnsAfterSessionNavigation: Story = {
  loaders: [
    async () => ({
      fixture: preparedOpenRefreshFixture(),
      history: createMemoryHistory({ initialEntries: ['/library?q=Orbit'] }),
    }),
  ],
  render: (args, { loaded }) => {
    const fixture = loaded.fixture as ReturnType<typeof preparedOpenRefreshFixture>;
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    return <ApplicationScenario {...args} client={fixture.client} history={history} />;
  },
  beforeEach: resetProgressScenario,
  play: async ({ canvas, loaded, userEvent }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const { changePreparedCopy } = loaded.fixture as ReturnType<typeof preparedOpenRefreshFixture>;
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: `Open prepared copy ${preparedCopyPath}` }),
    );
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: `View details for ${preparedEntry.fileName}` }),
    ).toBeNull();
    history.push('/session');
    await expect(await canvas.findByRole('heading', { name: 'Session' })).toBeVisible();
    history.back();
    const prepared = await canvas.findByRole('heading', { name: preparedEntry.fileName });
    await expect(prepared).toBeVisible();
    await expect(history.location.search).toContain('q=Orbit');
    await expect(
      canvas.queryByRole('button', { name: `View details for ${preparedEntry.fileName}` }),
    ).toBeNull();
    history.forward();
    await expect(await canvas.findByRole('heading', { name: 'Session' })).toBeVisible();
    changePreparedCopy();
    history.back();
    await waitFor(() =>
      expect(
        canvas.getByText('The prepared copy changed or is no longer available in Library.'),
      ).toBeVisible(),
    );
    await expect(canvas.queryByRole('heading', { name: preparedEntry.fileName })).toBeNull();
    await expect(history.location.search).toContain('q=Orbit');
  },
};

export const ReopensFromPreparedCopyHistory: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      preparedCopyHistory: {
        status: async () => null,
        locate: async () => null,
        list: listSavedPreparations,
        open: openSavedPreparation,
        rebuild: rebuildSavedPreparation,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    const cursor = { recordedAt: '2026-12-02T01:00:00Z', output: '/games/Other version.nes' };
    const recorded = {
      output: preparedCopyPath,
      listingTitle: patchReview.listingTitle,
      recordedAt: '2026-12-01T01:00:00Z',
      sourceSha256: observation.fileSha256,
      relocatedOutput: null,
      recovery: { kind: 'local_nes', format: 'bps' } as const,
    };
    listSavedPreparations.mockReset();
    listSavedPreparations.mockRejectedValueOnce(new Error('The workspace read failed.'));
    listSavedPreparations.mockImplementation(async (_copyId, before) =>
      before
        ? { copies: [recorded], nextBefore: null }
        : {
            copies: [{ ...recorded, ...cursor, sourceSha256: '0'.repeat(64) }],
            nextBefore: cursor,
          },
    );
    openSavedPreparation.mockReset();
    openSavedPreparation
      .mockResolvedValueOnce({ state: 'output_changed' })
      .mockResolvedValueOnce({ state: 'output_missing' })
      .mockResolvedValueOnce({ state: 'output_missing' })
      .mockResolvedValueOnce({ state: 'opened', entry: preparedEntry });
    rebuildSavedPreparation.mockReset();
    rebuildSavedPreparation
      .mockResolvedValueOnce({ state: 'output_exists', output: preparedCopyPath })
      .mockResolvedValueOnce({ state: 'picker_canceled' })
      .mockResolvedValueOnce({
        state: 'patch_rejected',
        reason: 'The patch differs from the recorded patch.',
      })
      .mockResolvedValueOnce({ state: 'prepared', copy: savedNesCopy.copy });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const disclosure = await canvas.findByText('Prepared copies', { selector: 'summary' });
    await userEvent.click(disclosure);
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not load prepared copies.',
    );
    const reload = canvas.getByRole('button', { name: 'Reload prepared copies' });
    reload.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Prepared for an earlier source version.')).toBeVisible();
    await expect(disclosure).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Older prepared copies' }));
    const action = await canvas.findByRole('button', {
      name: `Open prepared copy ${preparedCopyPath}`,
    });
    await userEvent.click(action);
    await expect(await canvas.findByText(/^The prepared file has changed/)).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(canvas.queryByRole('button', { name: 'Rebuild copy' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/^The prepared file is missing/)).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Rebuild copy' }));
    await expect(await canvas.findByText(/^A file is already at this location/)).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(canvas.queryByRole('button', { name: 'Rebuild copy' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Enter}');
    const rebuild = await canvas.findByRole('button', { name: 'Rebuild copy' });
    await expect(await canvas.findByText(/Choose the original BPS patch/)).toBeVisible();
    await userEvent.click(rebuild);
    await expect(await canvas.findByText('Patch selection canceled.')).toBeVisible();
    await expect(rebuild).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('The patch differs from the recorded patch.'),
    ).toBeVisible();
    await expect(rebuild).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/^Copy rebuilt\./)).toBeVisible();
    await expect(action).toHaveFocus();
    await expect(canvas.queryByRole('button', { name: 'Rebuild copy' })).not.toBeInTheDocument();
    await expect(rebuildSavedPreparation).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      preparedCopyPath,
      { kind: 'local_nes', format: 'bps' },
    );
    await userEvent.keyboard('{Enter}');
    const output = await canvas.findByRole('heading', { name: preparedEntry.fileName });
    await expect(output).toHaveFocus();
    await expect(openSavedPreparation).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      preparedCopyPath,
    );
  },
};

export const RetriesARecordedCatalogPatch: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      preparedCopyHistory: {
        status: async () => null,
        locate: async () => null,
        list: async () => ({
          copies: [
            {
              output: preparedCopyPath,
              listingTitle: patchReview.listingTitle,
              recordedAt: observedAt,
              sourceSha256: observation.fileSha256,
              relocatedOutput: null,
              recovery: { kind: 'catalog_bps' },
            },
          ],
          nextBefore: null,
        }),
        open: openSavedPreparation,
        rebuild: rebuildSavedPreparation,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    openSavedPreparation.mockReset();
    openSavedPreparation
      .mockResolvedValueOnce({ state: 'output_missing' })
      .mockResolvedValueOnce({ state: 'opened', entry: preparedEntry });
    rebuildSavedPreparation.mockReset();
    rebuildSavedPreparation
      .mockResolvedValueOnce({ state: 'patch_download_failed', reason: 'unavailable' })
      .mockResolvedValueOnce({
        state: 'patch_target_mismatch',
        expected: savedNesCopy.copy.raHash,
        actual: '0'.repeat(32),
      })
      .mockResolvedValueOnce({ state: 'prepared', copy: savedNesCopy.copy });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    const open = await canvas.findByRole('button', {
      name: 'Open prepared copy ' + preparedCopyPath,
    });
    await userEvent.click(open);
    const rebuild = await canvas.findByRole('button', { name: 'Rebuild copy' });
    await expect(
      await canvas.findByText('The app will download the recorded patch from RAPatches.'),
    ).toBeVisible();
    await userEvent.click(rebuild);
    await expect(
      await canvas.findByText(/Could not download the recorded patch from RAPatches/),
    ).toBeVisible();
    await expect(rebuild).toHaveFocus();
    await expect(openSavedPreparation).toHaveBeenCalledTimes(1);
    await expect(rebuildSavedPreparation).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      preparedCopyPath,
      { kind: 'catalog_bps' },
    );
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('The downloaded patch did not produce the recorded version.'),
    ).toBeVisible();
    await expect(rebuild).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/^Copy rebuilt\./)).toBeVisible();
    await expect(open).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toHaveFocus();
  },
};

const relocatedPreparedPath = '/games/moved/' + preparedEntry.fileName;

export const LocatesTheRegisteredPreparedCopyFromHistory: Story = {
  loaders: [
    async () => {
      let relocated = false;
      const readStatus: NonNullable<
        ApplicationClient['preparedCopyHistory']
      >['status'] = async () => ({
        recordedOutput: preparedCopyPath,
        receiptSha256: 'f'.repeat(64),
        outputSha256: preparedEntry.sha256,
        registeredCopy: {
          copyId: preparedEntry.id,
          path: preparedCopyPath,
          lastRecordedAvailability: 'present',
          storedFingerprintMatchesReceipt: true,
          locateExtension: 'nes',
        },
      });
      const readFailure = new Error('The saved location could not be read.');
      const status = fn(readStatus)
        .mockRejectedValueOnce(readFailure)
        .mockImplementationOnce(readStatus)
        .mockRejectedValueOnce(readFailure);
      const locate = fn<NonNullable<ApplicationClient['preparedCopyHistory']>['locate']>(
        async () => {
          relocated = true;
          return {
            copyId: preparedEntry.id,
            path: relocatedPreparedPath,
            fileName: preparedEntry.fileName,
          };
        },
      );
      locate.mockResolvedValueOnce(null);
      locate.mockRejectedValueOnce(
        new ApplicationError({
          code: 'invalid_copy_relink',
          message: 'The selected file does not match the saved bytes for this copy.',
        }),
      );
      const client: ApplicationClient = {
        ...progressClient,
        id: 'locate-registered-prepared-history-copy',
        readCapabilities: async () => ({
          ...(await progressClient.readCapabilities()),
          patching: true,
        }),
        preparedCopyHistory: {
          list: async () => ({
            copies: [
              {
                output: preparedCopyPath,
                listingTitle: patchReview.listingTitle,
                recordedAt: observedAt,
                sourceSha256: observation.fileSha256,
                relocatedOutput: relocated ? relocatedPreparedPath : null,
                recovery: { kind: 'from_original' },
              },
            ],
            nextBefore: null,
          }),
          status,
          locate,
          open: async () =>
            relocated
              ? { state: 'opened', entry: { ...preparedEntry, path: relocatedPreparedPath } }
              : { state: 'output_missing' },
          rebuild: async () => null,
        },
      };
      return { client, status, locate };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  beforeEach: resetProgressScenario,
  play: async ({ canvas, userEvent, loaded }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    const open = await canvas.findByRole('button', {
      name: `Open prepared copy ${preparedCopyPath}`,
    });
    await expect(loaded.status).not.toHaveBeenCalled();
    await userEvent.click(open);
    await userEvent.click(await canvas.findByRole('button', { name: 'Retry location check' }));
    const locate = await canvas.findByRole('button', { name: 'Locate prepared copy' });
    await waitFor(() => expect(locate).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(open).toHaveFocus();
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      const retry = await canvas.findByRole('button', { name: 'Retry location check' });
      await expect(locate).toHaveAttribute('aria-disabled', 'true');
      await userEvent.click(retry);
      await waitFor(() => expect(locate).not.toHaveAttribute('aria-disabled', 'true'));
    } finally {
      focusManager.setFocused(undefined);
    }
    await userEvent.click(locate);
    await expect(await canvas.findByText('File selection canceled.')).toBeVisible();
    await expect(locate).toHaveFocus();
    await userEvent.click(locate);
    await expect(
      await canvas.findByText('The selected file does not match the saved bytes for this copy.'),
    ).toBeVisible();
    await expect(locate).toHaveFocus();
    await userEvent.click(locate);
    await expect(loaded.locate).toHaveBeenLastCalledWith(
      {
        sourceCopyId: copyId,
        recordedOutput: preparedCopyPath,
        receiptSha256: 'f'.repeat(64),
        copyId: preparedEntry.id,
        outputSha256: preparedEntry.sha256,
        registeredPath: preparedCopyPath,
      },
      'nes',
    );
    const reopened = await canvas.findByRole('button', {
      name: `Open prepared copy ${relocatedPreparedPath}`,
    });
    await expect(reopened).toHaveFocus();
    await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes' })).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toBeVisible();
  },
};

export const RebuildsAPreparedCopyFromItsOriginal: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      preparedCopyHistory: {
        status: async () => null,
        locate: async () => null,
        list: async () => ({
          copies: [
            {
              output: preparedCopyPath,
              listingTitle: patchReview.listingTitle,
              recordedAt: observedAt,
              sourceSha256: observation.fileSha256,
              relocatedOutput: relocatedPreparedPath,
              recovery: { kind: 'from_original' },
            },
          ],
          nextBefore: null,
        }),
        open: openSavedPreparation,
        rebuild: rebuildSavedPreparation,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    openSavedPreparation.mockReset();
    openSavedPreparation.mockResolvedValueOnce({ state: 'output_missing' }).mockResolvedValueOnce({
      state: 'opened',
      entry: { ...preparedEntry, path: relocatedPreparedPath },
    });
    rebuildSavedPreparation.mockReset();
    const { patch: _patch, ...copy } = savedNesCopy.copy;
    rebuildSavedPreparation
      .mockResolvedValueOnce({ state: 'copy_rejected', reason: { state: 'copy_changed' } })
      .mockResolvedValueOnce({
        state: 'prepared',
        copy: { ...copy, output: relocatedPreparedPath },
      });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(await canvas.findByText('Prepared copies', { selector: 'summary' }));
    const open = await canvas.findByRole('button', {
      name: 'Open prepared copy ' + relocatedPreparedPath,
    });
    await userEvent.click(open);
    await expect(openSavedPreparation).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      preparedCopyPath,
    );
    const rebuild = await canvas.findByRole('button', { name: 'Rebuild copy' });
    await expect(
      await canvas.findByText('Rebuild this version from the original file.'),
    ).toBeVisible();
    await userEvent.click(rebuild);
    await expect(
      await canvas.findByText(
        'The original file changed. Restore the original version before rebuilding.',
      ),
    ).toBeVisible();
    await expect(rebuild).toHaveFocus();
    await expect(rebuildSavedPreparation).toHaveBeenCalledTimes(1);
    await expect(rebuildSavedPreparation).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      preparedCopyPath,
      { kind: 'from_original' },
    );
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/^Copy rebuilt\./)).toBeVisible();
    await expect(open).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toHaveFocus();
  },
};

export const ReviewThenSaveANesPatch: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      exportPreparedCopyReceipt: exportLocalPatchReceipt,
      nesPatchPreparation: {
        choosePatch: async () => patchPath,
        review: reviewPatch,
        save: savePreparedCopy,
        open: openNesCopy,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    reviewPatch.mockClear();
    savePreparedCopy.mockClear();
    openNesCopy.mockReset();
    exportLocalPatchReceipt.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    const disclosure = await canvas.findByText('Prepare a patched NES copy', {
      selector: 'summary',
    });
    await userEvent.click(disclosure);
    const page = await canvas.findByRole('spinbutton', { name: 'RetroAchievements game page ID' });
    await expect(page).toBeVisible();
    await userEvent.type(page, String(patchReview.pageGameId));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose BPS patch' }));
    await expect(await canvas.findByText('orbit.bps')).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Save prepared copy' }),
    ).not.toBeInTheDocument();
    const review = canvas.getByRole('button', { name: 'Review patch' });
    await userEvent.click(review);
    const heading = await canvas.findByRole('heading', { name: 'Review patched copy' });
    await expect(heading).toHaveFocus();
    await expect(reviewPatch).toHaveBeenCalledWith(
      copyId,
      observation.fileSha256,
      patchReview.pageGameId,
      patchPath,
    );

    const save = canvas.getByRole('button', { name: 'Save prepared copy' });
    savePreparedCopy.mockResolvedValueOnce({ state: 'review_changed' });
    await userEvent.click(save);
    await expect(
      await canvas.findByText('The patch or saved listing changed. Review the patch again.'),
    ).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Export receipt' })).not.toBeInTheDocument();
    await expect(save).toHaveAttribute('aria-disabled', 'true');
    await expect(save).toHaveFocus();
    await userEvent.click(review);
    savePreparedCopy.mockResolvedValueOnce({ state: 'destination_recorded' });
    const retrySave = await canvas.findByRole('button', { name: 'Save prepared copy' });
    await userEvent.click(retrySave);
    await expect(
      await canvas.findByText(
        'An earlier preparation uses this location. Choose a different filename or folder.',
      ),
    ).toBeVisible();
    await expect(retrySave).toHaveFocus();
    await expect(retrySave).not.toHaveAttribute('aria-disabled', 'true');
    let finishPublication: (() => void) | undefined;
    savePreparedCopy.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishPublication = () => resolve(savedNesCopy);
        }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Save prepared copy' }));
    try {
      await expect(
        await canvas.findByRole('progressbar', { name: 'Saving cartridge copy' }),
      ).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await expect(
        canvas.queryByRole('complementary', { name: 'Selected file details' }),
      ).not.toBeInTheDocument();
    } finally {
      finishPublication?.();
    }
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(await canvas.findByText(preparedCopyPath)).toBeVisible();
    await expect(savePreparedCopy).toHaveBeenLastCalledWith(patchReview, patchPath);
    const exportReceipt = canvas.getByRole('button', { name: 'Export receipt' });
    await userEvent.click(exportReceipt);
    await expect(await canvas.findByText('Preparation receipt exported.')).toBeVisible();
    await expect(exportLocalPatchReceipt).toHaveBeenCalledWith(savedNesCopy.copy);
    await expect(exportReceipt).toHaveFocus();
    const openCopy = canvas.getByRole('button', { name: 'Open prepared copy' });
    openNesCopy.mockResolvedValueOnce({ state: 'output_changed' });
    await userEvent.click(openCopy);
    await expect(await canvas.findByText(/^The prepared file has changed/)).toBeVisible();
    await expect(openCopy).toHaveFocus();
    await userEvent.click(openCopy);
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toHaveFocus();
    await expect(openNesCopy).toHaveBeenLastCalledWith(localOpenRequest);
  },
};

type CatalogPatch = NonNullable<ApplicationClient['catalogPatchPreparation']>;
const catalogReview = {
  copyId,
  systemId: 7,
  pageGameId: compatible.listing.pageGameId,
  sourceSha256: observation.fileSha256,
  targetRaHash: 'e'.repeat(32),
  listingCaptureSha256: 'a'.repeat(64),
  patchCaptureSha256: 'b'.repeat(64),
  downloadUrl: 'https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/Example.zip',
};

const catalogPatchReady = {
  state: 'ready',
  review: catalogReview,
  listing: compatible.listing,
  patchListing: 'supported_game_files',
  patchSource: {
    gameId: catalogReview.pageGameId,
    captureSha256: catalogReview.patchCaptureSha256,
    sourceUrl: `https://retroachievements.org/API/API_GetGameHashes.php?i=${catalogReview.pageGameId}`,
    capturedAt: compatible.listing.capturedAt,
    sourceKind: 'offline_capture',
  },
  outputExtensions: ['nes'],
} satisfies Awaited<ReturnType<CatalogPatch['review']>>;
const findCatalogPatch = fn<CatalogPatch['review']>(async () => catalogPatchReady);
const unavailableCatalogTarget = '1'.repeat(32);
const catalogPatchTargets = {
  state: 'patch_selection_required',
  targetRaHashes: [unavailableCatalogTarget, catalogReview.targetRaHash],
} satisfies Awaited<ReturnType<CatalogPatch['review']>>;

const chooseCatalogPatch = fn<CatalogPatch['review']>(
  async (_copyId, _sourceSha256, _systemId, _pageGameId, targetRaHash) => {
    if (targetRaHash === catalogReview.targetRaHash) return catalogPatchReady;
    if (targetRaHash !== undefined) return { state: 'patch_target_unavailable' };
    return catalogPatchTargets;
  },
);

const preparedCopyResult = {
  state: 'prepared',
  copy: {
    copyId,
    systemId: catalogReview.systemId,
    sourceSha256: catalogReview.sourceSha256,
    output: preparedCopyPath,
    outputSha256: 'c'.repeat(64),
    outputBytes: 16400,
    directorySyncError: null,
    raHash: catalogReview.targetRaHash,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    listing: compatible.listing,
  },
} satisfies Awaited<ReturnType<CatalogPatch['save']>>;
const listedPatchResult = {
  ...preparedCopyResult,
  copy: {
    ...preparedCopyResult.copy,
    patch: {
      format: 'bps',
      patchSha256: 'd'.repeat(64),
      archiveSha256: 'e'.repeat(64),
      inputRaHash: 'f'.repeat(32),
      catalog: {
        source: catalogPatchReady.patchSource,
        targetRaHash: catalogReview.targetRaHash,
        downloadUrl: catalogReview.downloadUrl,
      },
    },
  },
} satisfies Awaited<ReturnType<CatalogPatch['save']>>;
const publishCatalogCopy = fn<CatalogPatch['save']>(async () => listedPatchResult);

const exportedPatchReceiptPath = preparedCopyPath + '.receipt.json';
const exportPatchReceipt = fn<NonNullable<ApplicationClient['exportPreparedCopyReceipt']>>(
  async () => ({ output: exportedPatchReceiptPath, directorySyncError: null }),
);

const openCatalogCopy = fn<CatalogPatch['open']>(async () => ({
  state: 'opened',
  entry: preparedEntry,
}));

type VerifiedCopy = NonNullable<ApplicationClient['verifiedNesCopy']>;
const saveUnpatchedCopy = fn<VerifiedCopy['save']>();
const openUnpatchedCopy = fn<VerifiedCopy['open']>(async () => ({
  state: 'opened',
  entry: preparedEntry,
}));

export const SaveASeparateVerifiedNesCopy: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroAchievements: {
        ...temporaryPlayClient.retroAchievements,
        read: async () => ({ identity: compatible, ownership: { state: 'hash_unavailable' } }),
      },
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        verifiedNesCopy: true,
      }),
      verifiedNesCopy: { save: saveUnpatchedCopy, open: openUnpatchedCopy },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    saveUnpatchedCopy.mockReset();
    openUnpatchedCopy.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const details = await canvas.findByRole('button', {
      name: 'View details for Orbit Runner.nes',
    });
    await userEvent.click(details);
    const save = await canvas.findByRole('button', { name: 'Save separate NES copy' });
    saveUnpatchedCopy.mockResolvedValueOnce(null);
    await userEvent.click(save);
    await expect(save).not.toHaveAttribute('aria-disabled', 'true');
    await expect(
      canvas.queryByRole('button', { name: 'Open prepared copy' }),
    ).not.toBeInTheDocument();
    saveUnpatchedCopy.mockResolvedValueOnce({
      state: 'listing_unverified',
      raHash: observation.raHash,
    });
    await userEvent.click(save);
    await expect(
      await canvas.findByText(
        'The current listing no longer matches this check. Check the file again.',
      ),
    ).toBeVisible();
    await expect(saveUnpatchedCopy).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      compatible.listing.pageGameId,
      compatible.listing.captureSha256,
    );
    let finish: (() => void) | undefined;
    saveUnpatchedCopy.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = () => resolve(preparedCopyResult);
        }),
    );
    await userEvent.click(save);
    try {
      await expect(
        await canvas.findByRole('button', { name: 'Saving cartridge copy…' }),
      ).toHaveAttribute('aria-disabled', 'true');
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    } finally {
      finish?.();
    }
    await userEvent.click(details);
    await expect(await canvas.findByText('Saved a verified cartridge copy.')).toBeVisible();
    let finishOpening: (() => void) | undefined;
    openUnpatchedCopy.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishOpening = () => resolve({ state: 'opened', entry: preparedEntry });
        }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    try {
      await expect(
        await canvas.findByRole('button', { name: 'Checking prepared copy…' }),
      ).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(details);
      await expect(await canvas.findByRole('heading', { name: 'Orbit Runner.nes' })).toBeVisible();
    } finally {
      finishOpening?.();
    }
    await waitFor(async () => {
      await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes' })).toBeVisible();
      await expect(canvas.getByRole('button', { name: 'Open prepared copy' })).not.toHaveAttribute(
        'aria-disabled',
        'true',
      );
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toHaveFocus();
  },
};

export const ChooseOneOfSeveralListedPatchTargets: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        patching: true,
      }),
      retroAchievements: {
        ...temporaryPlayClient.retroAchievements,
        read: async () => ({ identity: compatible, ownership: { state: 'hash_unavailable' } }),
      },
      catalogPatchPreparation: {
        review: chooseCatalogPatch,
        save: publishCatalogCopy,
        open: openCatalogCopy,
      },
    },
  },
  beforeEach: () => {
    chooseCatalogPatch.mockClear();
    publishCatalogCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(
      await canvas.findByText('Prepare a listed patch', { selector: 'summary' }),
    );
    const find = canvas.getByRole('button', { name: 'Find listed patch' });
    const saveName = 'Download patch and save copy';
    const close = canvas.getByRole('button', { name: 'Close file details' });
    let finishLookup: (() => void) | undefined;
    chooseCatalogPatch.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishLookup = () => resolve(catalogPatchTargets);
        }),
    );
    await userEvent.click(find);
    try {
      close.focus();
      await expect(find).toHaveAttribute('aria-disabled', 'true');
    } finally {
      finishLookup?.();
    }
    await canvas.findByRole('combobox', { name: 'Patch target hash' });
    await expect(close).toHaveFocus();

    await userEvent.click(find);
    const targets = await canvas.findByRole('combobox', { name: 'Patch target hash' });
    await expect(targets).toHaveFocus();
    const choose = canvas.getByRole('button', { name: 'Review selected target' });
    await expect(choose).toHaveAttribute('aria-disabled', 'true');
    await expect(canvas.queryByRole('button', { name: saveName })).not.toBeInTheDocument();

    await userEvent.selectOptions(targets, unavailableCatalogTarget);
    choose.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/This patch target is unavailable/)).toBeVisible();
    await expect(find).toHaveFocus();
    await expect(canvas.queryByRole('button', { name: saveName })).not.toBeInTheDocument();

    await userEvent.click(find);
    const refreshed = await canvas.findByRole('combobox', { name: 'Patch target hash' });
    await expect(refreshed).toHaveValue('');
    await userEvent.selectOptions(refreshed, catalogReview.targetRaHash);
    let finishReview: (() => void) | undefined;
    chooseCatalogPatch.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishReview = () => resolve(catalogPatchReady);
        }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Review selected target' }));
    try {
      close.focus();
      await expect(find).toHaveAttribute('aria-disabled', 'true');
    } finally {
      finishReview?.();
    }
    await canvas.findByRole('heading', { name: 'Review listed patch' });
    await expect(close).toHaveFocus();

    await userEvent.click(find);
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'Patch target hash' }),
      catalogReview.targetRaHash,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Review selected target' }));
    const heading = await canvas.findByRole('heading', { name: 'Review listed patch' });
    await expect(heading).toHaveFocus();
    await expect(
      within(heading.parentElement!).getByText(catalogReview.targetRaHash, { exact: true }),
    ).toBeVisible();
    await expect(chooseCatalogPatch).toHaveBeenLastCalledWith(
      copyId,
      catalogReview.sourceSha256,
      7,
      catalogReview.pageGameId,
      catalogReview.targetRaHash,
    );
    await expect(publishCatalogCopy).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('button', { name: saveName }));
    await expect(publishCatalogCopy).toHaveBeenCalledWith(catalogReview, ['nes']);
    await expect(await canvas.findByRole('heading', { name: 'Verified copy saved' })).toBeVisible();
  },
};

export const ReviewAndSaveAListedPatch: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroAchievements: {
        ...temporaryPlayClient.retroAchievements,
        read: async (copy) => ({
          identity:
            copy === preparedEntry.id
              ? {
                  ...compatible,
                  copyId: copy,
                  observation: { ...observation, fileSha256: preparedEntry.sha256 },
                }
              : compatible,
          ownership: { state: 'hash_unavailable' },
        }),
      },
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        patching: true,
      }),
      exportPreparedCopyReceipt: exportPatchReceipt,
      catalogPatchPreparation: {
        review: findCatalogPatch,
        save: publishCatalogCopy,
        open: openCatalogCopy,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    findCatalogPatch.mockClear();
    publishCatalogCopy.mockClear();
    openCatalogCopy.mockClear();
    exportPatchReceipt.mockClear();
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(
      await canvas.findByText('Prepare a listed patch', { selector: 'summary' }),
    );
    const page = await canvas.findByRole('spinbutton', { name: 'RetroAchievements game page ID' });
    await waitFor(() => expect(page).toHaveValue(catalogReview.pageGameId));
    const find = canvas.getByRole('button', { name: 'Find listed patch' });
    const save = () => canvas.getByRole('button', { name: 'Download patch and save copy' });
    const reviewHeading = () => canvas.getByRole('heading', { name: 'Review listed patch' });
    await userEvent.click(find);
    await waitFor(() => expect(reviewHeading()).toHaveFocus());
    await expect(await canvas.findByText(/^Supported Game Files ·/)).toBeVisible();
    await expect(findCatalogPatch).toHaveBeenCalledWith(
      copyId,
      catalogReview.sourceSha256,
      7,
      catalogReview.pageGameId,
    );
    await expect(publishCatalogCopy).not.toHaveBeenCalled();
    await expect(canvas.queryByRole('button', { name: 'Export receipt' })).not.toBeInTheDocument();

    publishCatalogCopy.mockResolvedValueOnce({ state: 'patch_reference_changed' });
    await userEvent.click(save());
    await expect(
      await canvas.findByText('The saved patch listing changed. Review the patch again.'),
    ).toBeVisible();
    await expect(save()).toHaveAttribute('aria-disabled', 'true');
    await expect(save()).toHaveFocus();

    await userEvent.click(find);
    await waitFor(() => expect(reviewHeading()).toHaveFocus());
    await expect(findCatalogPatch).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(save()).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(save());
    await expect(await canvas.findByRole('heading', { name: 'Verified copy saved' })).toHaveFocus();
    await expect(publishCatalogCopy).toHaveBeenLastCalledWith(catalogReview, ['nes']);
    await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes' })).toBeVisible();
    await expect(openCatalogCopy).not.toHaveBeenCalled();
    const exportReceipt = () => canvas.getByRole('button', { name: 'Export receipt' });
    let cancelExport: (() => void) | undefined;
    exportPatchReceipt.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          cancelExport = () => resolve(null);
        }),
    );
    await userEvent.click(exportReceipt());
    await expect(
      await canvas.findByRole('progressbar', { name: 'Exporting preparation receipt' }),
    ).toBeVisible();
    if (!cancelExport) throw new Error('Expected the receipt export chooser to open');
    cancelExport();
    await waitFor(() => expect(exportReceipt()).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.queryByText('Preparation receipt exported.')).not.toBeInTheDocument();
    await expect(exportReceipt()).toHaveFocus();
    await userEvent.click(exportReceipt());
    await expect(await canvas.findByText('Preparation receipt exported.')).toBeVisible();
    await expect(canvas.getByText(exportedPatchReceiptPath)).toBeVisible();
    await expect(exportPatchReceipt).toHaveBeenLastCalledWith(listedPatchResult.copy);
    const open = canvas.getByRole('button', { name: 'Open prepared copy' });
    openCatalogCopy.mockResolvedValueOnce({ state: 'output_changed' });
    await userEvent.click(open);
    await expect(
      await canvas.findByText(
        'The prepared file has changed. Check its location or prepare a new copy.',
      ),
    ).toBeVisible();
    await expect(open).toHaveFocus();
    await expect(canvas.getByRole('heading', { name: 'Orbit Runner.nes' })).toBeVisible();
    let completeOpen: (() => void) | undefined;
    openCatalogCopy.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          completeOpen = () => resolve({ state: 'opened', entry: preparedEntry });
        }),
    );
    await userEvent.keyboard('{Enter}');
    const copyPath = canvas.getByRole('button', { name: 'Copy file path' });
    copyPath.focus();
    await expect(copyPath).toHaveFocus();
    if (!completeOpen) throw new Error('Expected the prepared-copy request to start');
    completeOpen();
    await expect(
      await canvas.findByRole('heading', { name: preparedEntry.fileName }),
    ).toHaveFocus();
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(play);
    await confirmRetroArchLaunch(userEvent);
    await waitFor(() =>
      expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: preparedEntry.id,
          sourceSha256: preparedEntry.sha256,
          pageGameId: catalogReview.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'nes_famicom',
          expectedOwnerGameId: null,
        }),
      ),
    );
    await expect(open).not.toBeInTheDocument();
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
  },
};

const readPatchListing = fn<RetroAchievementsClient['read']>(async () => ({
  identity: compatible,
  ownership: { state: 'hash_unavailable' },
}));

export const RecheckTheSuggestedPatchListingBeforeSaving: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        patching: true,
      }),
      retroAchievements: { ...temporaryPlayClient.retroAchievements, read: readPatchListing },
      catalogPatchPreparation: {
        review: findCatalogPatch,
        save: publishCatalogCopy,
        open: openCatalogCopy,
      },
    },
  },
  beforeEach: () => {
    readPatchListing.mockReset();
    findCatalogPatch.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(
      await canvas.findByText('Prepare a listed patch', { selector: 'summary' }),
    );
    const page = await canvas.findByRole('spinbutton', { name: 'RetroAchievements game page ID' });
    await waitFor(() => expect(page).toHaveValue(catalogReview.pageGameId));
    const find = canvas.getByRole('button', { name: 'Find listed patch' });
    const changedListing = {
      ...compatible.listing,
      captureSha256: 'c'.repeat(64),
      title: 'Synthetic refreshed patch listing',
    };
    findCatalogPatch.mockResolvedValueOnce({
      ...catalogPatchReady,
      listing: changedListing,
      review: { ...catalogReview, listingCaptureSha256: changedListing.captureSha256 },
    });
    const reads = readPatchListing.mock.calls.length;
    await userEvent.click(find);
    await expect(
      await canvas.findByText('The verified listing changed. Find the patch again.'),
    ).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Download patch and save copy' }),
    ).not.toBeInTheDocument();
    await waitFor(() => expect(readPatchListing.mock.calls.length).toBeGreaterThan(reads));

    await waitFor(() => expect(find).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(find);
    await expect(await canvas.findByRole('heading', { name: 'Review listed patch' })).toBeVisible();
    const save = canvas.getByRole('button', { name: 'Download patch and save copy' });
    save.focus();
    const refreshFromWindow = () => {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
    };
    try {
      readPatchListing.mockResolvedValue({
        identity: { ...compatible, listing: changedListing },
        ownership: { state: 'hash_unavailable' },
      });
      refreshFromWindow();
      await expect(
        await canvas.findByText('The verified listing changed. Find the patch again.'),
      ).toBeVisible();
      await expect(await canvas.findByText(changedListing.title)).toBeVisible();
      await expect(save).not.toBeInTheDocument();
      await expect(find).toHaveFocus();
      await expect(page).toHaveValue(catalogReview.pageGameId);

      readPatchListing.mockResolvedValue({
        identity: compatible,
        ownership: { state: 'hash_unavailable' },
      });
      refreshFromWindow();
      await waitFor(() => expect(canvas.queryByText(changedListing.title)).not.toBeInTheDocument());
      await expect(
        canvas.queryByRole('button', { name: 'Download patch and save copy' }),
      ).not.toBeInTheDocument();
      await expect(find).toHaveFocus();

      readPatchListing.mockResolvedValue({
        identity: { copyId, observation, systemId: 7, state: 'unknown' },
        ownership: { state: 'unknown' },
      });
      refreshFromWindow();
      await waitFor(() => expect(page).toHaveValue(null));
      const override = catalogReview.pageGameId + 1;
      await userEvent.type(page, String(override));
      await expect(page).toHaveValue(override);
      readPatchListing.mockResolvedValue({
        identity: compatible,
        ownership: { state: 'hash_unavailable' },
      });
      refreshFromWindow();
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(page).toHaveValue(override);
      findCatalogPatch.mockResolvedValueOnce({ state: 'patch_not_listed' });
      await userEvent.click(find);
      await expect(
        await canvas.findByText('The saved catalog has no downloadable patch for this game page.'),
      ).toBeVisible();
      await expect(findCatalogPatch).toHaveBeenLastCalledWith(
        copyId,
        catalogReview.sourceSha256,
        7,
        override,
      );
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const gameBoyCopyId = 'sample-3';
const gameBoyObservation = { ...observation, fileSha256: '3'.repeat(64), raHash: 'f'.repeat(32) };
const gameBoyListing = {
  ...compatible,
  copyId: gameBoyCopyId,
  systemId: GAME_BOY_SYSTEM_ID,
  observation: gameBoyObservation,
  listing: { ...compatible.listing, title: 'Synthetic Pocket Circuit' },
} satisfies RaIdentity;
const gameBoyOwner = {
  gameId: 910000003,
  title: 'Synthetic Pocket Circuit base game',
  publishedAchievements: 3,
  achievementsModifiedAt: null,
  iconPath: null,
  sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=4&h=1&o=0&c=1',
  capturedAt: observedAt,
  captureSha256: 'b'.repeat(64),
  sourceKind: 'offline_capture',
} as const;
const gameBoyCheckpoint = {
  ...checkpoint,
  copyId: gameBoyCopyId,
  copySha256: gameBoyObservation.fileSha256,
  context: {
    ...checkpoint.context,
    systemId: GAME_BOY_SYSTEM_ID,
    pageGameId: gameBoyListing.listing.pageGameId,
    ownerGameId: gameBoyOwner.gameId,
    listingCaptureSha256: gameBoyListing.listing.captureSha256,
    raHash: gameBoyObservation.raHash,
    contentSha256: gameBoyObservation.fileSha256,
  },
};
let gameBoyChecked = false;
const readGameBoy = fn<RetroAchievementsClient['read']>(async (copyId, systemId) =>
  gameBoyChecked && copyId === gameBoyCopyId && systemId === GAME_BOY_SYSTEM_ID
    ? { identity: gameBoyListing, ownership: { state: 'matched', game: gameBoyOwner } }
    : {
        identity: { copyId, systemId, observation: null, state: 'unobserved' },
        ownership: { state: 'hash_unavailable' },
      },
);
const checkGameBoy = fn<RetroAchievementsClient['check']>(async (copyId, systemId) => {
  gameBoyChecked = copyId === gameBoyCopyId && systemId === GAME_BOY_SYSTEM_ID;
  return {
    probe: {
      copyId,
      systemId,
      result: gameBoyChecked
        ? { state: 'computed', ...gameBoyObservation }
        : { state: 'unsupported_system' },
    },
    identity: gameBoyChecked ? gameBoyListing : null,
  };
});

export const CheckTheGameBoyCartridge: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readActiveWindow: async () => 42,
        returnToWindow: async () => 'activated',
        readSaved: async (system) =>
          system === 'game_boy'
            ? {
                executable: 'C:\\Example\\retroarch.exe',
                core: 'C:\\Example\\gambatte_libretro.dll',
              }
            : null,
      },
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        patching: true,
      }),
      nesPatchPreparation: {
        choosePatch: async () => patchPath,
        review: reviewPatch,
        save: savePreparedCopy,
        open: openNesCopy,
      },
      catalogPatchPreparation: {
        review: findCatalogPatch,
        save: publishCatalogCopy,
        open: openCatalogCopy,
      },
      retroAchievements: {
        ...progressClient.retroAchievements,
        read: readGameBoy,
        check: checkGameBoy,
        readProgress: async () => null,
      },
    },
  },
  beforeEach: () => {
    gameBoyChecked = false;
    readGameBoy.mockClear();
    checkGameBoy.mockClear();
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    await expect(
      await canvas.findByText(
        'Check this Game Boy cartridge against saved RetroAchievements data.',
      ),
    ).toBeVisible();
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    const play = canvas.getByRole('button', { name: /^Play$/ });
    await expect(play).toHaveAttribute('aria-disabled', 'true');
    const check = canvas.getByRole('button', { name: 'Check file' });
    check.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic Pocket Circuit')).toBeVisible();
    await expect(await canvas.findByText('Indexed RetroAchievements game 910000003')).toBeVisible();
    await expect(check).toHaveFocus();
    await expect(readGameBoy).toHaveBeenLastCalledWith(gameBoyCopyId, GAME_BOY_SYSTEM_ID);
    await expect(checkGameBoy).toHaveBeenCalledTimes(1);
    await expect(checkGameBoy).toHaveBeenCalledWith(gameBoyCopyId, GAME_BOY_SYSTEM_ID);
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    await expect(canvas.queryByText('Prepare a patched NES copy')).not.toBeInTheDocument();
    await expect(canvas.getByText('Prepare a listed patch')).toBeVisible();
    let endSession = () => {};
    const liveSession = new Promise<Awaited<ReturnType<typeof temporaryPlay>>>((resolve) => {
      endSession = () => resolve({ state: 'interrupted' });
    });
    temporaryPlay.mockReturnValueOnce(liveSession);
    try {
      play.focus();
      await userEvent.keyboard('{Enter}');
      await confirmRetroArchLaunch(userEvent);
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          pageGameId: gameBoyListing.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'game_boy',
          expectedOwnerGameId: gameBoyOwner.gameId,
        }),
      );
      await expect(play).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(canvas.getByRole('link', { name: /^Home$/ }));
      await expect(await canvas.findByRole('link', { name: 'Return to session' })).toBeVisible();
      const progress = await canvas.findByText('Saved achievement progress', {
        selector: 'summary',
      });
      progress.focus();
      await expect(progress).toHaveFocus();
      endSession();
      await expect(
        await canvas.findByText('Play a checked game from Library to find it here.'),
      ).toBeVisible();
      await expect(canvas.getByRole('heading', { name: 'Home' })).toHaveFocus();
    } finally {
      endSession();
    }
  },
};

const readWindowsPlayOptions = fn(async () => null);
const readLinuxGameBoyCheckpoint = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']
>(async () => null);

const linuxGameBoyPlayClient = {
  ...temporaryPlayClient,
  readCapabilities: async () => ({
    ...(await temporaryPlayClient.readCapabilities()),
    retroarchSetupProfile: 'linux_x11',
    emulatorLaunch: false,
    retroarchGameBoyPlay: true,
  }),
  retroArchSetup: {
    ...temporaryPlayClient.retroArchSetup,
    readSaved: async () => ({
      executable: '/usr/bin/retroarch',
      core: '/usr/lib/gambatte_libretro.so',
    }),
    readActiveWindow: readWindowsPlayOptions,
    readCheckpoint: readLinuxGameBoyCheckpoint,
  },
  retroAchievements: {
    ...temporaryPlayClient.retroAchievements,
    read: readGameBoy,
    check: checkGameBoy,
  },
} satisfies ApplicationClient;

const linuxRecoveryPath = '/example/cache/retroarch-checkpoint-recovery/verified.state.auto';
const linuxRecoveryExportPath = '/example/Saves/recovered-checkpoint.state.auto';
const exportLinuxRecoveryCheckpoint = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['exportRecovery']
>(async () => ({
  output: linuxRecoveryExportPath,
  sha256: checkpoint.sha256,
  sizeBytes: checkpoint.sizeBytes,
  directorySyncError: null,
}));

export const ExportLinuxCheckpointForAMissingGameBoyCopy: Story = {
  args: {
    client: {
      ...linuxGameBoyPlayClient,
      readLibraryPage: async (request) => {
        const page = await linuxGameBoyPlayClient.readLibraryPage(request);
        return {
          ...page,
          entries: page.entries.map((entry) =>
            entry.id === gameBoyCopyId ? { ...entry, availability: 'missing' } : entry,
          ),
        };
      },
      retroArchSetup: {
        ...linuxGameBoyPlayClient.retroArchSetup,
        readRecovery: async (copyId, sourceSha256, kind) => ({
          files:
            copyId === gameBoyCopyId &&
            sourceSha256 === gameBoyObservation.fileSha256 &&
            kind === 'checkpoint'
              ? [
                  {
                    path: linuxRecoveryPath,
                    savedSha256: checkpoint.sha256,
                    sizeBytes: checkpoint.sizeBytes,
                  },
                ]
              : [],
          truncated: false,
          changed: 0,
          unreadable: 0,
        }),
        exportRecovery: exportLinuxRecoveryCheckpoint,
      },
    },
  },
  beforeEach: () => {
    exportLinuxRecoveryCheckpoint.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    await userEvent.click(await canvas.findByText('Checkpoint', { selector: 'summary' }));
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();
    await userEvent.click(
      await canvas.findByText('Checkpoint recovery files', { selector: 'summary' }),
    );
    const action = await canvas.findByRole('button', { name: 'Export recovery checkpoint' });
    await userEvent.click(action);
    await expect(exportLinuxRecoveryCheckpoint).toHaveBeenCalledWith(
      gameBoyCopyId,
      gameBoyObservation.fileSha256,
      'checkpoint',
      linuxRecoveryPath,
    );
    await expect(await canvas.findByText(`Exported to ${linuxRecoveryExportPath}.`)).toBeVisible();
    await expect(action).toHaveFocus();
  },
};

const verifiedGameBoyOutput = {
  ...preparedCopyResult.copy,
  copyId: gameBoyCopyId,
  systemId: GAME_BOY_SYSTEM_ID,
  sourceSha256: gameBoyObservation.fileSha256,
  output: '/example/Games/Handheld/Verified Pocket Circuit.gb',
  outputSha256: gameBoyObservation.fileSha256,
  outputBytes: 524_288,
  raHash: gameBoyObservation.raHash,
  listing: gameBoyListing.listing,
};
const saveGameBoyCopy = fn<VerifiedCopy['save']>(async () => ({
  state: 'prepared',
  copy: verifiedGameBoyOutput,
}));
const openGameBoyCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'output_changed' }));

export const SaveASeparateVerifiedGameBoyCopy: Story = {
  args: {
    client: {
      ...linuxGameBoyPlayClient,
      readCapabilities: async () => ({
        ...(await linuxGameBoyPlayClient.readCapabilities()),
        verifiedGameBoyCopy: true,
      }),
      verifiedGameBoyCopy: { save: saveGameBoyCopy, open: openGameBoyCopy },
    },
  },
  beforeEach: () => {
    gameBoyChecked = true;
    saveGameBoyCopy.mockClear();
    openGameBoyCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    await userEvent.click(
      await canvas.findByRole('button', { name: 'Save separate Game Boy copy' }),
    );
    await expect(await canvas.findByText(verifiedGameBoyOutput.output)).toBeVisible();
    await expect(saveGameBoyCopy).toHaveBeenCalledWith(
      gameBoyCopyId,
      gameBoyObservation.fileSha256,
      gameBoyListing.listing.pageGameId,
      gameBoyListing.listing.captureSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openGameBoyCopy).toHaveBeenCalledWith(verifiedGameBoyOutput);
    await expect(await canvas.findByText(/^The prepared file has changed/)).toBeVisible();
  },
};

const gameBoyColorCopyId = 'sample-1';
const gameBoyColorObservation = {
  ...observation,
  rawInput: true,
  fileSha256: '1'.repeat(64),
  raHash: 'd'.repeat(32),
};
const gameBoyColorIdentity = {
  state: 'listed_compatible',
  copyId: gameBoyColorCopyId,
  systemId: GAME_BOY_COLOR_SYSTEM_ID,
  observation: gameBoyColorObservation,
  listing: {
    ...gameBoyListing.listing,
    title: 'Synthetic Moonlit Meadow',
    pageGameId: 910000004,
    sourceUrl: 'https://retroachievements.org/game/910000004/hashes',
  },
} satisfies RaIdentity;
const checkGameBoyColor = fn<RetroAchievementsClient['check']>(async (copyId, systemId) => ({
  identity: gameBoyColorIdentity,
  probe: { copyId, systemId, result: { state: 'computed', ...gameBoyColorObservation } },
}));
const verifiedGameBoyColorOutput = {
  ...verifiedGameBoyOutput,
  copyId: gameBoyColorCopyId,
  systemId: GAME_BOY_COLOR_SYSTEM_ID,
  sourceSha256: gameBoyColorObservation.fileSha256,
  output: '/example/Games/Handheld/Verified Moonlit Meadow.gbc',
  outputSha256: gameBoyColorObservation.fileSha256,
  outputBytes: 1_048_576,
  raHash: gameBoyColorObservation.raHash,
  listing: gameBoyColorIdentity.listing,
};
const saveGameBoyColorCopy = fn<VerifiedCopy['save']>(async () => ({
  state: 'prepared',
  copy: verifiedGameBoyColorOutput,
}));
const openGameBoyColorCopy = fn<VerifiedCopy['open']>(async () => ({ state: 'listing_changed' }));

export const CheckAndSaveASeparateVerifiedGameBoyColorCopy: Story = {
  args: {
    client: {
      ...linuxGameBoyPlayClient,
      readCapabilities: async () => ({
        ...(await linuxGameBoyPlayClient.readCapabilities()),
        patching: true,
        verifiedGameBoyCopy: true,
      }),
      retroAchievements: {
        ...linuxGameBoyPlayClient.retroAchievements,
        check: checkGameBoyColor,
        read: async (copyId, systemId) => ({
          identity: checkGameBoyColor.mock.calls.length
            ? gameBoyColorIdentity
            : { copyId, systemId, observation: null, state: 'unobserved' },
          ownership: { state: 'hash_unavailable' },
        }),
      },
      verifiedGameBoyColorCopy: { save: saveGameBoyColorCopy, open: openGameBoyColorCopy },
    },
  },
  beforeEach: () => {
    checkGameBoyColor.mockClear();
    saveGameBoyColorCopy.mockClear();
    openGameBoyColorCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(checkGameBoyColor).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      GAME_BOY_COLOR_SYSTEM_ID,
    );
    await userEvent.click(
      await canvas.findByRole('button', { name: 'Save separate Game Boy Color copy' }),
    );
    await expect(await canvas.findByText(verifiedGameBoyColorOutput.output)).toBeVisible();
    await expect(saveGameBoyColorCopy).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      gameBoyColorIdentity.listing.pageGameId,
      gameBoyColorIdentity.listing.captureSha256,
    );
    await expect(canvas.queryByRole('button', { name: /^Play$/ })).not.toBeInTheDocument();
    await expect(canvas.queryByText('Prepare a patched NES copy')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openGameBoyColorCopy).toHaveBeenCalledWith(verifiedGameBoyColorOutput);
    await expect(await canvas.findByText(/^The saved listing changed/)).toBeVisible();
  },
};

const linuxGameBoyReceipt = {
  copyId: gameBoyCopyId,
  sourceSha256: gameBoyObservation.fileSha256,
  contentSha256: gameBoyObservation.fileSha256,
  pageGameId: gameBoyListing.listing.pageGameId,
  raHash: gameBoyObservation.raHash,
  listingCaptureSha256: 'd'.repeat(64),
  executable: '/usr/bin/retroarch',
  core: '/usr/lib/gambatte_libretro.so',
  exitCode: 0,
  exitSuccess: true,
  observation: {
    retroarchVersion: '1.20.0',
    contentLoadReported: true,
    differentContentLoadReported: false,
    coreInitializationReported: true,
    linuxX11DisplayServerReported: true,
    contentRunReported: true,
    logTruncated: false,
  },
};

export const LinuxGameBoyPlaysAndContinuesFromCheckpoint: Story = {
  args: { client: linuxGameBoyPlayClient },
  beforeEach: () => {
    gameBoyChecked = false;
    temporaryPlay.mockReset();
    readWindowsPlayOptions.mockClear();
    readLinuxGameBoyCheckpoint.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    const play = await canvas.findByRole('button', { name: 'Play' });
    await expect(play).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(canvas.getByRole('button', { name: 'Check file' }));
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.getByText(/Cartridge saves from this session are temporary/)).toBeVisible();
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    let finish = () => {};
    temporaryPlay.mockReturnValueOnce(
      new Promise((resolve) => {
        finish = () => resolve({ state: 'interrupted' });
      }),
    );
    try {
      await userEvent.click(play);
      await confirmRetroArchLaunch(userEvent);
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          pageGameId: gameBoyListing.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'game_boy',
          expectedOwnerGameId: gameBoyOwner.gameId,
        }),
      );
      await expect(
        await canvas.findByText('Close the RetroArch window when you finish playing.'),
      ).toBeVisible();
      await expect(play).toHaveAttribute('aria-disabled', 'true');
      await expect(readWindowsPlayOptions).not.toHaveBeenCalled();
    } finally {
      finish();
    }
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(canvas.getByText('Checkpoint', { selector: 'summary' }));
    await userEvent.click(
      canvas.getByRole('checkbox', { name: 'Keep a checkpoint to continue later' }),
    );
    const checkpointPlay = canvas.getByRole('button', { name: 'Play and keep a checkpoint' });
    temporaryPlay.mockImplementationOnce(async () => {
      readLinuxGameBoyCheckpoint.mockResolvedValue(gameBoyCheckpoint);
      return {
        state: 'process_exited',
        completed: true,
        receipt: {
          ...linuxGameBoyReceipt,
          session: 'record_checkpoint',
          checkpointCapture: { state: 'stored', snapshot: gameBoyCheckpoint },
        },
      };
    });
    await userEvent.click(checkpointPlay);
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: gameBoyOwner.gameId,
      }),
    );
    await expect(await canvas.findByText('Saved a checkpoint for this game.')).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(readLinuxGameBoyCheckpoint).toHaveBeenLastCalledWith(
      gameBoyCopyId,
      gameBoyObservation.fileSha256,
      gameBoyListing.listing.pageGameId,
      gameBoyObservation.raHash,
      'game_boy',
    );
    await userEvent.click(resume);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: gameBoyCheckpoint.id,
        system: 'game_boy',
        expectedOwnerGameId: gameBoyOwner.gameId,
      }),
    );
    const startFresh = canvas.getByRole('button', { name: 'Play from start' });
    await waitFor(() => expect(startFresh).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(startFresh);
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: gameBoyOwner.gameId,
      }),
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
  },
};

const linuxGameBoySave = {
  ...cartridgeSave,
  copyId: gameBoyCopyId,
  copySha256: gameBoyObservation.fileSha256,
};
const readLinuxGameBoySaveHistory = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readHistory']
>(async () => ({ snapshots: [linuxGameBoySave], nextBefore: null }));
const exportLinuxGameBoySave = fn<NonNullable<ApplicationClient['retroArchSetup']>['exportSave']>(
  async () => ({
    snapshotId: linuxGameBoySave.id,
    output: '/home/player/Pocket Circuit copy.srm',
    sha256: linuxGameBoySave.sha256,
    sizeBytes: linuxGameBoySave.sizeBytes,
    directorySyncError: null,
  }),
);
const compareLinuxGameBoySave = fn<NonNullable<ApplicationClient['retroArchSetup']>['compareSave']>(
  async () => ({
    source: '/home/player/another.srm',
    result: {
      snapshotId: linuxGameBoySave.id,
      sha256: linuxGameBoySave.sha256,
      sizeBytes: linuxGameBoySave.sizeBytes,
      bytesMatch: true,
    },
  }),
);

export const LinuxGameBoyOpensAndExportsACartridgeSave: Story = {
  args: {
    client: {
      ...linuxGameBoyPlayClient,
      retroArchSetup: {
        ...linuxGameBoyPlayClient.retroArchSetup,
        readHistory: readLinuxGameBoySaveHistory,
        exportSave: exportLinuxGameBoySave,
        compareSave: compareLinuxGameBoySave,
      },
    },
  },
  beforeEach: () => {
    gameBoyChecked = true;
    temporaryPlay.mockReset();
    readLinuxGameBoyCheckpoint.mockReset();
    readLinuxGameBoySaveHistory.mockClear();
    exportLinuxGameBoySave.mockClear();
    compareLinuxGameBoySave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    await userEvent.click(
      await canvas.findByRole('checkbox', { name: 'Keep a new cartridge save' }),
    );
    await expect(canvas.queryByText('Checkpoint', { selector: 'summary' })).not.toBeInTheDocument();
    const startWith = await canvas.findByRole('combobox', { name: 'Start with' });
    await waitFor(() =>
      expect(startWith.querySelector(`option[value="${linuxGameBoySave.id}"]`)).not.toBeNull(),
    );
    await userEvent.selectOptions(startWith, linuxGameBoySave.id);
    const compare = await canvas.findByRole('button', { name: 'Compare with a local save' });
    await userEvent.click(compare);
    await expect(
      await canvas.findByText('another.srm matches the selected save byte for byte.'),
    ).toBeVisible();
    await expect(compareLinuxGameBoySave).toHaveBeenCalledWith(
      gameBoyCopyId,
      gameBoyObservation.fileSha256,
      gameBoyListing.listing.pageGameId,
      gameBoyObservation.raHash,
      linuxGameBoySave.id,
    );
    await expect(temporaryPlay).not.toHaveBeenCalled();
    const resume = await canvas.findByRole('button', { name: 'Play from selected save' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    const retainedFile = '/tmp/raden-retroarch-fixture/cartridge.srm';
    temporaryPlay.mockResolvedValueOnce({
      state: 'process_exited',
      completed: true,
      receipt: {
        ...linuxGameBoyReceipt,
        session: 'record_local_save',
        inputSnapshotId: linuxGameBoySave.id,
        saveCapture: {
          state: 'failed',
          code: 'database_error',
          message: 'Fixture snapshot write failed',
          retainedFile,
        },
      },
    });
    await userEvent.click(resume);
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: linuxGameBoySave.id,
        system: 'game_boy',
        expectedOwnerGameId: gameBoyOwner.gameId,
      }),
    );
    await expect(
      await canvas.findByText(
        'Couldn’t store the save in the workspace. A recovery file was kept.',
      ),
    ).toBeVisible();
    await userEvent.click(canvas.getByText('Session details', { selector: 'summary' }));
    await expect(canvas.getByText('Cartridge save recovery file')).toBeVisible();
    await expect(canvas.getByText(retainedFile)).toBeVisible();
    const exportSave = canvas.getByRole('button', { name: 'Export selected save' });
    await waitFor(() => expect(exportSave).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(exportSave);
    await expect(exportLinuxGameBoySave).toHaveBeenLastCalledWith(
      gameBoyCopyId,
      gameBoyObservation.fileSha256,
      gameBoyListing.listing.pageGameId,
      gameBoyObservation.raHash,
      linuxGameBoySave.id,
      linuxGameBoySave.fileName,
    );
    await expect(
      await canvas.findByText('Saved to /home/player/Pocket Circuit copy.srm.'),
    ).toBeVisible();
  },
};

export const LinuxHomeContinuesTheVerifiedGameBoyCopy: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxGameBoyPlayClient,
      retroArchSetup: {
        ...linuxGameBoyPlayClient.retroArchSetup,
        readRecentPlay: async () => ({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          fileName: 'Pocket Circuit.gb',
          system: 'game_boy',
          pageGameId: gameBoyListing.listing.pageGameId,
          raHash: gameBoyObservation.raHash,
        }),
        readCheckpoint: async () => gameBoyCheckpoint,
      },
    },
  },
  beforeEach: () => {
    gameBoyChecked = true;
    temporaryPlay.mockReset();
    readWindowsPlayOptions.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Pocket Circuit.gb' })).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    let finish = () => {};
    temporaryPlay.mockReturnValueOnce(
      new Promise((resolve) => {
        finish = () => resolve({ state: 'interrupted' });
      }),
    );
    try {
      await userEvent.click(resume);
      await expect(temporaryPlay).toHaveBeenLastCalledWith(
        expect.objectContaining({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          pageGameId: gameBoyListing.listing.pageGameId,
          session: 'record_checkpoint',
          inputSnapshotId: checkpoint.id,
          system: 'game_boy',
          expectedOwnerGameId: gameBoyOwner.gameId,
        }),
      );
      await expect(
        await canvas.findByText('Close the RetroArch window when you finish playing.'),
      ).toBeVisible();
      await expect(resume).toHaveAttribute('aria-disabled', 'true');
      await expect(
        canvas.queryByRole('button', { name: 'Return to session' }),
      ).not.toBeInTheDocument();
      await expect(readWindowsPlayOptions).not.toHaveBeenCalled();
    } finally {
      finish();
    }
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Pocket Circuit.gb' })).toBeVisible();
  },
};

const readGameBoyCheckpoint = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']
>(async () => null);
let homeGameBoyOwnerId: number;

export const HomeStartsAndContinuesTheRecentGameBoyCopy: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...temporaryPlayClient,
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readCheckpoint: readGameBoyCheckpoint,
        readRecentPlay: async () => ({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          fileName: 'Pocket Circuit.gb',
          system: 'game_boy',
          pageGameId: gameBoyListing.listing.pageGameId,
          raHash: gameBoyObservation.raHash,
        }),
        readSaved: async (system) =>
          system === 'game_boy'
            ? {
                executable: 'C:\\Example\\retroarch.exe',
                core: 'C:\\Example\\gambatte_libretro.dll',
              }
            : null,
      },
      retroAchievements: {
        ...progressClient.retroAchievements,
        read: async (copyId, systemId) =>
          copyId === gameBoyCopyId && systemId === GAME_BOY_SYSTEM_ID
            ? {
                identity: gameBoyListing,
                ownership: {
                  state: 'matched',
                  game: { ...gameBoyOwner, gameId: homeGameBoyOwnerId },
                },
              }
            : {
                identity: { copyId, systemId, observation: null, state: 'unobserved' },
                ownership: { state: 'hash_unavailable' },
              },
        readProgress: async () => ({
          ...savedProgress,
          progress: {
            ...savedProgress.progress,
            gameId: homeGameBoyOwnerId,
            systemId: GAME_BOY_SYSTEM_ID,
            title: gameBoyOwner.title,
          },
        }),
      },
    },
  },
  beforeEach: () => {
    homeGameBoyOwnerId = gameBoyOwner.gameId;
    temporaryPlay.mockReset();
    readGameBoyCheckpoint.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Pocket Circuit.gb' })).toBeVisible();
    await expect(await canvas.findByText('Saved achievement progress')).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();
    const play = await canvas.findByRole('button', { name: /^Play$/ });
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    const newOwnerId = gameBoyOwner.gameId + 1;
    temporaryPlay.mockImplementationOnce(async () => {
      homeGameBoyOwnerId = newOwnerId;
      throw new ApplicationError({
        code: 'library_changed',
        message: 'The saved owner changed.',
      });
    });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: gameBoyOwner.gameId,
      }),
    );
    await waitFor(() =>
      expect(canvas.getByRole('link', { name: 'View achievements' })).toHaveAttribute(
        'href',
        `/game/${newOwnerId}`,
      ),
    );
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.queryByRole('link', { name: 'Check file in Library' })).toBeNull();
    temporaryPlay.mockResolvedValueOnce({
      state: 'process_exited',
      completed: true,
      receipt: { ...linuxGameBoyReceipt, session: 'temporary_play' },
    });
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyCopyId,
        sourceSha256: gameBoyObservation.fileSha256,
        pageGameId: gameBoyListing.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: newOwnerId,
      }),
    );
    await expect(play).toHaveFocus();

    readGameBoyCheckpoint.mockResolvedValue({
      ...gameBoyCheckpoint,
      context: { ...gameBoyCheckpoint.context, ownerGameId: newOwnerId },
    });
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      const resume = await canvas.findByRole('button', { name: 'Continue playing' });
      await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
      await expect(readGameBoyCheckpoint).toHaveBeenLastCalledWith(
        gameBoyCopyId,
        gameBoyObservation.fileSha256,
        gameBoyListing.listing.pageGameId,
        gameBoyObservation.raHash,
        'game_boy',
      );
      await expect(resume).toBe(play);
      await expect(resume).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(temporaryPlay).toHaveBeenLastCalledWith(
        expect.objectContaining({
          copyId: gameBoyCopyId,
          sourceSha256: gameBoyObservation.fileSha256,
          pageGameId: gameBoyListing.listing.pageGameId,
          session: 'record_checkpoint',
          inputSnapshotId: gameBoyCheckpoint.id,
          system: 'game_boy',
          expectedOwnerGameId: newOwnerId,
        }),
      );
      await expect(temporaryPlay).toHaveBeenCalledTimes(3);
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const readLinuxNesSaves = fn<NonNullable<ApplicationClient['retroArchSetup']>['readHistory']>(
  async () => ({ snapshots: [cartridgeSave], nextBefore: null }),
);
const readLinuxNesCheckpoint = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']
>(async () => null);

export const LinuxHomeContinuesFromAnExactNesCheckpoint: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxNesTemporaryPlayClient,
      retroArchSetup: {
        ...linuxNesTemporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
        readCheckpoint: readLinuxNesCheckpoint,
        play: checkpointPlay,
      },
    },
  },
  beforeEach: () => {
    readLinuxNesCheckpoint.mockReset();
    readLinuxNesCheckpoint.mockResolvedValueOnce(checkpoint);
    checkpointPlay.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await expect(readLinuxNesCheckpoint).toHaveBeenCalledWith(
      homeTarget.copyId,
      homeTarget.sourceSha256,
      homeTarget.pageGameId,
      homeTarget.raHash,
      'nes_famicom',
    );
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await expect(checkpointPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: homeTarget.copyId,
        sourceSha256: homeTarget.sourceSha256,
        pageGameId: homeTarget.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: checkpoint.id,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
  },
};

const linuxNesRecoveryPath = '/tmp/rabbitden-retroarch-saves/cartridge.srm';
const playLinuxNesSave = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(async () => ({
  state: 'process_exited',
  completed: true,
  receipt: {
    ...linuxGameBoyReceipt,
    copyId: homeTarget.copyId,
    sourceSha256: homeTarget.sourceSha256,
    contentSha256: homeTarget.sourceSha256,
    pageGameId: homeTarget.pageGameId,
    raHash: homeTarget.raHash,
    core: '/usr/lib/fceumm_libretro.so',
    session: 'record_local_save',
    inputSnapshotId: cartridgeSave.id,
    saveCapture: {
      state: 'failed',
      code: 'database_error',
      message: 'Fixture save could not be stored',
      retainedFile: linuxNesRecoveryPath,
    },
  },
}));

export const LinuxHomePlaysFromAnEarlierNesCartridgeSave: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxNesTemporaryPlayClient,
      retroArchSetup: {
        ...linuxNesTemporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => homeTarget,
        readHistory: readLinuxNesSaves,
        readCheckpoint: readLinuxNesCheckpoint,
        play: playLinuxNesSave,
      },
    },
  },
  beforeEach: () => {
    readLinuxNesSaves.mockClear();
    readLinuxNesCheckpoint.mockClear();
    playLinuxNesSave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const temporary = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(temporary).toBeVisible();
    await expect(readLinuxNesSaves).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }));
    const select = await canvas.findByRole('combobox', { name: 'Start with' });
    await waitFor(() =>
      expect(select.querySelector(`option[value="${cartridgeSave.id}"]`)).not.toBeNull(),
    );
    await expect(readLinuxNesSaves).toHaveBeenCalledWith(
      homeTarget.copyId,
      homeTarget.sourceSha256,
      homeTarget.pageGameId,
      homeTarget.raHash,
      null,
    );
    await userEvent.selectOptions(select, cartridgeSave.id);
    const resume = await canvas.findByRole('button', { name: 'Play from selected save' });
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(playLinuxNesSave).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: homeTarget.copyId,
        sourceSha256: homeTarget.sourceSha256,
        pageGameId: homeTarget.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: cartridgeSave.id,
        system: 'nes_famicom',
        expectedOwnerGameId: null,
      }),
    );
    await expect(
      await canvas.findByText(
        'Couldn’t store the save in the workspace. A recovery file was kept.',
      ),
    ).toBeVisible();
    await expect(resume).toHaveFocus();
    await userEvent.click(await canvas.findByText('Session details', { selector: 'summary' }));
    await expect(canvas.getByText('Cartridge save recovery file')).toBeVisible();
    await expect(canvas.getByText(linuxNesRecoveryPath)).toBeVisible();
    await expect(canvas.queryByText('Checkpoint', { selector: 'summary' })).not.toBeInTheDocument();
    await expect(readLinuxNesCheckpoint).toHaveBeenCalledWith(
      homeTarget.copyId,
      homeTarget.sourceSha256,
      homeTarget.pageGameId,
      homeTarget.raHash,
      'nes_famicom',
    );
  },
};

export const LinuxGamePlaysFromAnEarlierNesCartridgeSave: Story = {
  args: {
    initialEntry: '/library',
    client: {
      ...gamePageClient,
      readCapabilities: linuxNesTemporaryPlayClient.readCapabilities,
      retroArchSetup: {
        ...linuxNesTemporaryPlayClient.retroArchSetup,
        readRecentPlay: async () => null,
        readHistory: readLinuxNesSaves,
        readCheckpoint: readLinuxNesCheckpoint,
        play: playLinuxNesSave,
      },
    },
  },
  beforeEach: () => {
    resetProgressScenario();
    readLinuxNesSaves.mockClear();
    readLinuxNesCheckpoint.mockClear();
    playLinuxNesSave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: /^Orbit Runner\.nes/ }));
    await userEvent.click(await canvas.findByRole('link', { name: 'View achievements' }));
    await expect(
      await canvas.findByRole('heading', { name: indexedGame.title, level: 1 }),
    ).toBeVisible();
    const play = within(await canvas.findByRole('region', { name: 'Play setup' }));
    await expect(play.getByRole('button', { name: 'Play temporarily' })).toBeVisible();
    await userEvent.click(play.getByRole('checkbox', { name: 'Keep a new cartridge save' }));
    const select = await play.findByRole('combobox', { name: 'Start with' });
    await waitFor(() =>
      expect(select.querySelector(`option[value="${cartridgeSave.id}"]`)).not.toBeNull(),
    );
    await userEvent.selectOptions(select, cartridgeSave.id);
    const resume = play.getByRole('button', { name: 'Play from selected save' });
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await waitFor(() =>
      expect(playLinuxNesSave).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: homeTarget.copyId,
          sourceSha256: homeTarget.sourceSha256,
          pageGameId: homeTarget.pageGameId,
          session: 'record_local_save',
          inputSnapshotId: cartridgeSave.id,
          system: 'nes_famicom',
          expectedOwnerGameId: owningGameId,
        }),
      ),
    );
    await expect(resume).toHaveFocus();
    await expect(play.queryByText('Checkpoint', { selector: 'summary' })).not.toBeInTheDocument();
    await expect(readLinuxNesCheckpoint).toHaveBeenCalledWith(
      homeTarget.copyId,
      homeTarget.sourceSha256,
      homeTarget.pageGameId,
      homeTarget.raHash,
      'nes_famicom',
    );
  },
};

const gamePageIcon =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGMIWV36HwAFPwJ0Tt/fmAAAAABJRU5ErkJggg==';

type AdvisoryClient = NonNullable<ApplicationClient['raContentAdvisories']>;
const readSavedAdvisories = fn<AdvisoryClient['read']>(async (gameId, setId) =>
  setId === 71
    ? {
        backingGameId: gameId + 10,
        capturedAt: observedAt,
        pageSha256: '4'.repeat(64),
        advisories: [
          {
            kind: 'mature_content',
            gameId: gameId + 10,
            officialUrl: 'https://retroachievements.org/hub/7869',
          },
          {
            kind: 'photosensitive_epilepsy_warning',
            gameId,
            officialUrl: 'https://retroachievements.org/hub/25577',
          },
        ],
      }
    : null,
);
const readArtworkAdvisories = fn<AdvisoryClient['readArtwork']>(async (gameId) => [
  {
    sourceGameId: gameId,
    setId: 71,
    capturedAt: observedAt,
    pageSha256: '4'.repeat(64),
    notice: {
      kind: 'photosensitive_epilepsy_warning',
      gameId,
      officialUrl: 'https://retroachievements.org/hub/25577',
    },
  },
]);

export const GameShowsSavedContentAdvisoriesForTheViewedSet: Story = {
  args: {
    initialEntry: `/game/${owningGameId}?set=71`,
    client: {
      ...gamePageClient,
      cachedGamePageIconUrl: () => gamePageIcon,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      raContentAdvisories: {
        read: readSavedAdvisories,
        readArtwork: readArtworkAdvisories,
      },
    },
  },
  beforeEach: () => {
    readSavedAdvisories.mockReset();
    readArtworkAdvisories.mockReset();
    readArtworkAdvisories.mockRejectedValueOnce(new Error('The artwork advisory read failed.'));
  },
  play: async ({ canvas, userEvent }) => {
    const title = await canvas.findByRole('heading', { level: 1, name: indexedGame.title });
    const artwork = () => title.closest('.ra-game-title')?.querySelector('.cached-game-icon img');
    const notices = () => within(canvas.getByRole('region', { name: 'Content advisories' }));
    await expect(
      await canvas.findByText(`Mature Content · Game ${owningGameId + 10}`),
    ).toBeVisible();
    await expect(
      notices().getByText(`Photosensitive Epilepsy Warning · Game ${owningGameId}`),
    ).toBeVisible();
    await expect(notices().getByText(/Set 71 · Backing game/)).toBeVisible();
    await expect(
      notices().getByText(`https://retroachievements.org/game/${owningGameId}?set=71`),
    ).toBeVisible();
    await expect(readSavedAdvisories).toHaveBeenLastCalledWith(owningGameId, 71);
    await expect(artwork()).toBeNull();
    const reveal = canvas.getByRole('button', { name: 'Reveal artwork' });
    reveal.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(artwork()).toBeVisible());
    await expect(reveal).toHaveFocus();
    await expect(reveal).toHaveAttribute('aria-expanded', 'true');
    await userEvent.keyboard('{Enter}');
    await expect(artwork()).toBeNull();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(artwork()).toBeVisible());

    readSavedAdvisories.mockRejectedValueOnce(new Error('The local advisory read failed.'));
    const viewSet = canvas.getByRole('combobox', { name: 'View set' });
    await userEvent.selectOptions(viewSet, '');
    await expect(await canvas.findByText(/The local advisory read failed/)).toBeVisible();
    const retry = await canvas.findByRole('button', { name: 'Retry advisories' });
    await expect(notices().queryByText(/Mature Content/)).not.toBeInTheDocument();
    await expect(artwork()).toBeNull();
    await expect(canvas.getByRole('button', { name: 'Reveal artwork' })).toBeVisible();
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(retry).not.toBeInTheDocument());
    await expect(notices().getByRole('heading')).toHaveFocus();
    await expect(notices().getByText('Saved advisory information is unavailable.')).toBeVisible();
    await expect(
      notices().getByText(`https://retroachievements.org/game/${owningGameId}?set=70`),
    ).toBeVisible();
    await expect(readSavedAdvisories).toHaveBeenLastCalledWith(owningGameId, 70);
    await expect(notices().getByText('Saved advisories for this game’s artwork')).toBeVisible();
    await expect(
      notices().getByText(`Photosensitive Epilepsy Warning · Game ${owningGameId} · Set 71 ·`, {
        exact: false,
      }),
    ).toBeVisible();
    await expect(artwork()).toBeNull();
    await userEvent.click(canvas.getByRole('button', { name: 'Reveal artwork' }));
    await waitFor(() => expect(artwork()).toBeVisible());

    await userEvent.selectOptions(viewSet, '71');
    await expect(await canvas.findByRole('button', { name: 'Reveal artwork' })).toBeVisible();
    await expect(artwork()).toBeNull();
  },
};

const secondArtworkGame = owningGameId + 1;
const artworkHistory = () =>
  createMemoryHistory({
    initialEntries: [`/game/${secondArtworkGame}`, `/game/${owningGameId}`],
    initialIndex: 1,
  });
let selectedArtworkHistory = artworkHistory();

export const GamePageKeepsTheArtworkSlotWhenTheNextGameHasNoIcon: Story = {
  args: {
    client: {
      ...gamePageClient,
      cachedGamePageIconUrl: (gameId) =>
        gameId === owningGameId ? gamePageIcon : 'data:image/png;base64,invalid',
      raContentAdvisories: { read: async () => null, readArtwork: async () => [] },
      retroAchievements: {
        ...gamePageClient.retroAchievements,
        readSavedGame: async (gameId) => ({
          gameId,
          title: gameId === owningGameId ? indexedGame.title : 'Game without an icon',
          sourceUrl: `https://retroachievements.org/game/${gameId}`,
          capturedAt: dateSource.fetchedAt,
          captureSha256: dateSource.responseSha256,
          source: { kind: 'saved_library_page' },
        }),
        readProgress: async () => null,
      },
    },
  },
  render: (args) => <ApplicationScenario {...args} history={selectedArtworkHistory} />,
  beforeEach: () => {
    selectedArtworkHistory = artworkHistory();
  },
  play: async ({ canvas }) => {
    const artwork = (heading: HTMLElement) =>
      heading.closest('.ra-game-title')?.querySelector('.cached-game-icon');
    const heading = await canvas.findByRole('heading', { name: indexedGame.title, level: 1 });
    await waitFor(() => expect(artwork(heading)).toHaveAttribute('data-loaded', 'true'));
    await expect(artwork(heading)?.querySelector('img')).toHaveAttribute('alt', '');
    await expect(artwork(heading)?.getBoundingClientRect().width).toBe(32);
    selectedArtworkHistory.back();
    const fallback = await canvas.findByRole('heading', { name: 'Game without an icon', level: 1 });
    await waitFor(() => expect(artwork(fallback)?.querySelector('img')).toBeNull());
    await expect(artwork(fallback)?.getBoundingClientRect().width).toBe(32);
  },
};

const readGameBoyColorRecovery = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readRecovery']
>(async () => ({ files: [], truncated: false, changed: 0, unreadable: 0 }));

const linuxGameBoyColorPlayClient = {
  ...linuxGameBoyPlayClient,
  readCapabilities: async () => ({
    ...(await linuxGameBoyPlayClient.readCapabilities()),
    retroarchGameBoyColorTemporaryPlay: true,
  }),
  retroAchievements: {
    ...linuxGameBoyPlayClient.retroAchievements,
    check: checkGameBoyColor,
    read: async (copyId, systemId) => ({
      identity: checkGameBoyColor.mock.calls.length
        ? gameBoyColorIdentity
        : { copyId, systemId, observation: null, state: 'unobserved' },
      ownership: { state: 'hash_unavailable' },
    }),
  },
  retroArchSetup: {
    ...linuxGameBoyPlayClient.retroArchSetup,
    readRecovery: readGameBoyColorRecovery,
    play: temporaryPlay,
  },
} satisfies ApplicationClient;

const colorCheckpointRecoveryFile = {
  path: '/tmp/RAbbitDen/recovery/retroarch-save-color.state.auto',
  sizeBytes: 59440,
  savedSha256: '9'.repeat(64),
};
const colorCheckpointExportPath = '/home/player/recovered Moonlit Meadow.state.auto';
const readColorCheckpointRecovery = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readRecovery']
>(async (id, sha256, kind) => ({
  files:
    id === gameBoyColorCopyId &&
    sha256 === gameBoyColorObservation.fileSha256 &&
    kind === 'checkpoint'
      ? [colorCheckpointRecoveryFile]
      : [],
  truncated: false,
  changed: 0,
  unreadable: 0,
}));
const exportColorCheckpointRecovery = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['exportRecovery']
>(async () => ({
  output: colorCheckpointExportPath,
  sizeBytes: colorCheckpointRecoveryFile.sizeBytes,
  sha256: colorCheckpointRecoveryFile.savedSha256,
  directorySyncError: null,
}));

export const LinuxGameBoyColorExportsACheckpointForAMissingCopy: Story = {
  args: {
    client: {
      ...linuxGameBoyColorPlayClient,
      readLibraryPage: async (request) => {
        const page = await linuxGameBoyColorPlayClient.readLibraryPage(request);
        return {
          ...page,
          entries: page.entries.map((entry) =>
            entry.id === gameBoyColorCopyId ? { ...entry, availability: 'missing' } : entry,
          ),
        };
      },
      retroArchSetup: {
        ...linuxGameBoyColorPlayClient.retroArchSetup,
        readRecovery: readColorCheckpointRecovery,
        exportRecovery: exportColorCheckpointRecovery,
      },
    },
  },
  beforeEach: () => {
    checkGameBoyColor.mockClear();
    temporaryPlay.mockClear();
    readColorCheckpointRecovery.mockClear();
    exportColorCheckpointRecovery.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(canvas.getByText('Missing from folder')).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Play temporarily' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(canvas.getByText('Checkpoint', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByText('Checkpoint recovery files', { selector: 'summary' }),
    );
    const exportFile = canvas.getByRole('button', { name: 'Export recovery checkpoint' });
    await expect(exportFile).toHaveAccessibleDescription(colorCheckpointRecoveryFile.path);
    await expect(readColorCheckpointRecovery).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      'checkpoint',
    );
    exportFile.focus();
    await userEvent.keyboard('{Enter}');
    await expect(exportColorCheckpointRecovery).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      'checkpoint',
      colorCheckpointRecoveryFile.path,
    );
    await expect(
      await canvas.findByText(`Exported to ${colorCheckpointExportPath}.`),
    ).toBeVisible();
    await expect(exportFile).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();
    await expect(temporaryPlay).not.toHaveBeenCalled();
  },
};

export const LinuxGameBoyColorTemporaryPlay: Story = {
  args: { client: linuxGameBoyColorPlayClient },
  beforeEach: () => {
    checkGameBoyColor.mockClear();
    temporaryPlay.mockClear();
    readGameBoyColorRecovery.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(play).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(checkGameBoyColor).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      GAME_BOY_COLOR_SYSTEM_ID,
    );
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    await expect(readGameBoyColorRecovery).not.toHaveBeenCalled();
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await expect(
      await canvas.findByText(
        'The public listing could not be confirmed. Check the file again before playing.',
      ),
    ).toBeVisible();
    await expect(readGameBoyColorRecovery).not.toHaveBeenCalled();
  },
};

const colorSnapshot = {
  ...cartridgeSave,
  copyId: gameBoyColorCopyId,
  copySha256: gameBoyColorObservation.fileSha256,
};
const readColorSaves = fn<NonNullable<ApplicationClient['retroArchSetup']>['readHistory']>(
  async () => ({ snapshots: [colorSnapshot], nextBefore: null }),
);
const resumeColorSave = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(async () => ({
  state: 'interrupted',
}));

export const LinuxGameBoyColorResumesASelectedCartridgeSave: Story = {
  args: {
    client: {
      ...linuxGameBoyColorPlayClient,
      retroArchSetup: {
        ...linuxGameBoyColorPlayClient.retroArchSetup,
        readHistory: readColorSaves,
        play: resumeColorSave,
      },
    },
  },
  beforeEach: () => {
    checkGameBoyColor.mockClear();
    readColorSaves.mockClear();
    resumeColorSave.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    const keep = await canvas.findByRole('checkbox', { name: 'Keep a new cartridge save' });
    await expect(keep).not.toBeChecked();
    await expect(readColorSaves).not.toHaveBeenCalled();
    await userEvent.click(keep);
    await expect(canvas.getByRole('button', { name: 'Play and keep a save' })).toBeVisible();
    await expect(canvas.queryByText('Checkpoint', { selector: 'summary' })).not.toBeInTheDocument();
    await waitFor(() =>
      expect(readColorSaves).toHaveBeenCalledWith(
        gameBoyColorCopyId,
        gameBoyColorObservation.fileSha256,
        gameBoyColorIdentity.listing.pageGameId,
        gameBoyColorObservation.raHash,
        null,
      ),
    );
    const choice = await canvas.findByRole('combobox', { name: 'Start with' });
    await userEvent.selectOptions(choice, colorSnapshot.id);
    const play = canvas.getByRole('button', { name: 'Play from selected save' });
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(resumeColorSave).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: colorSnapshot.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveFocus();
  },
};

const colorCheckpoint = {
  ...checkpoint,
  copyId: gameBoyColorCopyId,
  copySha256: gameBoyColorObservation.fileSha256,
};
const readColorCheckpoint = fn<NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']>(
  async () => null,
);
const playColorCheckpoint = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(
  async ({ session, inputSnapshotId }) => {
    readColorCheckpoint.mockResolvedValue(colorCheckpoint);
    return {
      state: 'process_exited',
      completed: true,
      receipt: {
        ...linuxGameBoyReceipt,
        session,
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        contentSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        raHash: gameBoyColorObservation.raHash,
        listingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
        ...(inputSnapshotId === null ? {} : { inputSnapshotId, checkpointLoadConfirmed: true }),
        checkpointCapture: { state: 'stored', snapshot: colorCheckpoint },
      },
    };
  },
);

const homeColorTarget = {
  copyId: gameBoyColorCopyId,
  sourceSha256: gameBoyColorObservation.fileSha256,
  fileName: 'Pocket Circuit.gbc',
  system: 'game_boy',
  listingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
  pageGameId: gameBoyColorIdentity.listing.pageGameId,
  raHash: gameBoyColorObservation.raHash,
} as const;
const refreshedColorTarget = { ...homeColorTarget, listingCaptureSha256: 'e'.repeat(64) };
const readRecentColor = fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecentPlay']>();

export const LinuxHomeContinuesTheVerifiedGameBoyColorCopy: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxGameBoyColorPlayClient,
      retroArchSetup: {
        ...linuxGameBoyColorPlayClient.retroArchSetup,
        readRecentPlay: readRecentColor,
        readCheckpoint: async () => colorCheckpoint,
      },
    },
  },
  beforeEach: () => {
    temporaryPlay.mockReset();
    temporaryPlay.mockResolvedValue({ state: 'interrupted' });
    readRecentColor.mockReset();
    readRecentColor.mockResolvedValue(homeColorTarget);
    readWindowsPlayOptions.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Pocket Circuit.gbc' })).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    temporaryPlay.mockImplementationOnce(async () => {
      readRecentColor.mockResolvedValue(refreshedColorTarget);
      return { state: 'listing_unverified' };
    });
    await userEvent.click(resume);
    await expect(temporaryPlay).toHaveBeenCalledTimes(1);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: colorCheckpoint.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await waitFor(() => expect(resume).not.toBeInTheDocument());
    await expect(canvas.getByRole('heading', { name: 'Home' })).toHaveFocus();
    const refreshed = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(refreshed).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(refreshed);
    await expect(temporaryPlay).toHaveBeenCalledTimes(2);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: colorCheckpoint.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: refreshedColorTarget.listingCaptureSha256,
      }),
    );
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(readWindowsPlayOptions).not.toHaveBeenCalled();
    await expect(refreshed).toHaveFocus();
  },
};

export const WindowsHomeContinuesTheVerifiedGameBoyColorCopy: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...linuxGameBoyColorPlayClient,
      readCapabilities: async () => ({
        ...(await linuxGameBoyColorPlayClient.readCapabilities()),
        emulatorLaunch: true,
      }),
      retroArchSetup: {
        ...linuxGameBoyColorPlayClient.retroArchSetup,
        readRecentPlay: async () => homeColorTarget,
        readCheckpoint: async () => colorCheckpoint,
      },
    },
  },
  beforeEach: () => {
    temporaryPlay.mockReset();
    temporaryPlay.mockResolvedValue({ state: 'interrupted' });
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Pocket Circuit.gbc' })).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await expect(temporaryPlay).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: homeColorTarget.copyId,
        sourceSha256: homeColorTarget.sourceSha256,
        pageGameId: homeColorTarget.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: colorCheckpoint.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: homeColorTarget.listingCaptureSha256,
      }),
    );
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(resume).toHaveFocus();
  },
};

export const LinuxHomeKeepsTheChosenGameBoyColorSession: Story = {
  args: { initialEntry: '/home' },
  loaders: [
    async () => {
      const base = homeGameChoiceFixture();
      const chosen = { ...base.chosenGame, systemId: GAME_BOY_COLOR_SYSTEM_ID };
      const client = {
        ...base.client,
        readCapabilities: linuxGameBoyColorPlayClient.readCapabilities,
        homeGameChoice: { ...base.client.homeGameChoice, read: async () => chosen },
        retroAchievements: {
          ...base.client.retroAchievements,
          read: async (copyId, systemId) =>
            copyId === gameBoyColorCopyId && systemId === GAME_BOY_COLOR_SYSTEM_ID
              ? {
                  identity: gameBoyColorIdentity,
                  ownership: { state: 'matched', game: indexedGame },
                }
              : base.client.retroAchievements.read(copyId, systemId),
        },
        retroArchSetup: {
          ...linuxGameBoyColorPlayClient.retroArchSetup,
          readRecentPlay: async () => base.recent,
          readGamePlayTargets: async (gameId) =>
            gameId === chosen.gameId ? [homeColorTarget] : [],
          readCheckpoint: async () => colorCheckpoint,
        },
      } satisfies ApplicationClient;
      return { client };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  beforeEach: () => {
    temporaryPlay.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText(homeColorTarget.fileName)).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Continue playing' })).toBeEnabled();
    await expect(canvas.queryByText('Recently played.nes')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('link', { name: 'View game' }));
    await expect(
      await canvas.findByRole('heading', { level: 1, name: indexedGame.title }),
    ).toBeVisible();
    const playSetup = within(await canvas.findByRole('region', { name: 'Play setup' }));
    let finish = () => {};
    temporaryPlay.mockReturnValueOnce(
      new Promise((resolve) => {
        finish = () => resolve({ state: 'interrupted' });
      }),
    );
    try {
      const resume = await playSetup.findByRole('button', { name: 'Continue playing' });
      await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
      await userEvent.click(resume);
      await waitFor(() =>
        expect(temporaryPlay).toHaveBeenLastCalledWith(
          expect.objectContaining({
            copyId: gameBoyColorCopyId,
            sourceSha256: gameBoyColorObservation.fileSha256,
            pageGameId: gameBoyColorIdentity.listing.pageGameId,
            session: 'record_checkpoint',
            inputSnapshotId: colorCheckpoint.id,
            system: 'game_boy',
            expectedOwnerGameId: owningGameId,
            rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
          }),
        ),
      );
      await userEvent.click(canvas.getByRole('link', { name: 'Home' }));
      await expect(
        await canvas.findByText('Close the RetroArch window when you finish playing.'),
      ).toBeVisible();
      await expect(canvas.getByRole('button', { name: 'Continue playing' })).toHaveAttribute(
        'aria-disabled',
        'true',
      );
    } finally {
      finish();
    }
    await waitFor(() => expect(canvas.getByText('RetroArch play was interrupted.')).toBeVisible());
  },
};

export const LinuxGameBoyColorCapturesAndResumesACheckpoint: Story = {
  args: {
    client: {
      ...linuxGameBoyColorPlayClient,
      retroArchSetup: {
        ...linuxGameBoyColorPlayClient.retroArchSetup,
        readCheckpoint: readColorCheckpoint,
        play: playColorCheckpoint,
      },
    },
  },
  beforeEach: () => {
    checkGameBoyColor.mockClear();
    readColorCheckpoint.mockReset();
    playColorCheckpoint.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    const checkpoints = await canvas.findByText('Checkpoint', { selector: 'summary' });
    await userEvent.click(checkpoints);
    await expect(
      canvas.queryByRole('checkbox', { name: 'Keep a checkpoint to continue later' }),
    ).not.toBeInTheDocument();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await userEvent.click(
      canvas.getByRole('checkbox', { name: 'Keep a checkpoint to continue later' }),
    );
    await expect(readColorCheckpoint).toHaveBeenLastCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      gameBoyColorIdentity.listing.pageGameId,
      gameBoyColorObservation.raHash,
      'game_boy',
      true,
    );
    const capture = canvas.getByRole('button', { name: 'Play and keep a checkpoint' });
    await waitFor(() => expect(capture).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(capture);
    await confirmRetroArchLaunch(userEvent);
    await expect(playColorCheckpoint).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: null,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await expect(await canvas.findByText('Saved a checkpoint for this game.')).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(resume);
    await expect(playColorCheckpoint).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: colorCheckpoint.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await expect(canvas.getByRole('button', { name: 'Play from start' })).toBeVisible();
    await userEvent.click(canvas.getByText('Session details', { selector: 'summary' }));
    await expect(await canvas.findByText('Confirmed by RetroArch')).toBeVisible();

    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    resume.focus();
    readColorCheckpoint.mockRejectedValue(
      new ApplicationError({ code: 'database_error', message: 'Checkpoint read failed.' }),
    );
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByRole('button', { name: 'Review checkpoint' })).toBe(resume);
      await expect(resume).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toHaveFocus();
      await expect(playColorCheckpoint).toHaveBeenCalledTimes(2);
      await expect(canvas.getByRole('button', { name: 'Play from start' })).toBeVisible();

      readColorCheckpoint.mockResolvedValue(colorCheckpoint);
      await userEvent.click(canvas.getByRole('button', { name: 'Retry checkpoint' }));
      await expect(await canvas.findByRole('button', { name: 'Continue playing' })).toBe(resume);
      await expect(playColorCheckpoint).toHaveBeenCalledTimes(2);
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

export const WindowsGameBoyColorReturnsToItsWindowAndReopensTheSelectedSave: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        retroarchGameBoyColorTemporaryPlay: true,
      }),
      retroAchievements: {
        ...temporaryPlayClient.retroAchievements,
        check: checkGameBoyColor,
        read: async (copyId, systemId) => ({
          identity: checkGameBoyColor.mock.calls.length
            ? gameBoyColorIdentity
            : { copyId, systemId, observation: null, state: 'unobserved' },
          ownership: { state: 'hash_unavailable' },
        }),
      },
      retroArchSetup: {
        ...temporaryPlayClient.retroArchSetup,
        readActiveWindow,
        returnToWindow,
        readHistory: readColorSaves,
      },
    },
  },
  beforeEach: () => {
    windowOpen = false;
    checkGameBoyColor.mockClear();
    temporaryPlay.mockClear();
    readActiveWindow.mockClear();
    returnToWindow.mockClear();
    readColorSaves.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    const play = await canvas.findByRole('button', { name: 'Play temporarily' });
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    const keep = canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' });
    await expect(keep).not.toBeChecked();
    await expect(readColorSaves).not.toHaveBeenCalled();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    await expect(
      canvas.getByText(/Cartridge saves from this session are temporary\./),
    ).toBeVisible();
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () => resolve({ state: 'interrupted' });
        }),
    );
    play.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    try {
      const active = await canvas.findByRole('button', { name: 'Return to session' });
      await expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: gameBoyColorCopyId,
          sourceSha256: gameBoyColorObservation.fileSha256,
          pageGameId: gameBoyColorIdentity.listing.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'game_boy',
          expectedOwnerGameId: null,
          rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
        }),
      );
      await expect(readActiveWindow).toHaveBeenCalledWith(
        gameBoyColorCopyId,
        gameBoyColorObservation.fileSha256,
        gameBoyColorIdentity.listing.pageGameId,
      );
      await expect(active).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(returnToWindow).toHaveBeenCalledWith(
        gameBoyColorCopyId,
        gameBoyColorObservation.fileSha256,
        gameBoyColorIdentity.listing.pageGameId,
        windowSessionId,
      );
    } finally {
      windowOpen = false;
      finish?.();
    }
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveAccessibleName('Play temporarily');
    await userEvent.click(keep);
    const choice = await canvas.findByRole('combobox', { name: 'Start with' });
    await userEvent.selectOptions(choice, colorSnapshot.id);
    const resume = canvas.getByRole('button', { name: 'Play from selected save' });
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(temporaryPlay).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: gameBoyColorCopyId,
        sourceSha256: gameBoyColorObservation.fileSha256,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        session: 'record_local_save',
        inputSnapshotId: colorSnapshot.id,
        system: 'game_boy',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      }),
    );
    await expect(canvas.queryByText('Checkpoint', { selector: 'summary' })).not.toBeInTheDocument();
  },
};

export const WindowsGameBoyColorExportsARetainedSaveForAMissingCopy: Story = {
  args: {
    client: {
      ...temporaryPlayClient,
      readCapabilities: async () => ({
        ...(await temporaryPlayClient.readCapabilities()),
        retroarchGameBoyColorTemporaryPlay: true,
      }),
      readLibraryPage: async (request) => {
        const page = await temporaryPlayClient.readLibraryPage(request);
        return {
          ...page,
          entries: page.entries.map((entry) =>
            entry.id === gameBoyColorCopyId ? { ...entry, availability: 'missing' } : entry,
          ),
        };
      },
    },
  },
  beforeEach: () => {
    readRecovery.mockReset();
    exportRecovery.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(canvas.getByText('Missing from folder')).toBeVisible();
    await userEvent.click(await canvas.findByText('Save recovery files', { selector: 'summary' }));
    const action = canvas.getByRole('button', { name: 'Export recovery save' });
    await expect(action).toHaveAccessibleDescription(recoveryPath);
    await expect(readRecovery).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      'cartridge_save',
    );
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(exportRecovery).toHaveBeenCalledWith(
      gameBoyColorCopyId,
      gameBoyColorObservation.fileSha256,
      'cartridge_save',
      recoveryPath,
    );
    await expect(await canvas.findByText(`Exported to ${recoveredSavePath}.`)).toBeVisible();
    await expect(action).toHaveFocus();
  },
};

export const GameBoyColorTemporaryPlayFromTheOwningGame: Story = {
  loaders: [
    async () => {
      const otherGameId = owningGameId + 1;
      const history = createMemoryHistory({ initialEntries: [`/game/${owningGameId}`] });
      const target = {
        copyId: gameBoyColorCopyId,
        fileName: 'Moonlit Meadow.gbc',
        sourceSha256: gameBoyColorObservation.fileSha256,
        raHash: gameBoyColorObservation.raHash,
        pageGameId: gameBoyColorIdentity.listing.pageGameId,
        system: 'game_boy',
        listingCaptureSha256: gameBoyColorIdentity.listing.captureSha256,
      } as const;
      const client = {
        ...directGamePlayClient,
        readCapabilities: async () => ({
          ...(await gamePageClient.readCapabilities()),
          retroarchGameBoyColorTemporaryPlay: true,
        }),
        retroAchievements: {
          ...gamePageClient.retroAchievements,
          read: async (copyId, systemId) =>
            systemId === GAME_BOY_COLOR_SYSTEM_ID
              ? {
                  identity: gameBoyColorIdentity,
                  ownership: { state: 'matched', game: indexedGame },
                }
              : {
                  identity: { copyId, systemId, observation: null, state: 'unobserved' },
                  ownership: { state: 'hash_unavailable' },
                },
          readSavedGame: async (gameId) => ({
            gameId,
            title: gameId === owningGameId ? 'Moonlit Meadow' : 'A different game',
            sourceUrl: `https://retroachievements.org/game/${gameId}`,
            capturedAt: dateSource.fetchedAt,
            captureSha256: dateSource.responseSha256,
            source: { kind: 'saved_library_page' },
          }),
        },
        retroArchSetup: {
          ...directGamePlayClient.retroArchSetup,
          readGamePlayTargets: async (gameId) => (gameId === owningGameId ? [target] : []),
          readActiveWindow,
          play: temporaryPlay,
        },
      } satisfies ApplicationClient;
      return { fixture: { client, history, target, otherGameId } };
    },
  ],
  render: (args, { loaded }) => {
    const { client, history } = loaded.fixture as {
      client: ApplicationClient;
      history: ReturnType<typeof createMemoryHistory>;
    };
    return <ApplicationScenario {...args} client={client} history={history} />;
  },
  beforeEach: () => {
    windowOpen = false;
    temporaryPlay.mockClear();
  },
  play: async ({ canvas, userEvent, loaded }) => {
    const { history, target, otherGameId } = loaded.fixture as {
      history: ReturnType<typeof createMemoryHistory>;
      target: typeof homeTarget & { listingCaptureSha256: string };
      otherGameId: number;
    };
    let finish: (() => void) | undefined;
    temporaryPlay.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          windowOpen = true;
          finish = () => resolve({ state: 'interrupted' });
        }),
    );
    await expect(await canvas.findByText(target.fileName)).toBeVisible();
    await expect(
      canvas.getByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeChecked();
    await expect(canvas.getByText('Checkpoint', { selector: 'summary' })).toBeVisible();
    const action = await canvas.findByRole('button', { name: 'Play temporarily' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    try {
      await expect(await canvas.findByRole('button', { name: 'Return to session' })).toBeVisible();
      await expect(temporaryPlay).toHaveBeenCalledTimes(1);
      await expect(temporaryPlay).toHaveBeenCalledWith(
        expect.objectContaining({
          copyId: target.copyId,
          sourceSha256: target.sourceSha256,
          pageGameId: target.pageGameId,
          session: 'temporary_play',
          inputSnapshotId: null,
          system: 'game_boy',
          expectedOwnerGameId: owningGameId,
          rawListingCaptureSha256: target.listingCaptureSha256,
        }),
      );
      history.push(`/game/${otherGameId}`);
      await expect(await canvas.findByRole('heading', { name: 'A different game' })).toBeVisible();
      await expect(
        canvas.queryByRole('button', { name: 'Return to session' }),
      ).not.toBeInTheDocument();
      history.back();
      await expect(await canvas.findByRole('button', { name: 'Return to session' })).toBeVisible();
    } finally {
      windowOpen = false;
      finish?.();
    }
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
  },
};

const ipsPath = '/example/patches/orbit.ips';
const ipsInputSha256 = '5'.repeat(64);
const ipsReview = { ...patchReview, ipsSourceSha256: ipsInputSha256 };
const chooseNesIpsPatch = fn<PatchPreparation['choosePatch']>(async () => ipsPath);
const reviewNesIpsPatch = fn<PatchPreparation['review']>(
  async (_copyId, _sourceSha256, _pageGameId, _patch, expectedSourceSha256) =>
    expectedSourceSha256 === ipsInputSha256
      ? { state: 'ready', review: ipsReview }
      : {
          state: 'patch_rejected',
          reason: 'The decoded NES source does not match the expected SHA-256',
        },
);
const saveNesIpsPatch = fn<PatchPreparation['save']>(async () => ({ state: 'review_changed' }));

export const ReviewAnIpsPatchAgainstTheDecodedSource: Story = {
  args: {
    client: {
      ...progressClient,
      readCapabilities: async () => ({
        ...(await progressClient.readCapabilities()),
        patching: true,
      }),
      nesPatchPreparation: {
        choosePatch: chooseNesIpsPatch,
        review: reviewNesIpsPatch,
        save: saveNesIpsPatch,
        open: openNesCopy,
      },
    },
  },
  beforeEach: () => {
    chooseNesIpsPatch.mockClear();
    reviewNesIpsPatch.mockClear();
    saveNesIpsPatch.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' }),
    );
    await userEvent.click(
      await canvas.findByText('Prepare a patched NES copy', { selector: 'summary' }),
    );
    const page = await canvas.findByRole('spinbutton', { name: 'RetroAchievements game page ID' });
    await userEvent.type(page, String(ipsReview.pageGameId));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose IPS patch' }));
    await expect(chooseNesIpsPatch).toHaveBeenCalledWith('ips');
    const input = await canvas.findByRole('textbox', { name: 'Expected source SHA-256' });
    await expect(input).toHaveAccessibleDescription(/decoded NES image/);
    const review = canvas.getByRole('button', { name: 'Review patch' });
    await userEvent.click(review);
    await expect(reviewNesIpsPatch).not.toHaveBeenCalled();
    await userEvent.type(input, '6'.repeat(64));
    await userEvent.click(review);
    await expect(await canvas.findByText(/decoded NES source does not match/)).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Save prepared copy' }),
    ).not.toBeInTheDocument();

    await userEvent.clear(input);
    await userEvent.type(input, ipsInputSha256);
    await userEvent.click(review);
    const heading = await canvas.findByRole('heading', { name: 'Review patched copy' });
    await expect(heading).toHaveFocus();
    await expect(reviewNesIpsPatch).toHaveBeenLastCalledWith(
      copyId,
      observation.fileSha256,
      patchReview.pageGameId,
      ipsPath,
      ipsInputSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Save prepared copy' }));
    await expect(saveNesIpsPatch).toHaveBeenCalledWith(ipsReview, ipsPath);
    await expect(await canvas.findByText(/patch or saved listing changed/)).toBeVisible();
  },
};

let finishGameBoyAdvancePlay: ((result: { state: 'listing_unverified' }) => void) | undefined;

const playGameBoyAdvance = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(
  () =>
    new Promise((resolve) => {
      finishGameBoyAdvancePlay = resolve;
    }),
);

function gameBoyAdvanceClient(
  windows: boolean,
  setup: Partial<NonNullable<ApplicationClient['retroArchSetup']>>,
  refreshedListing?: () => number | undefined,
) {
  const library = sampleLibrary();
  const original = library.entries[0];
  if (!original) throw new Error('The Game Boy Advance story needs a scanned file.');
  const fileName = 'Orchard Circuit.GBA';
  const copy = {
    ...original,
    id: 'synthetic-gba',
    fileName,
    relativePath: fileName,
    path: `/example/Games/${fileName}`,
    extension: 'gba',
  };
  const fixture = createFixtureClient('game-boy-advance-temporary-play', {
    ...library,
    entries: [copy],
  });
  const identity = {
    ...compatible,
    copyId: copy.id,
    systemId: GAME_BOY_ADVANCE_SYSTEM_ID,
    observation: { ...observation, fileSha256: copy.sha256, rawInput: true },
  };
  let saved: RaIdentity = {
    copyId: copy.id,
    systemId: GAME_BOY_ADVANCE_SYSTEM_ID,
    state: 'unobserved',
    observation: null,
  };
  const platform = windows ? temporaryPlayClient : linuxNesTemporaryPlayClient;
  return {
    ...fixture,
    readCapabilities: async () => ({
      ...(await platform.readCapabilities()),
      raIdentification: true,
      retroarchGameBoyAdvanceTemporaryPlay: true,
    }),
    retroAchievements: {
      ...temporaryPlayClient.retroAchievements,
      check: async (copyId, systemId) => {
        saved = identity;
        return {
          identity,
          probe: { copyId, systemId, result: { state: 'computed', ...identity.observation } },
        };
      },
      read: async () => {
        const pageGameId = refreshedListing?.();
        return {
          identity:
            saved.state === 'listed_compatible' && pageGameId
              ? {
                  ...saved,
                  listing: { ...saved.listing, pageGameId, captureSha256: 'b'.repeat(64) },
                }
              : saved,
          ownership: { state: 'unknown' },
        };
      },
    },
    retroArchSetup: {
      ...platform.retroArchSetup,
      readSaved: async () =>
        windows
          ? { executable: 'C:\\Example\\retroarch.exe', core: 'C:\\Example\\mgba_libretro.dll' }
          : {
              executable: '/opt/debian/usr/bin/retroarch',
              core: '/opt/libretro/mgba_libretro.so',
            },
      ...setup,
    },
  } satisfies ApplicationClient;
}

export const LinuxGameBoyAdvanceRequiresACurrentRawListing: Story = {
  beforeEach: () => {
    finishGameBoyAdvancePlay = undefined;
    playGameBoyAdvance.mockClear();
  },
  render: (args) => (
    <ApplicationScenario
      {...args}
      client={gameBoyAdvanceClient(false, { play: playGameBoyAdvance })}
    />
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Circuit.GBA' }),
    );
    const launch = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(launch).toHaveAttribute('aria-disabled', 'true');
    const checkFile = await canvas.findByRole('button', { name: 'Check file' });
    await userEvent.click(checkFile);
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.queryByRole('checkbox', { name: 'Keep a new cartridge save' })).toBeNull();
    try {
      await userEvent.click(launch);
      await confirmRetroArchLaunch(userEvent);
      await expect(
        await canvas.findByText('Close the RetroArch window when you finish playing.'),
      ).toBeVisible();
      await expect(checkFile).toHaveAttribute('aria-disabled', 'true');
    } finally {
      finishGameBoyAdvancePlay?.({ state: 'listing_unverified' });
    }
    await expect(
      await canvas.findByText(/The public listing could not be confirmed/),
    ).toBeVisible();
    await expect(launch).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(checkFile);
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(checkFile).toHaveFocus();

    checkFile.click();
    launch.click();
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(playGameBoyAdvance).toHaveBeenCalledTimes(1);
  },
};

let gameBoyAdvanceWindowOpen = false;
const playWindowsGameBoyAdvance = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>();
const readGameBoyAdvanceWindow = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readActiveWindow']
>(async () => (gameBoyAdvanceWindowOpen ? 29 : null));
const returnToGameBoyAdvanceWindow = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['returnToWindow']
>(async () => 'activated');
type GameBoyAdvanceOwnerFixture = { current: RaGameOwner; unique: boolean };

export const WindowsGameBoyAdvanceReturnsToItsWindow: Story = {
  loaders: [
    async () => ({
      history: createMemoryHistory({ initialEntries: ['/home'] }),
      owner: { current: indexedGame, unique: true },
      savedHome: homeGameChoiceFixture(),
    }),
  ],
  beforeEach: () => {
    gameBoyAdvanceWindowOpen = false;
    playWindowsGameBoyAdvance.mockReset();
    readGameBoyAdvanceWindow.mockClear();
    returnToGameBoyAdvanceWindow.mockClear();
  },
  render: (args, { loaded }) => {
    const owner = loaded.owner as GameBoyAdvanceOwnerFixture;
    const savedHome = loaded.savedHome as ReturnType<typeof homeGameChoiceFixture>;
    const client = gameBoyAdvanceClient(true, {
      play: playWindowsGameBoyAdvance,
      readGamePlayTargets: async (gameId) =>
        gameId === owner.current.gameId ? [homeGameBoyAdvanceTarget] : [],
      readActiveWindow: readGameBoyAdvanceWindow,
      returnToWindow: returnToGameBoyAdvanceWindow,
    });
    return (
      <ApplicationScenario
        {...args}
        history={loaded.history as ReturnType<typeof createMemoryHistory>}
        client={{
          ...client,
          homeGameChoice: {
            read: async () => ({
              ...savedHome.chosenGame,
              gameId: owningGameId + 10,
              title: 'Pinned Home game',
            }),
            write: savedHome.write,
          },
          savedLibraryGames: savedHome.client.savedLibraryGames,
          retroAchievements: {
            ...client.retroAchievements,
            readSavedGame: async (gameId) => {
              const game = await progressClient.retroAchievements.readSavedGame(owningGameId);
              return game && { ...game, gameId, title: owner.current.title };
            },
            read: async (_copy, system) => {
              const checked = await client.retroAchievements.read();
              return system === GAME_BOY_ADVANCE_SYSTEM_ID && owner.unique
                ? { ...checked, ownership: { state: 'matched', game: owner.current } }
                : checked;
            },
          },
        }}
      />
    );
  },
  play: async ({ canvas, userEvent, loaded }) => {
    await expect(await canvas.findByRole('heading', { name: 'Pinned Home game' })).toBeVisible();
    await expect(canvas.queryByRole('link', { name: 'Return to session' })).toBeNull();
    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Circuit.GBA' }),
    );
    const launch = await canvas.findByRole('button', { name: 'Play temporarily' });
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.getByText(/Cartridge saves from this session are temporary\./),
    ).toBeVisible();
    await expect(canvas.queryByRole('checkbox', { name: 'Keep a new cartridge save' })).toBeNull();
    let finish = () => {};
    playWindowsGameBoyAdvance.mockReturnValueOnce(
      new Promise((resolve) => {
        gameBoyAdvanceWindowOpen = true;
        finish = () => resolve({ state: 'interrupted' });
      }),
    );
    launch.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    try {
      const active = await canvas.findByRole('button', { name: 'Return to session' });
      await expect(active).toHaveFocus();
      const history = loaded.history as ReturnType<typeof createMemoryHistory>;
      const owner = loaded.owner as GameBoyAdvanceOwnerFixture;
      await userEvent.click(await canvas.findByRole('link', { name: 'View current session' }));
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toHaveFocus();
      await expect(canvas.getByText('Orchard Circuit.GBA')).toBeVisible();
      owner.unique = false;
      history.back();
      await expect(await canvas.findByText('No match in the saved game index.')).toBeVisible();
      await expect(canvas.queryByRole('link', { name: 'View current session' })).toBeNull();
      owner.unique = true;
      history.forward();
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toBeVisible();
      history.back();
      await expect(await canvas.findByRole('link', { name: 'View current session' })).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: 'View achievements' }));
      await userEvent.click(await canvas.findByRole('link', { name: 'View current session' }));
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toHaveFocus();
      history.back();
      await userEvent.click(await canvas.findByRole('button', { name: 'Return to session' }));
      await expect(returnToGameBoyAdvanceWindow).toHaveBeenCalledTimes(1);
      owner.current = { ...indexedGame, gameId: owningGameId + 1, title: 'New checked GBA owner' };
      history.push(`/game/${owner.current.gameId}`);
      await expect(await canvas.findByRole('heading', { name: owner.current.title })).toBeVisible();
      const game = await canvas.findByRole('region', { name: 'Play setup' });
      await expect(await within(game).findByRole('button', { name: 'Play' })).toHaveAttribute(
        'aria-disabled',
        'true',
      );
      await expect(
        within(game).getByText('Another RetroArch session is in progress.'),
      ).toBeVisible();
      await expect(within(game).queryByRole('button', { name: 'Return to session' })).toBeNull();
      await expect(within(game).queryByRole('link', { name: 'View current session' })).toBeNull();
      await userEvent.click(await canvas.findByRole('link', { name: 'Home' }));
      await expect(
        await canvas.findByRole('heading', { name: 'Orchard Circuit.GBA' }),
      ).toBeVisible();
      await expect(
        canvas.queryByRole('heading', { name: 'Pinned Home game' }),
      ).not.toBeInTheDocument();
      await expect(canvas.queryByRole('button', { name: 'Change game' })).not.toBeInTheDocument();
      const returnFromHome = await canvas.findByRole('link', { name: 'Return to session' });
      returnFromHome.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByRole('heading', { name: 'Session' })).toHaveFocus();
      await expect(returnToGameBoyAdvanceWindow).toHaveBeenCalledTimes(1);
      const showWindow = await canvas.findByRole('button', { name: 'Show RetroArch window' });
      await userEvent.click(showWindow);
      await expect(returnToGameBoyAdvanceWindow).toHaveBeenCalledWith(
        'synthetic-gba',
        expect.any(String),
        compatible.listing.pageGameId,
        29,
      );
      await expect(returnToGameBoyAdvanceWindow).toHaveBeenCalledTimes(2);
      await expect(showWindow).toHaveFocus();
      readGameBoyAdvanceWindow.mockRejectedValue(new Error('Window read failed'));
      try {
        await expect(
          await canvas.findByText(
            'Could not check the RetroArch window. Select RetroArch on the Windows taskbar.',
          ),
        ).toBeVisible();
        await expect(canvas.queryByRole('button', { name: 'Show RetroArch window' })).toBeNull();
        await expect(canvas.getByRole('heading', { name: 'Session' })).toHaveFocus();
      } finally {
        readGameBoyAdvanceWindow.mockImplementation(async () =>
          gameBoyAdvanceWindowOpen ? 29 : null,
        );
      }
      await expect(
        await canvas.findByRole('button', { name: 'Show RetroArch window' }),
      ).toBeVisible();
      await expect(canvas.getByText('A RetroArch launch is in progress.')).toBeVisible();
      await expect(canvas.getByText('Orchard Circuit.GBA')).toBeVisible();
      await expect(canvas.getByText('Start fresh with temporary saves')).toBeVisible();
      await expect(
        canvas.getByText('Emulator and RetroAchievements observations are unavailable here.'),
      ).toBeVisible();
      await userEvent.click(canvas.getByText('Copy details'));
      await expect(canvas.getByText('synthetic-gba', { exact: true })).toBeVisible();
      await expect(
        canvas.getByText(homeGameBoyAdvanceTarget.sourceSha256, { exact: true }),
      ).toBeVisible();
      const capturedGame = canvas.getByRole('link', { name: `Open Game ${owningGameId}` });
      await expect(capturedGame).toHaveAttribute('href', `/game/${owningGameId}`);
      capturedGame.focus();
      await expect(capturedGame).toHaveFocus();
    } finally {
      gameBoyAdvanceWindowOpen = false;
      finish();
    }
    await expect(await canvas.findByText('No current RetroArch session.')).toBeVisible();
    await expect(canvas.queryByRole('heading', { name: 'Launch request' })).toBeNull();
    await expect(canvas.getByRole('heading', { name: 'Session' })).toHaveFocus();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to Home' }));
    await expect(await canvas.findByRole('heading', { name: 'Pinned Home game' })).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Change game' })).toBeVisible();
    const savedHome = loaded.savedHome as ReturnType<typeof homeGameChoiceFixture>;
    await expect(savedHome.write).not.toHaveBeenCalled();
    await expect(playWindowsGameBoyAdvance).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: 'synthetic-gba',
        sourceSha256: homeGameBoyAdvanceTarget.sourceSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'game_boy_advance',
        expectedOwnerGameId: owningGameId,
        rawListingCaptureSha256: homeGameBoyAdvanceTarget.listingCaptureSha256,
      }),
    );
    await expect(playWindowsGameBoyAdvance).toHaveBeenCalledTimes(1);
  },
};

const homeGameBoyAdvanceSource = sampleLibrary().entries[0];
if (!homeGameBoyAdvanceSource) throw new Error('The Game Boy Advance story needs a scanned file.');
const homeGameBoyAdvanceTarget = {
  copyId: 'synthetic-gba',
  sourceSha256: homeGameBoyAdvanceSource.sha256,
  fileName: 'Orchard Circuit.GBA',
  pageGameId: compatible.listing.pageGameId,
  raHash: observation.raHash,
  system: 'game_boy_advance',
  listingCaptureSha256: compatible.listing.captureSha256,
} as const;

const readRecentHomeGameBoyAdvance =
  fn<NonNullable<ApplicationClient['retroArchSetup']>['readRecentPlay']>();

export const HomeContinuesTheCheckedGameBoyAdvanceCheckpoint: Story = {
  args: { initialEntry: '/home' },
  render: (args) => (
    <ApplicationScenario
      {...args}
      client={gameBoyAdvanceClient(false, {
        readRecentPlay: readRecentHomeGameBoyAdvance,
        readCheckpoint: async () => ({
          ...checkpoint,
          copyId: homeGameBoyAdvanceTarget.copyId,
          copySha256: homeGameBoyAdvanceTarget.sourceSha256,
        }),
        play: playHomeGameBoyAdvance,
      })}
    />
  ),
  beforeEach: () => {
    playHomeGameBoyAdvance.mockReset();
    playHomeGameBoyAdvance.mockImplementation(async () => ({ state: 'interrupted' }));
    readRecentHomeGameBoyAdvance.mockReset();
    readRecentHomeGameBoyAdvance.mockResolvedValue(homeGameBoyAdvanceTarget);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Orchard Circuit.GBA' })).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await expect(playHomeGameBoyAdvance).toHaveBeenCalledTimes(1);
    await expect(playHomeGameBoyAdvance).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: 'synthetic-gba',
        sourceSha256: homeGameBoyAdvanceTarget.sourceSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: checkpoint.id,
        system: 'game_boy_advance',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: compatible.listing.captureSha256,
      }),
    );
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    playHomeGameBoyAdvance.mockImplementationOnce(async () => {
      readRecentHomeGameBoyAdvance.mockResolvedValue(homeTarget);
      return { state: 'listing_unverified' };
    });
    await userEvent.keyboard('{Enter}');
    const recovery = await canvas.findByRole('link', { name: 'Check file in Library' });
    await expect(recovery).toHaveAttribute('href', expect.stringContaining('Orchard'));
    await expect(
      canvas.getByRole('heading', { name: homeGameBoyAdvanceTarget.fileName }),
    ).toBeVisible();
    await expect(
      canvas.queryByRole('heading', { name: homeTarget.fileName }),
    ).not.toBeInTheDocument();
    await expect(playHomeGameBoyAdvance).toHaveBeenCalledTimes(2);
  },
};

const playHomeGameBoyAdvance = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(
  async () => ({ state: 'interrupted' }),
);

let refreshedGameBoyAdvancePage: number | undefined;
const readGameBoyAdvanceCheckpoint = fn<
  NonNullable<ApplicationClient['retroArchSetup']>['readCheckpoint']
>(async () => null);
const playGameBoyAdvanceCheckpoint = fn<NonNullable<ApplicationClient['retroArchSetup']>['play']>(
  async ({ copyId: id, sourceSha256: sha, pageGameId: pageId, session, inputSnapshotId }) => {
    const saved = { ...checkpoint, copyId: id, copySha256: sha, sizeBytes: 528_472 };
    readGameBoyAdvanceCheckpoint.mockImplementation(async (_copy, _sha, page) =>
      page === pageId ? saved : null,
    );
    return {
      state: 'process_exited',
      completed: true,
      receipt: {
        ...linuxGameBoyReceipt,
        session,
        copyId: id,
        sourceSha256: sha,
        contentSha256: sha,
        pageGameId: pageId,
        raHash: observation.raHash,
        listingCaptureSha256: compatible.listing.captureSha256,
        executable: 'C:\\Example\\retroarch.exe',
        core: 'C:\\Example\\mgba_libretro.dll',
        observation: {
          ...linuxGameBoyReceipt.observation,
          retroarchVersion: '1.22.2',
          linuxX11DisplayServerReported: false,
          windowsDisplayServerReported: true,
        },
        ...(inputSnapshotId === null ? {} : { inputSnapshotId, checkpointLoadConfirmed: true }),
        checkpointCapture: { state: 'stored', snapshot: saved },
      },
    };
  },
);

export const WindowsGameBoyAdvanceKeepsAndResumesACheckpoint: Story = {
  beforeEach: () => {
    refreshedGameBoyAdvancePage = undefined;
    readGameBoyAdvanceCheckpoint.mockReset();
    playGameBoyAdvanceCheckpoint.mockClear();
  },
  render: (args) => (
    <ApplicationScenario
      {...args}
      client={gameBoyAdvanceClient(
        true,
        {
          readCheckpoint: readGameBoyAdvanceCheckpoint,
          play: playGameBoyAdvanceCheckpoint,
        },
        () => refreshedGameBoyAdvancePage,
      )}
    />
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard Circuit.GBA' }),
    );
    await userEvent.click(await canvas.findByText('Checkpoint', { selector: 'summary' }));
    const keepLabel = 'Keep a checkpoint to continue later';
    await expect(canvas.queryByRole('checkbox', { name: keepLabel })).not.toBeInTheDocument();
    await expect(readGameBoyAdvanceCheckpoint).not.toHaveBeenCalled();

    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    const keep = await canvas.findByRole('checkbox', { name: keepLabel });
    await expect(keep).not.toBeChecked();
    keep.focus();
    await userEvent.keyboard(' ');
    await expect(keep).toBeChecked();

    const capture = await canvas.findByRole('button', { name: 'Play and keep a checkpoint' });
    await waitFor(() => expect(capture).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(capture);
    await confirmRetroArchLaunch(userEvent);
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(resume).toHaveFocus();
    const launched = playGameBoyAdvanceCheckpoint.mock.lastCall;
    await expect(launched?.[0]).toMatchObject({
      copyId: 'synthetic-gba',
      sourceSha256: homeGameBoyAdvanceTarget.sourceSha256,
      pageGameId: compatible.listing.pageGameId,
      session: 'record_checkpoint',
      inputSnapshotId: null,
      system: 'game_boy_advance',
      expectedOwnerGameId: null,
      rawListingCaptureSha256: compatible.listing.captureSha256,
    });
    await expect(readGameBoyAdvanceCheckpoint).toHaveBeenLastCalledWith(
      'synthetic-gba',
      launched?.[0]?.sourceSha256,
      compatible.listing.pageGameId,
      observation.raHash,
      'game_boy_advance',
    );
    await userEvent.keyboard('{Enter}');
    await expect(playGameBoyAdvanceCheckpoint).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: 'synthetic-gba',
        sourceSha256: launched?.[0]?.sourceSha256,
        pageGameId: compatible.listing.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: checkpoint.id,
        system: 'game_boy_advance',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: compatible.listing.captureSha256,
      }),
    );
    await userEvent.click(await canvas.findByText('Session details', { selector: 'summary' }));
    await expect(await canvas.findByText('Confirmed by RetroArch')).toBeVisible();

    const refreshed = compatible.listing.pageGameId + 1;
    refreshedGameBoyAdvancePage = refreshed;
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await waitFor(() =>
        expect(readGameBoyAdvanceCheckpoint).toHaveBeenCalledWith(
          'synthetic-gba',
          launched?.[0]?.sourceSha256,
          refreshed,
          observation.raHash,
          'game_boy_advance',
        ),
      );
      const newPlay = await canvas.findByRole('button', { name: 'Play temporarily' });
      await waitFor(() => expect(newPlay).not.toHaveAttribute('aria-disabled', 'true'));
      await expect(canvas.queryByRole('button', { name: 'Continue playing' })).toBeNull();
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

let notifyClearGoalRefresh: (() => void) | undefined;

export const GameClearsOnlyTheShownFinishGoal: Story = {
  args: {
    initialEntry: `/game/${owningGameId}`,
    client: {
      ...gamePageClient,
      retroAchievementsSets: { read: async (gameId) => setCapture(gameId), refresh: refreshSets },
      retroAchievementsProfiles: {
        selected: goalProfileSelection,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      raPlayerGoal: {
        assess: readGoalAssessment,
        read: readGoal,
        save: writeGoal,
        clear: clearGoal,
      },
      watchScanUpdates: async (listener) => {
        notifyClearGoalRefresh = () => listener(null);
        return () => {
          notifyClearGoalRefresh = undefined;
        };
      },
      savedRaGoals: {
        page: async (profile) => ({
          accountUlid: profile,
          goals:
            storedGoal?.accountUlid === profile ? [{ ...storedGoal, title: 'Owning Game' }] : [],
          nextAfterGameId: null,
        }),
      },
    },
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    goalProfileSelection.mockReset();
    readGoalAssessment.mockReset();
    notifyClearGoalRefresh = undefined;
    readGoal.mockReset();
    clearGoal.mockReset();
    storedGoal = {
      accountUlid,
      gameId: owningGameId,
      setId: 999,
      kind: 'master',
      mode: 'hardcore',
      targetAvailable: false,
    };
  },
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Play plan' }));
    await expect(
      await plan.findByText('The saved goal’s achievement set is unavailable.'),
    ).toBeVisible();
    const open = plan.getByRole('button', { name: 'Clear finish goal' });
    await userEvent.click(open);
    await expect(plan.getByRole('button', { name: 'Keep goal' })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(plan.getByRole('button', { name: 'Clear finish goal' })).toHaveFocus();
    await expect(clearGoal).not.toHaveBeenCalled();

    await userEvent.keyboard('{Enter}');
    storedGoal = {
      accountUlid,
      gameId: owningGameId,
      setId: 70,
      kind: 'complete',
      mode: 'casual',
      targetAvailable: true,
    };
    await userEvent.click(plan.getByRole('button', { name: 'Clear goal' }));
    await expect(await plan.findByText(/The saved finish goal changed/)).toBeVisible();
    await expect(plan.getByRole('heading', { name: 'Play plan' })).toHaveFocus();
    await expect(await plan.findByText(/Complete · Casual · Set 70/)).toBeVisible();
    await expect(clearGoal.mock.lastCall?.slice(0, 5)).toEqual([
      owningGameId,
      accountUlid,
      999,
      'master',
      'hardcore',
    ]);

    await userEvent.click(plan.getByRole('button', { name: 'Clear finish goal' }));
    const clear = plan.getByRole('button', { name: 'Clear goal' });
    clearGoal.mockRejectedValueOnce(new Error('The workspace could not clear this goal.'));
    await userEvent.click(clear);
    await expect(await plan.findByText(/The workspace could not clear this goal/)).toBeVisible();
    await expect(clear).toHaveFocus();
    await expect(plan.getByText(/Complete · Casual · Set 70/)).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(await plan.findByText('Finish goal cleared.')).toBeVisible();
    await expect(plan.getByRole('heading', { name: 'Play plan' })).toHaveFocus();
    await expect(plan.queryByRole('button', { name: 'Clear finish goal' })).toBeNull();
    await expect(clearGoal.mock.lastCall?.slice(0, 5)).toEqual([
      owningGameId,
      accountUlid,
      70,
      'complete',
      'casual',
    ]);

    await userEvent.selectOptions(
      plan.getByRole('combobox', { name: 'Goal achievement set' }),
      '70',
    );
    await userEvent.selectOptions(plan.getByRole('combobox', { name: 'Finish goal' }), 'complete');
    await userEvent.click(plan.getByRole('button', { name: 'Save finish goal' }));
    await expect(await plan.findByText('Finish goal saved.')).toBeVisible();
    await expect(plan.queryByText('Finish goal cleared.')).toBeNull();
    await userEvent.click(plan.getByRole('button', { name: 'Clear finish goal' }));
    await userEvent.click(plan.getByRole('button', { name: 'Clear goal' }));
    await expect(await plan.findByText('Finish goal cleared.')).toBeVisible();
    await expect(plan.queryByText('Finish goal saved.')).toBeNull();

    await userEvent.click(canvas.getByRole('link', { name: /^Library(?: \d+)?$/ }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Saved finish goals' }));
    await expect(await canvas.findByText(/No saved finish goals/)).toBeVisible();
  },
};

export const KeepsPlanFocusWhenAClearedGoalDisappears: Story = {
  ...GameClearsOnlyTheShownFinishGoal,
  play: async ({ canvas, userEvent }) => {
    const plan = within(await canvas.findByRole('region', { name: 'Play plan' }));
    await userEvent.click(await plan.findByRole('button', { name: 'Clear finish goal' }));
    const keep = plan.getByRole('button', { name: 'Keep goal' });
    await expect(keep).toHaveFocus();
    await waitFor(() => expect(notifyClearGoalRefresh).toBeDefined());
    storedGoal = null;
    notifyClearGoalRefresh?.();
    await waitFor(() =>
      expect(plan.queryByText('The saved goal’s achievement set is unavailable.')).toBeNull(),
    );
    await expect(keep).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(plan.getByRole('heading', { name: 'Play plan' })).toHaveFocus();
    await expect(clearGoal).not.toHaveBeenCalled();
  },
};

export const HomeKeepsThePinnedCopyRecoveryAfterALaunchRefusal: Story = {
  args: { initialEntry: '/home' },
  loaders: [
    async () => {
      const { chosenGame, write } = homeGameChoiceFixture();
      const chosen = { ...chosenGame, systemId: GAME_BOY_ADVANCE_SYSTEM_ID };
      let available = true;
      let finish = () => {};
      const completion = new Promise<void>((resolve) => {
        finish = resolve;
      });
      const client = gameBoyAdvanceClient(true, {
        readGamePlayTargets: async (gameId) =>
          available && gameId === chosen.gameId ? [homeGameBoyAdvanceTarget] : [],
        play: async () => {
          await completion;
          available = false;
          return { state: 'copy_rejected', reason: { state: 'copy_changed' } };
        },
      });
      return {
        finish,
        client: {
          ...client,
          homeGameChoice: { read: async () => chosen, write },
        } satisfies ApplicationClient,
      };
    },
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={loaded.client as ApplicationClient} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const copy = await canvas.findByText(homeGameBoyAdvanceTarget.fileName);
    await expect(copy).toBeVisible();
    const play = canvas.getByRole('button', { name: 'Play' });
    await waitFor(() => expect(play).not.toHaveAttribute('aria-disabled', 'true'));
    try {
      await userEvent.click(play);
      await confirmRetroArchLaunch(userEvent);
      await expect(await canvas.findByText('Waiting for RetroArch.')).toBeVisible();
      await expect(play).toBeInTheDocument();
      await expect(canvas.getByRole('heading', { name: indexedGame.title })).toBeVisible();
    } finally {
      (loaded.finish as () => void)();
    }
    const recovery = await canvas.findByRole('link', { name: 'Check file in Library' });
    await expect(recovery).toHaveAttribute('href', expect.stringContaining('Orchard'));
    await expect(canvas.getByRole('heading', { name: indexedGame.title })).toBeVisible();
  },
};

type ReadAllSetProgress = NonNullable<ApplicationClient['readSavedGameSetProgress']>;

const allSetCatalog = (gameId: number) => {
  const catalog = setCapture(gameId);
  return {
    ...catalog,
    sets: [
      ...catalog.sets,
      {
        setId: 72,
        kind: 'bonus' as const,
        title: 'Empty bonus',
        publishedAchievements: 0,
        updatedAt: null,
      },
    ],
  };
};

function allSetProgressCapture(gameId: number, accountUlid: string) {
  const catalog = allSetCatalog(gameId);
  const [base, challenge, bonus] = catalog.sets;
  if (!base || !challenge || !bonus) throw new Error('Expected all three fixture sets.');
  return {
    gameId,
    accountUlid,
    catalog: {
      ...catalog,
      sets: [
        {
          ...base,
          state: 'captured',
          setEvidence: goalSetEvidence,
          progressSource: goalProgressSource,
          capturedPublishedTotal: 3,
          unlockedAchievements: 2,
          hardcoreUnlocks: 1,
          highestAward: { kind: 'beaten_hardcore', awardedAt: observedAt },
        },
        {
          ...challenge,
          state: 'unavailable',
          reason: 'published_membership_mismatch',
          setEvidence: { ...goalSetEvidence, backingGameId: 45 },
          progressSource: null,
        },
        {
          ...bonus,
          state: 'captured',
          setEvidence: { ...goalSetEvidence, backingGameId: 46 },
          progressSource: goalProgressSource,
          capturedPublishedTotal: 0,
          unlockedAchievements: 0,
          hardcoreUnlocks: 0,
          highestAward: null,
        },
      ],
    },
  } satisfies Awaited<ReturnType<ReadAllSetProgress>>;
}

const readAllSetProgress = fn<ReadAllSetProgress>(async (gameId, accountUlid) =>
  allSetProgressCapture(gameId, accountUlid),
);

const allSetProgressHistory = createMemoryHistory({
  initialEntries: [`/game/${owningGameId}?set=71&achievementFilter=casual_to_hardcore`],
});
const selectAllSetProfile = fn<GoalProfiles['selected']>(async () => goalProfile);
const alternateSetProfile = {
  ...goalProfile,
  accountUlid: '01ARZ3NDEKTSV4RRFFQ69G5FAW',
  displayName: 'Second saved profile',
};

export const ReadsSavedAllSetProgressWithoutChangingTheViewedSet: Story = {
  args: {
    history: allSetProgressHistory,
    client: {
      ...gamePageClient,
      retroAchievementsSets: {
        read: async (gameId) => allSetCatalog(gameId),
        refresh: refreshSets,
      },
      retroAchievementsProfiles: {
        selected: selectAllSetProfile,
        find: async () => goalProfile,
        select: async () => goalProfile,
      },
      readSavedGameSetProgress: readAllSetProgress,
    },
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    selectAllSetProfile.mockReset();
    readAllSetProgress.mockReset();
    readAllSetProgress.mockRejectedValueOnce(new Error('The local capture could not be read.'));
  },
  play: async ({ canvas, userEvent }) => {
    const disclosure = await canvas.findByText('Saved progress across sets');
    const selector = await canvas.findByRole('combobox', { name: 'View set' });
    await waitFor(() => expect(selector).toHaveValue('71'));
    await expect(await canvas.findByText(/The local capture could not be read/)).toBeVisible();
    await userEvent.click(disclosure);
    await expect(await canvas.findByText(/The local capture could not be read/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Retry saved set progress' }));
    await expect(disclosure).toHaveFocus();
    await expect(await canvas.findByText('2 of 3 unlocked · 1 in Hardcore')).toBeVisible();
    await expect(canvas.getByText(/Highest award Beaten \(Hardcore\)/)).toBeVisible();
    await expect(
      canvas.getByText(/saved account and set captures list different achievements/),
    ).toBeVisible();
    await expect(canvas.getByText('0 of 0 unlocked · 0 in Hardcore')).toBeVisible();
    await expect(canvas.getByText('No award reported in this capture.')).toBeVisible();
    await expect(readAllSetProgress).toHaveBeenLastCalledWith(owningGameId, accountUlid);
    await expect(canvas.getByRole('combobox', { name: 'View set' })).toHaveValue('71');
    await expect(allSetProgressHistory.location.search).toContain(
      'achievementFilter=casual_to_hardcore',
    );
    await userEvent.click(disclosure);
    await expect(canvas.queryByText('2 of 3 unlocked · 1 in Hardcore')).not.toBeInTheDocument();

    await userEvent.click(disclosure);
    await expect(await canvas.findByText('2 of 3 unlocked · 1 in Hardcore')).toBeVisible();
    await userEvent.selectOptions(selector, '');
    const readsBeforeRefresh = readAllSetProgress.mock.calls.length;
    await userEvent.click(await canvas.findByRole('button', { name: 'Refresh progress' }));
    await waitFor(() =>
      expect(readAllSetProgress.mock.calls.length).toBeGreaterThan(readsBeforeRefresh),
    );
    await expect(readAllSetProgress).toHaveBeenLastCalledWith(owningGameId, accountUlid);

    readAllSetProgress.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_ra_account_identifier',
        message: 'The selected RetroAchievements profile changed.',
      }),
    );
    const refresh = await canvas.findByRole('button', { name: 'Refresh progress' });
    await waitFor(() => expect(refresh).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(refresh);
    await expect(
      await canvas.findByText(/The selected RetroAchievements profile changed/),
    ).toBeVisible();
    await expect(canvas.queryByText('2 of 3 unlocked · 1 in Hardcore')).not.toBeInTheDocument();
    selectAllSetProfile.mockResolvedValueOnce(alternateSetProfile);
    readAllSetProgress.mockResolvedValueOnce({
      gameId: owningGameId,
      accountUlid: alternateSetProfile.accountUlid,
      catalog: null,
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Retry saved set progress' }));
    await expect(disclosure).toHaveFocus();
    await expect(await canvas.findByText('Saved progress for Second saved profile.')).toBeVisible();
    await expect(canvas.getByText('No saved set catalog for this game.')).toBeVisible();
    await expect(readAllSetProgress).toHaveBeenLastCalledWith(
      owningGameId,
      alternateSetProfile.accountUlid,
    );
  },
};

const viewedSetProgressHistory = createMemoryHistory({
  initialEntries: [`/game/${owningGameId}?set=72&achievementFilter=casual_to_hardcore`],
});

export const ReadsProgressForTheViewedAdditionalSet: Story = {
  args: {
    ...ReadsSavedAllSetProgressWithoutChangingTheViewedSet.args,
    history: viewedSetProgressHistory,
  },
  beforeEach: () => {
    readSavedGame.mockReset();
    selectAllSetProfile.mockReset();
    readAllSetProgress.mockReset();
    const capture = allSetProgressCapture(owningGameId, accountUlid);
    readAllSetProgress
      .mockResolvedValueOnce({
        ...capture,
        catalog: { ...capture.catalog, captureSha256: 'c'.repeat(64) },
      })
      .mockResolvedValueOnce({ ...capture, catalog: null });
  },
  play: async ({ canvas, userEvent }) => {
    const selector = await canvas.findByRole('combobox', { name: 'View set' });
    await waitFor(() => expect(selector).toHaveValue('72'));
    const reload = await canvas.findByRole('button', { name: 'Reload sets and progress' });
    await expect(canvas.queryByText('0 of 0 unlocked · 0 in Hardcore')).not.toBeInTheDocument();
    reload.focus();
    await userEvent.keyboard('{Enter}');
    const disclosure = canvas.getByText('Saved progress across sets');
    await expect(disclosure).toHaveFocus();
    await expect(await canvas.findByText('The saved set catalog is unavailable.')).toBeVisible();
    await expect(canvas.queryByText('0 of 0 unlocked · 0 in Hardcore')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Reload sets and progress' }));
    await expect(disclosure).toHaveFocus();
    await expect(await canvas.findByText('0 of 0 unlocked · 0 in Hardcore')).toBeVisible();
    await expect(canvas.getByText('No award reported in this capture.')).toBeVisible();
    await expect(canvas.queryByText('2 of 3 unlocked · 1 in Hardcore')).not.toBeInTheDocument();

    await userEvent.selectOptions(selector, '71');
    await expect(
      await canvas.findByText(/saved account and set captures list different achievements/),
    ).toBeVisible();
    await expect(canvas.queryByText('0 of 0 unlocked · 0 in Hardcore')).not.toBeInTheDocument();
    await expect(canvas.queryByText('2 of 3 unlocked · 1 in Hardcore')).not.toBeInTheDocument();
    await expect(viewedSetProgressHistory.location.search).toContain(
      'achievementFilter=casual_to_hardcore',
    );
  },
};
