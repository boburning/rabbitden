import type { RaGameOwner, RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { SUPER_NINTENDO_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';
import { confirmRetroArchLaunch } from './retroarch-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Super Nintendo story needs a scanned file.');
const cartridges = (['sfc', 'smc'] as const).map((extension, index) => {
  const fileName = `Orchard World.${extension.toUpperCase()}`;
  return {
    ...original,
    id: `snes-${extension}`,
    extension,
    fileName,
    relativePath: fileName,
    path: `/example/Games/${fileName}`,
    sha256: String(index + 3).repeat(64),
  };
});
const fixture = createFixtureClient(
  'raw-super-nintendo',
  { ...library, entries: cartridges },
  true,
);
type RetroAchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;
const identities = new Map<string, RaIdentity>();
const check = fn<RetroAchievementsClient['check']>(async (copyId, systemId) => {
  const file = cartridges.find((item) => item.id === copyId);
  if (!file || systemId !== SUPER_NINTENDO_SYSTEM_ID) {
    return { probe: { copyId, systemId, result: { state: 'unsupported_format' } }, identity: null };
  }
  const observation = {
    raHash: 'c'.repeat(32),
    fileSha256: file.sha256,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    observedAt: '2026-12-03T12:00:00Z',
    rawInput: true,
  };
  const identity: RaIdentity = {
    copyId,
    systemId,
    observation,
    state: 'listed_compatible',
    listing: {
      title: 'Synthetic Orchard World',
      pageGameId: 910000003,
      sourceUrl: 'https://retroachievements.org/game/910000003/hashes',
      capturedAt: observation.observedAt,
      captureSha256: 'b'.repeat(64),
      labels: [],
    },
  };
  identities.set(copyId, identity);
  return { probe: { copyId, systemId, result: { state: 'computed', ...observation } }, identity };
});
const read = fn<RetroAchievementsClient['read']>(async (copyId, systemId) => {
  const identity = identities.get(copyId);
  return identity
    ? { identity, ownership: { state: 'unknown' } }
    : {
        identity: { copyId, systemId, state: 'unobserved', observation: null },
        ownership: { state: 'hash_unavailable' },
      };
});
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

export const ChecksBothRawSuperNintendoExtensions: Story = {
  args: { client },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const cartridge of cartridges) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${cartridge.fileName}` }),
      );
      await expect(
        canvas.getByText(
          'Check this Super Nintendo cartridge against saved RetroAchievements data.',
        ),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(canvas.getByText('Synthetic Orchard World')).toBeVisible();
      await expect(check).toHaveBeenLastCalledWith(cartridge.id, SUPER_NINTENDO_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await expect(
        canvas.queryByRole('button', { name: /^Save separate/ }),
      ).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

let confirmCapabilities: () => void;
const readNativeCapabilities = fn<ApplicationClient['readCapabilities']>();

export const WaitsForNativeDesktopCapabilityBeforeReadingTheCheck: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-super-nintendo-native-capabilities',
      environment: 'native',
      readCapabilities: readNativeCapabilities,
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
    readNativeCapabilities.mockReset();
    readNativeCapabilities.mockImplementation(async () => {
      await new Promise<void>((resolve) => {
        confirmCapabilities = resolve;
      });
      return client.readCapabilities();
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    await expect(await canvas.findByText('Opening file check…')).toBeVisible();
    await expect(readNativeCapabilities).toHaveBeenCalled();
    await expect(read).not.toHaveBeenCalled();
    await expect(check).not.toHaveBeenCalled();
    await expect(canvas.queryByRole('button', { name: 'Check file' })).not.toBeInTheDocument();
    confirmCapabilities();
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(read).toHaveBeenCalledWith('snes-smc', SUPER_NINTENDO_SYSTEM_ID));
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(action);
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(check).toHaveBeenCalledWith('snes-smc', SUPER_NINTENDO_SYSTEM_ID);
    await expect(
      read.mock.calls.every(([, systemId]) => systemId === SUPER_NINTENDO_SYSTEM_ID),
    ).toBe(true);
  },
};

type SetupClient = NonNullable<ApplicationClient['retroArchSetup']>;
const readSaved = fn<SetupClient['readSaved']>(async () => ({
  executable: '/opt/retroarch',
  core: '/opt/snes9x_libretro.so',
}));
const play = fn<SetupClient['play']>(async () => ({ state: 'listing_unverified' }));

const setup = {
  readSaved,
  play,
  readActiveWindow: async () => null,
  readActivity: async () => ({ state: 'idle' as const }),
  readRecentPlay: async () => null,
  readGamePlayTargets: async () => [],
  returnToWindow: async () => 'unavailable',
  exportSave: async () => null,
  exportSaveReceipt: async () => null,
  exportRecovery: async () => null,
  keepRecoveredFile: async () => null,
  compareSave: async () => null,
  readRecovery: async () => ({ files: [], truncated: false, changed: 0, unreadable: 0 }),
  readHistory: async () => ({ snapshots: [], nextBefore: null }),
  readCheckpoint: async () => null,
  selectFile: async () => null,
  check: async () => ({ observedAt: null, result: { state: 'unsupported_platform' } }),
  save: async () => ({ observedAt: null, result: { state: 'unsupported_platform' } }),
} satisfies SetupClient;

export const RequiresAFreshCheckAfterAPlayRefusal: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-super-nintendo-temporary-play',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        retroarchSetup: true,
        retroarchSetupProfile: 'linux_x11',
        retroarchSuperNintendoTemporaryPlay: true,
      }),
      retroArchSetup: setup,
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    readSaved.mockClear();
    play.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    const launch = await canvas.findByRole('button', { name: 'Play temporarily' });
    await expect(launch).toHaveAttribute('aria-disabled', 'true');
    await expect(readSaved).toHaveBeenCalledWith('super_nintendo');
    const checkFile = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(checkFile).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(checkFile);
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    async function playWhileChecking(state: 'listing_unverified' | 'interrupted', checks: number) {
      let finish = () => {};
      play.mockReturnValueOnce(
        new Promise((resolve) => {
          finish = () => resolve({ state });
        }),
      );
      try {
        await userEvent.click(launch);
        await confirmRetroArchLaunch(userEvent);
        await expect(
          await canvas.findByText('Close the RetroArch window when you finish playing.'),
        ).toBeVisible();
        await userEvent.click(checkFile);
        await waitFor(() => expect(check).toHaveBeenCalledTimes(checks));
        await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
        await expect(
          canvas.getByText('Close the RetroArch window when you finish playing.'),
        ).toBeVisible();
      } finally {
        finish();
      }
    }

    await playWhileChecking('listing_unverified', 2);
    await expect(play).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: 'snes-smc',
        sourceSha256: '4'.repeat(64),
        pageGameId: 910000003,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: 'b'.repeat(64),
      }),
    );
    await expect(
      await canvas.findByText(
        'The public listing could not be confirmed. Check the file again before playing.',
      ),
    ).toBeVisible();
    await expect(launch).toHaveAttribute('aria-disabled', 'true');
    await expect(
      canvas.queryByRole('checkbox', { name: 'Keep a new cartridge save' }),
    ).not.toBeInTheDocument();
    await userEvent.click(checkFile);
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(checkFile).toHaveFocus();
    await expect(play).toHaveBeenCalledTimes(1);

    await playWhileChecking('interrupted', 4);
    await waitFor(() => expect(canvas.getByText('RetroArch play was interrupted.')).toBeVisible());
  },
};

let windowsSessionOpen = false;
const readWindowsSession = fn<SetupClient['readActiveWindow']>(async () =>
  windowsSessionOpen ? 23 : null,
);
const returnToWindowsSession = fn<SetupClient['returnToWindow']>(async () => 'activated');

export const WindowsSuperNintendoReturnsToItsWindow: Story = {
  args: {
    client: {
      ...client,
      id: 'windows-super-nintendo-temporary-play',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        retroarchSetup: true,
        retroarchSetupProfile: 'windows_portable',
        emulatorLaunch: true,
        retroarchSuperNintendoTemporaryPlay: true,
      }),
      retroArchSetup: {
        ...setup,
        readSaved: async () => ({
          executable: 'C:\\Example\\retroarch.exe',
          core: 'C:\\Example\\snes9x_libretro.dll',
        }),
        readActiveWindow: readWindowsSession,
        returnToWindow: returnToWindowsSession,
      },
    },
  },
  beforeEach: () => {
    identities.clear();
    windowsSessionOpen = false;
    play.mockReset();
    readWindowsSession.mockClear();
    returnToWindowsSession.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    const launch = await canvas.findByRole('button', { name: 'Play temporarily' });
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await waitFor(() => expect(launch).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.getByText(/Cartridge saves from this session are temporary\./),
    ).toBeVisible();
    let finish = () => {};
    play.mockReturnValueOnce(
      new Promise((resolve) => {
        windowsSessionOpen = true;
        finish = () => resolve({ state: 'interrupted' });
      }),
    );
    launch.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    try {
      const active = await canvas.findByRole('button', { name: 'Return to session' });
      await expect(readWindowsSession).toHaveBeenCalledWith('snes-smc', '4'.repeat(64), 910000003);
      await expect(active).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(returnToWindowsSession).toHaveBeenCalledWith(
        'snes-smc',
        '4'.repeat(64),
        910000003,
        23,
      );
    } finally {
      windowsSessionOpen = false;
      finish();
    }
    await expect(play).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: 'snes-smc',
        sourceSha256: '4'.repeat(64),
        pageGameId: 910000003,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: 'b'.repeat(64),
      }),
    );
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
  },
};

const readCheckpoint = fn<SetupClient['readCheckpoint']>(async () => null);
const playCheckpoint = fn<SetupClient['play']>();

export const LibraryKeepsAndResumesTheSameSuperNintendoCopy: Story = {
  args: {
    client: {
      ...client,
      id: 'linux-super-nintendo-checkpoints',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        retroarchSetup: true,
        retroarchSetupProfile: 'linux_x11',
        retroarchSuperNintendoTemporaryPlay: true,
      }),
      retroArchSetup: { ...setup, readCheckpoint, play: playCheckpoint },
    },
  },
  beforeEach: () => {
    identities.clear();
    let checkpoint: Awaited<ReturnType<SetupClient['readCheckpoint']>> = null;
    readCheckpoint.mockReset();
    readCheckpoint.mockImplementation(async (copy, source, page, raHash, system) =>
      checkpoint?.copyId === copy &&
      checkpoint.copySha256 === source &&
      page === 910000003 &&
      raHash === 'c'.repeat(32) &&
      system === 'super_nintendo'
        ? checkpoint
        : null,
    );
    playCheckpoint.mockReset();
    playCheckpoint.mockImplementation(
      async ({
        copyId: copy,
        sourceSha256: source,
        pageGameId: page,
        session,
        inputSnapshotId,
      }) => {
        checkpoint = {
          id: 'synthetic-snes-checkpoint',
          copyId: copy,
          copySha256: source,
          fileName: 'cartridge.state.auto',
          capturedAt: '2026-12-03T12:00:00Z',
          sizeBytes: 823432,
          sha256: 'd'.repeat(64),
        };
        return {
          state: 'process_exited',
          completed: true,
          receipt: {
            session,
            copyId: copy,
            pageGameId: page,
            sourceSha256: source,
            contentSha256: source,
            raHash: 'c'.repeat(32),
            listingCaptureSha256: 'b'.repeat(64),
            executable: '/opt/retroarch',
            core: '/opt/snes9x_libretro.so',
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
            ...(inputSnapshotId ? { inputSnapshotId, checkpointLoadConfirmed: true } : {}),
            checkpointCapture: { state: 'stored', snapshot: checkpoint },
          },
        };
      },
    );
  },
  play: async ({ canvas, userEvent }) => {
    const checkedCopy = async (extension: 'SFC' | 'SMC') => {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for Orchard World.${extension}` }),
      );
      await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    };

    await checkedCopy('SMC');
    await expect(await canvas.findByRole('button', { name: 'Play temporarily' })).toBeVisible();
    await userEvent.click(canvas.getByText('Checkpoint', { selector: 'summary' }));
    const keep = canvas.getByRole('checkbox', { name: 'Keep a checkpoint to continue later' });
    keep.focus();
    await userEvent.keyboard(' ');
    await expect(keep).toBeChecked();
    const action = await canvas.findByRole('button', { name: 'Play and keep a checkpoint' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(await canvas.findByText('Saved a checkpoint for this game.')).toBeVisible();
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await expect(resume).toHaveFocus();
    await expect(playCheckpoint).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({
        copyId: 'snes-smc',
        sourceSha256: '4'.repeat(64),
        pageGameId: 910000003,
        session: 'record_checkpoint',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: 'b'.repeat(64),
      }),
    );

    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await checkedCopy('SFC');
    await expect(await canvas.findByRole('button', { name: 'Play temporarily' })).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();

    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    const continuePlaying = await canvas.findByRole('button', { name: 'Continue playing' });
    continuePlaying.focus();
    await userEvent.keyboard('{Enter}');
    await expect(playCheckpoint).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({
        copyId: 'snes-smc',
        sourceSha256: '4'.repeat(64),
        pageGameId: 910000003,
        session: 'record_checkpoint',
        inputSnapshotId: 'synthetic-snes-checkpoint',
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: 'b'.repeat(64),
      }),
    );
  },
};

const recentTarget = {
  copyId: 'snes-smc',
  sourceSha256: '4'.repeat(64),
  fileName: 'Orchard World.SMC',
  system: 'super_nintendo',
  pageGameId: 910000003,
  raHash: 'c'.repeat(32),
  listingCaptureSha256: 'b'.repeat(64),
} as const;

const recoveredCheckpoint = {
  id: 'synthetic-recovered-checkpoint',
  copyId: recentTarget.copyId,
  copySha256: recentTarget.sourceSha256,
  fileName: 'cartridge.state.auto',
  capturedAt: '2026-12-03T12:00:00Z',
  sizeBytes: 823432,
  sha256: 'd'.repeat(64),
};
const recoveryPath = '/fixture/recovery/retained.state.auto';
const recoveryRecord = 'f'.repeat(64);
const keepRecovered = fn<SetupClient['keepRecoveredFile']>();
let checkpointKept = false;
let recoveryRecordVerified = true;

export const LibraryKeepsAReviewedCheckpointRecoveryRecord: Story = {
  args: {
    client: {
      ...client,
      id: 'linux-super-nintendo-recover-checkpoint',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        retroarchSetup: true,
        retroarchSetupProfile: 'linux_x11',
        retroarchSuperNintendoTemporaryPlay: true,
      }),
      retroArchSetup: {
        ...setup,
        readCheckpoint: async (copyId, sourceSha256) =>
          checkpointKept &&
          copyId === recoveredCheckpoint.copyId &&
          sourceSha256 === recoveredCheckpoint.copySha256
            ? recoveredCheckpoint
            : null,
        readRecovery: async (_copyId, _sourceSha256, kind) => ({
          files:
            kind === 'checkpoint'
              ? [
                  {
                    path: '/fixture/recovery/export-only.state.auto',
                    savedSha256: recoveredCheckpoint.sha256,
                    sizeBytes: recoveredCheckpoint.sizeBytes,
                  },
                  {
                    path: recoveryPath,
                    savedSha256: recoveredCheckpoint.sha256,
                    sizeBytes: recoveredCheckpoint.sizeBytes,
                    ...(recoveryRecordVerified ? { recoveryRecordSha256: recoveryRecord } : {}),
                  },
                ]
              : [],
          truncated: false,
          changed: 0,
          unreadable: 0,
        }),
        keepRecoveredFile: keepRecovered,
      },
    },
  },
  beforeEach: () => {
    identities.clear();
    checkpointKept = false;
    recoveryRecordVerified = true;
    keepRecovered.mockReset();
    keepRecovered.mockImplementationOnce(async () => {
      recoveryRecordVerified = false;
      throw new ApplicationError({
        code: 'invalid_save_snapshot',
        message: 'The recovery record changed.',
      });
    });
    keepRecovered.mockImplementation(async () => {
      checkpointKept = true;
      return recoveredCheckpoint;
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    const checkpoint = canvas.getByText('Checkpoint', { selector: 'summary' });
    await userEvent.click(checkpoint);
    const recovery = await canvas.findByText('Checkpoint recovery files', { selector: 'summary' });
    await userEvent.click(recovery);
    await expect(
      canvas.getAllByRole('button', { name: 'Export recovery checkpoint' }),
    ).toHaveLength(2);
    const keep = canvas.getByRole('button', { name: 'Keep checkpoint in Save history' });
    keep.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('The recovery record changed.')).toBeVisible();
    await waitFor(() => expect(keep).not.toBeInTheDocument());
    await expect(recovery).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: 'Continue playing' }),
    ).not.toBeInTheDocument();

    recoveryRecordVerified = true;
    await userEvent.click(checkpoint);
    await userEvent.click(checkpoint);
    const retry = await canvas.findByRole('button', { name: 'Keep checkpoint in Save history' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Kept the checkpoint in Save history.')).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Continue playing' })).toBeVisible();
    await expect(retry).toHaveFocus();
    await expect(keepRecovered).toHaveBeenLastCalledWith(
      recentTarget.copyId,
      recentTarget.sourceSha256,
      'checkpoint',
      recoveryPath,
      recoveryRecord,
    );
  },
};

const readRecentPlay = fn<SetupClient['readRecentPlay']>();

async function saveRecentCheck(captureSha256 = recentTarget.listingCaptureSha256) {
  const { identity } = await check(recentTarget.copyId, SUPER_NINTENDO_SYSTEM_ID);
  if (identity?.state !== 'listed_compatible') throw new Error('The recent copy needs a check.');
  identities.set(recentTarget.copyId, {
    ...identity,
    listing: { ...identity.listing, captureSha256 },
  });
}

const recentPlayClient = {
  ...client,
  id: 'linux-super-nintendo-recent-play',
  readCapabilities: async () => ({
    ...(await client.readCapabilities()),
    retroarchSetup: true,
    retroarchSetupProfile: 'linux_x11',
    retroarchSuperNintendoTemporaryPlay: true,
  }),
  retroArchSetup: { ...setup, readRecentPlay },
} satisfies ApplicationClient;

export const HomeReplaysTheCheckedSuperNintendoCartridge: Story = {
  args: { initialEntry: '/home', client: recentPlayClient },
  beforeEach: async () => {
    readSaved.mockClear();
    play.mockReset();
    await saveRecentCheck();
    readRecentPlay.mockReset();
    readRecentPlay.mockResolvedValue(recentTarget);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: recentTarget.fileName })).toBeVisible();
    const firstAction = await canvas.findByRole('button', { name: 'Play' });
    await waitFor(() => expect(firstAction).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(readSaved).toHaveBeenCalledWith('super_nintendo');
    await expect(readRecentPlay).toHaveBeenCalledWith(true);
    await expect(canvas.queryByRole('checkbox', { name: 'Keep a new cartridge save' })).toBeNull();
    const updatedCapture = 'e'.repeat(64);
    play.mockImplementationOnce(async () => {
      await saveRecentCheck(updatedCapture);
      readRecentPlay.mockResolvedValue({
        ...recentTarget,
        listingCaptureSha256: updatedCapture,
      });
      return { state: 'listing_unverified' };
    });
    firstAction.focus();
    await userEvent.keyboard('{Enter}');
    await confirmRetroArchLaunch(userEvent);
    await expect(play).toHaveBeenCalledTimes(1);
    await expect(play).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: recentTarget.copyId,
        sourceSha256: recentTarget.sourceSha256,
        pageGameId: recentTarget.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: recentTarget.listingCaptureSha256,
        requireUnowned: true,
      }),
    );
    await waitFor(() => expect(firstAction).not.toBeInTheDocument());
    const retry = await canvas.findByRole('button', { name: 'Play' });
    await waitFor(() => expect(retry).not.toHaveAttribute('aria-disabled', 'true'));
    play.mockResolvedValueOnce({ state: 'interrupted' });
    await userEvent.click(retry);
    await confirmRetroArchLaunch(userEvent);
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveBeenCalledTimes(2);
    await expect(play).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: recentTarget.copyId,
        sourceSha256: recentTarget.sourceSha256,
        pageGameId: recentTarget.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: updatedCapture,
        requireUnowned: true,
      }),
    );
    await expect(retry).toHaveFocus();
  },
};

const currentOwner = {
  gameId: 910000004,
  title: 'Synthetic Orchard World owner',
  publishedAchievements: 5,
  achievementsModifiedAt: null,
  iconPath: null,
  sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=3&h=1&o=0&c=1',
  capturedAt: '2026-12-03T12:00:00Z',
  captureSha256: 'e'.repeat(64),
  sourceKind: 'web_api',
} satisfies RaGameOwner;
const ownedRecentTarget = { ...recentTarget, recentOwnerGameId: currentOwner.gameId };
const homeCheckpoint = {
  id: 'synthetic-home-checkpoint',
  copyId: recentTarget.copyId,
  copySha256: recentTarget.sourceSha256,
  fileName: 'cartridge.state.auto',
  capturedAt: '2026-12-03T12:00:00Z',
  sizeBytes: 823432,
  sha256: 'd'.repeat(64),
  context: {
    systemId: SUPER_NINTENDO_SYSTEM_ID,
    pageGameId: recentTarget.pageGameId,
    ownerGameId: currentOwner.gameId,
    raHash: recentTarget.raHash,
    listingCaptureSha256: recentTarget.listingCaptureSha256,
    contentSha256: recentTarget.sourceSha256,
    retroarchVersion: '1.20.0',
    executableSha256: '1'.repeat(64),
    coreSha256: '2'.repeat(64),
    format: 'retroarch_state_auto',
    accountObserved: null,
    modeObserved: null,
  },
};
const readHomeCheckpoint = fn<SetupClient['readCheckpoint']>(async () => homeCheckpoint);
const ownedRecentClient = {
  ...recentPlayClient,
  id: 'linux-super-nintendo-recent-checkpoint',
  retroAchievements: {
    check,
    read: async (copyId, systemId) => {
      const saved = await read(copyId, systemId);
      return saved.identity.state === 'listed_compatible'
        ? { ...saved, ownership: { state: 'matched', game: currentOwner } }
        : saved;
    },
    readSavedGame: async () => null,
    readProgress: async () => null,
    refreshProgress: async () => {},
    readAchievementDates: unavailableAchievementDates,
  },
  retroArchSetup: { ...recentPlayClient.retroArchSetup, readCheckpoint: readHomeCheckpoint },
} satisfies ApplicationClient;

const { ownerGameId: _homeOwnerGameId, ...unownedCheckpointContext } = homeCheckpoint.context;
const reviewedCheckpoint = {
  ...homeCheckpoint,
  context: unownedCheckpointContext,
  id: 'earlier-snes-checkpoint',
  capturedAt: '2026-12-02T12:00:00Z',
  sha256: 'f'.repeat(64),
};
const reviewedCopy = cartridges.find(({ id }) => id === reviewedCheckpoint.copyId);
if (!reviewedCopy) throw new Error('The checkpoint story needs its recorded copy.');
const readReviewedCheckpoint = fn<SetupClient['readCheckpoint']>(
  async (_copy, _fingerprint, _page, _hash, _system, _color, id) =>
    id === reviewedCheckpoint.id ? reviewedCheckpoint : homeCheckpoint,
);
const startReviewedCheckpoint = fn<SetupClient['play']>(async () => ({ state: 'interrupted' }));

export const LibraryResumesTheEarlierCheckpointSelectedInHistory: Story = {
  args: {
    client: {
      ...recentPlayClient,
      id: 'linux-super-nintendo-reviewed-checkpoint',
      saveHistory: {
        list: async () => ({
          entries: [homeCheckpoint, reviewedCheckpoint].map((snapshot) => ({
            snapshot,
            copyFileName: reviewedCopy.fileName,
            copyPath: reviewedCopy.path,
            copyState: 'current',
          })),
          nextBefore: null,
        }),
        open: async (id) =>
          id === reviewedCheckpoint.id
            ? { entry: reviewedCopy, snapshot: reviewedCheckpoint }
            : null,
      },
      retroArchSetup: {
        ...recentPlayClient.retroArchSetup,
        readCheckpoint: readReviewedCheckpoint,
        play: startReviewedCheckpoint,
      },
    },
  },
  beforeEach: async () => {
    await saveRecentCheck();
    readReviewedCheckpoint.mockClear();
    startReviewedCheckpoint.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
    const reviews = await canvas.findAllByRole('button', {
      name: /^Review saved copy of Orchard World/,
    });
    const earlier = reviews[1];
    if (!earlier) throw new Error('The earlier checkpoint must be visible in the history.');
    earlier.focus();
    await userEvent.keyboard('{Enter}');

    const start = await canvas.findByRole('button', { name: 'Play from selected checkpoint' });
    await expect(readReviewedCheckpoint).toHaveBeenCalledWith(
      recentTarget.copyId,
      recentTarget.sourceSha256,
      recentTarget.pageGameId,
      recentTarget.raHash,
      'super_nintendo',
      false,
      reviewedCheckpoint.id,
    );
    await expect(startReviewedCheckpoint).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole('button', { name: 'Play from start' }));
    await confirmRetroArchLaunch(userEvent);
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(startReviewedCheckpoint).toHaveBeenCalledTimes(1);
    await expect(startReviewedCheckpoint).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: recentTarget.copyId,
        sourceSha256: recentTarget.sourceSha256,
        pageGameId: recentTarget.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: recentTarget.listingCaptureSha256,
        requireUnowned: true,
      }),
    );

    let finishPlay: (() => void) | undefined;
    startReviewedCheckpoint.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishPlay = () => resolve({ state: 'interrupted' });
        }),
    );
    try {
      await userEvent.click(start);
      await confirmRetroArchLaunch(userEvent);
      await waitFor(() => expect(startReviewedCheckpoint).toHaveBeenCalledTimes(2));
      await expect(startReviewedCheckpoint).toHaveBeenLastCalledWith(
        expect.objectContaining({
          copyId: recentTarget.copyId,
          sourceSha256: recentTarget.sourceSha256,
          pageGameId: recentTarget.pageGameId,
          session: 'record_checkpoint',
          inputSnapshotId: reviewedCheckpoint.id,
          system: 'super_nintendo',
          expectedOwnerGameId: null,
          rawListingCaptureSha256: recentTarget.listingCaptureSha256,
          requireUnowned: true,
          reviewedCheckpointSha256: reviewedCheckpoint.sha256,
        }),
      );
      const sessionLink = { name: 'View current session' };
      await expect(await canvas.findByRole('link', sessionLink)).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(
        await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
      );
      await expect(
        canvas.queryByRole('button', { name: 'Play from selected checkpoint' }),
      ).toBeNull();
      await expect(await canvas.findByRole('link', sessionLink)).toBeVisible();
    } finally {
      finishPlay?.();
    }
    await waitFor(() =>
      expect(canvas.queryByRole('link', { name: 'View current session' })).toBeNull(),
    );
  },
};

export const HomeContinuesTheExactSuperNintendoCheckpoint: Story = {
  args: { initialEntry: '/home', client: ownedRecentClient },
  beforeEach: async () => {
    readHomeCheckpoint.mockClear();
    await saveRecentCheck();
    readRecentPlay.mockReset();
    readRecentPlay.mockResolvedValue(ownedRecentTarget);
    play.mockReset();
    play.mockResolvedValue({ state: 'interrupted' });
  },
  play: async ({ canvas, userEvent }) => {
    const resume = await canvas.findByRole('button', { name: 'Continue playing' });
    await waitFor(() => expect(resume).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(readHomeCheckpoint).toHaveBeenCalledWith(
      recentTarget.copyId,
      recentTarget.sourceSha256,
      recentTarget.pageGameId,
      recentTarget.raHash,
      recentTarget.system,
    );
    resume.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveBeenCalledTimes(1);
    await expect(play).toHaveBeenCalledWith(
      expect.objectContaining({
        copyId: recentTarget.copyId,
        sourceSha256: recentTarget.sourceSha256,
        pageGameId: recentTarget.pageGameId,
        session: 'record_checkpoint',
        inputSnapshotId: homeCheckpoint.id,
        system: recentTarget.system,
        expectedOwnerGameId: currentOwner.gameId,
        rawListingCaptureSha256: recentTarget.listingCaptureSha256,
      }),
    );
  },
};

export const HomeRefusesAnotherOwnersCheckpoint: Story = {
  ...HomeContinuesTheExactSuperNintendoCheckpoint,
  beforeEach: async () => {
    await saveRecentCheck();
    readHomeCheckpoint.mockClear();
    play.mockReset();
    readRecentPlay.mockReset();
    readRecentPlay.mockResolvedValue({
      ...recentTarget,
      recentOwnerGameId: currentOwner.gameId + 1,
    });
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole('link', { name: 'Check file in Library' })).toBeVisible();
    await expect(canvas.getByText('The copy or its saved game match changed.')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Continue playing' })).toBeNull();
    await expect(canvas.queryByRole('button', { name: 'Play' })).toBeNull();
    await expect(readHomeCheckpoint).not.toHaveBeenCalled();
    await expect(play).not.toHaveBeenCalled();
  },
};

export const WindowsHomeOffersFreshPlayWithoutACheckpoint: Story = {
  args: {
    initialEntry: '/home',
    client: {
      ...client,
      id: 'windows-super-nintendo-recent-play',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        retroarchSetup: true,
        retroarchSetupProfile: 'windows_portable',
        emulatorLaunch: true,
        retroarchSuperNintendoTemporaryPlay: true,
      }),
      retroArchSetup: { ...setup, readRecentPlay },
    },
  },
  beforeEach: async () => {
    await saveRecentCheck();
    readRecentPlay.mockReset();
    readRecentPlay.mockResolvedValue(recentTarget);
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole('heading', { name: recentTarget.fileName })).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Play' })).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Continue playing' })).toBeNull();
    await expect(
      canvas.getByText(/Cartridge saves from this session are temporary\./),
    ).toBeVisible();
  },
};

export const HomeRecoversAfterCheckingTheSameSuperNintendoCopy: Story = {
  ...HomeReplaysTheCheckedSuperNintendoCartridge,
  beforeEach: async () => {
    identities.clear();
    play.mockReset();
    play.mockResolvedValueOnce({ state: 'copy_rejected', reason: { state: 'copy_changed' } });
    await saveRecentCheck();
    check.mockClear();
    readRecentPlay.mockReset();
    readRecentPlay.mockResolvedValue(recentTarget);
  },
  play: async ({ canvas, userEvent }) => {
    const firstAction = await canvas.findByRole('button', { name: 'Play' });
    await waitFor(() => expect(firstAction).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(firstAction);
    await confirmRetroArchLaunch(userEvent);
    await expect(
      await canvas.findByText(
        'The selected copy could not be verified. Check the file again before playing.',
      ),
    ).toBeVisible();
    await expect(firstAction).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(await canvas.findByRole('link', { name: 'Check file in Library' }));
    const checkFile = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(checkFile).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(checkFile);
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(check).toHaveBeenCalledWith(recentTarget.copyId, SUPER_NINTENDO_SYSTEM_ID);
    await userEvent.click(canvas.getByRole('link', { name: /^Home$/ }));
    await expect(await canvas.findByRole('heading', { name: recentTarget.fileName })).toBeVisible();
    const retry = await canvas.findByRole('button', { name: 'Play' });
    await waitFor(() => expect(retry).not.toHaveAttribute('aria-disabled', 'true'));
    play.mockResolvedValueOnce({ state: 'interrupted' });
    await userEvent.click(retry);
    await confirmRetroArchLaunch(userEvent);
    await expect(await canvas.findByText('RetroArch play was interrupted.')).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: recentTarget.copyId,
        sourceSha256: recentTarget.sourceSha256,
        pageGameId: recentTarget.pageGameId,
        session: 'temporary_play',
        inputSnapshotId: null,
        system: 'super_nintendo',
        expectedOwnerGameId: null,
        rawListingCaptureSha256: recentTarget.listingCaptureSha256,
        requireUnowned: true,
      }),
    );
  },
};

type SuperNintendoCopy = NonNullable<ApplicationClient['verifiedSuperNintendoCopy']>;
const output = '/example/Games/Verified Orchard World.sfc';
const save = fn<SuperNintendoCopy['save']>(async (copyId) => {
  const checked = identities.get(copyId);
  if (checked?.state !== 'listed_compatible' || !checked.observation) {
    throw new Error('The story needs a checked Super Nintendo cartridge.');
  }
  const { raHash, fileSha256, engineVersion, readerVersion, validatorVersion } =
    checked.observation;
  return {
    state: 'prepared',
    copy: {
      copyId,
      systemId: checked.systemId,
      sourceSha256: fileSha256,
      output,
      outputSha256: fileSha256,
      outputBytes: 33280,
      directorySyncError: null,
      raHash,
      engineVersion,
      readerVersion,
      validatorVersion,
      listing: checked.listing,
    },
  };
});
const open = fn<SuperNintendoCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesACopierHeaderedCartridgeAsASeparateSfcCopy: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-super-nintendo-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedSuperNintendoCopy: true,
      }),
      verifiedSuperNintendoCopy: { save, open },
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
    save.mockClear();
    open.mockClear();
    save.mockResolvedValueOnce(null);
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(action);
    const saveCopy = await canvas.findByRole('button', {
      name: 'Save separate Super Nintendo copy',
    });
    await userEvent.click(saveCopy);
    await waitFor(() => expect(saveCopy).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.queryByRole('button', { name: 'Open prepared copy' }),
    ).not.toBeInTheDocument();
    await userEvent.click(saveCopy);
    await expect(await canvas.findByText(output)).toBeVisible();
    await expect(save).toHaveBeenLastCalledWith(
      'snes-smc',
      '4'.repeat(64),
      910000003,
      'b'.repeat(64),
    );
    await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(open).toHaveBeenCalledWith(
      expect.objectContaining({ systemId: SUPER_NINTENDO_SYSTEM_ID, output }),
    );
  },
};
