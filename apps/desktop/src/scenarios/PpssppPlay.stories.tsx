import type { Meta, StoryObj } from '@storybook/react-vite';
import { focusManager } from '@tanstack/react-query';
import { expect, fn, screen, waitFor, within } from 'storybook/test';

import { type ApplicationClient, createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const fileName = 'Synthetic PSP homebrew.pbp';
const copyId = 'sample-psp';
const sourceSha256 = 'e'.repeat(64);
const zipName = 'Synthetic PSP homebrew.zip';
const zipCopyId = 'sample-psp-zip';
const zipSha256 = 'f'.repeat(64);
const snapshot = sampleLibrary();
const [sample] = snapshot.entries;
if (!sample) throw new Error('The PSP story needs a sample file.');
snapshot.entries.push({
  ...sample,
  id: copyId,
  fileName,
  relativePath: fileName,
  path: `/example/Games/Handheld/${fileName}`,
  extension: 'pbp',
  sha256: sourceSha256,
});
snapshot.entries.push({
  ...sample,
  id: zipCopyId,
  fileName: zipName,
  relativePath: zipName,
  path: `/example/Games/Handheld/${zipName}`,
  extension: 'zip',
  sha256: zipSha256,
});
const baseClient = createFixtureClient('fixture-ppsspp', snapshot, true);
type Ppsspp = NonNullable<ApplicationClient['ppssppPlay']>;
const portableZip = 'C:\\Fixtures\\PPSSPP-v1.20.4-Windows-x64.zip';
let savedArchive: string | null = null;
const readSavedPackage = fn<Ppsspp['readSavedPackage']>(async () => savedArchive);
const choosePackage = fn<Ppsspp['choosePackage']>(async () => portableZip);
const checkHomebrew = fn<Ppsspp['checkHomebrew']>(async () => ({
  homebrewSha256: sourceSha256,
}));
const chooseAndSavePackage = fn<Ppsspp['chooseAndSavePackage']>(async () => {
  savedArchive = portableZip;
  return savedArchive;
});
const sessionDetails = {
  version: 'v1.20.4',
  packageSha256: 'a'.repeat(64),
  homebrewSha256: sourceSha256,
  exitCode: 0,
};
const play = fn<Ppsspp['play']>(async () => ({
  state: 'returned',
  receipt: { completed: true, cleanupPending: false, session: sessionDetails },
}));
const client: ApplicationClient = {
  ...baseClient,
  environment: 'fixture',
  ppssppPlay: { play, readSavedPackage, choosePackage, chooseAndSavePackage, checkHomebrew },
  readCapabilities: async () => ({
    ...(await baseClient.readCapabilities()),
    localInventory: true,
    ppssppHomebrewPlay: true,
    ppssppPackage: 'portable_zip',
  }),
};
const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', client },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const findReview = () => screen.findByRole('dialog', { name: 'Review PPSSPP launch' });
async function startReviewed(user: { click(element: Element): Promise<void> }) {
  const review = await findReview();
  await user.click(within(review).getByRole('button', { name: 'Start PPSSPP' }));
  await waitFor(() => expect(review).not.toBeInTheDocument());
}

export const PlayPspHomebrewAfterChoosingAnotherZip: Story = {
  beforeEach: () => {
    savedArchive = null;
    readSavedPackage.mockReset();
    choosePackage.mockReset();
    play.mockReset();
    play.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_emulator_installation',
        message: 'Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const openDetails = async () => {
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
      return canvas.findByRole('button', { name: 'Choose PPSSPP and review' });
    };
    const button = await openDetails();
    button.focus();
    choosePackage.mockResolvedValueOnce(null);
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(button).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(choosePackage).toHaveBeenCalledWith('portable_zip');
    await expect(screen.queryByRole('dialog', { name: 'Review PPSSPP launch' })).toBeNull();
    await expect(play).not.toHaveBeenCalled();

    const invalidZip = 'C:\\Fixtures\\Other.zip';
    choosePackage.mockResolvedValueOnce(invalidZip);
    await userEvent.keyboard('{Enter}');
    const review = within(await findReview());
    await expect(review.getByText(invalidZip)).toBeVisible();
    await expect(review.getByText(fileName)).toBeVisible();
    await expect(play).not.toHaveBeenCalled();
    await startReviewed(userEvent);
    await expect(
      await canvas.findByText('Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.', {
        selector: '[role="status"]',
      }),
    ).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256, invalidZip);
    await expect(button).toHaveFocus();

    let returnFromPpsspp = () => {};
    play.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          returnFromPpsspp = () =>
            resolve({
              state: 'returned',
              receipt: { completed: true, cleanupPending: true, session: sessionDetails },
            });
        }),
    );
    let reopened: HTMLElement;
    try {
      await userEvent.keyboard('{Enter}');
      await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
      await startReviewed(userEvent);
      await expect(await canvas.findByText('Close PPSSPP when you finish playing.')).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      reopened = await openDetails();
      await expect(reopened).toHaveAttribute('aria-disabled', 'true');
      reopened.focus();
    } finally {
      returnFromPpsspp();
    }
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(
      canvas.getByText('RAbbitDen could not confirm cleanup of all temporary session files.'),
    ).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256, portableZip);
    await expect(savedArchive).toBeNull();
    await expect(reopened).toHaveFocus();
  },
};

export const SaveOnePpssppArchiveAndPlayFromLibrary: Story = {
  beforeEach: () => {
    savedArchive = null;
    readSavedPackage.mockReset();
    play.mockReset();
    chooseAndSavePackage.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const openDetails = async () => {
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
    };
    await openDetails();
    const setup = await canvas.findByRole('link', { name: 'Set up PPSSPP' });
    setup.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: 'PPSSPP setup' })).toHaveFocus();
    await expect(await canvas.findByText('No ZIP saved')).toBeVisible();
    const choose = canvas.getByRole('button', { name: 'Choose PPSSPP ZIP' });
    await userEvent.click(choose);
    await expect(await canvas.findByText('PPSSPP archive saved on this device.')).toBeVisible();
    await expect(canvas.getByText(portableZip)).toBeVisible();
    await expect(choose).toHaveFocus();

    chooseAndSavePackage.mockResolvedValueOnce(null);
    await userEvent.click(choose);
    await expect(canvas.getByText(portableZip)).toBeVisible();
    chooseAndSavePackage.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_emulator_installation',
        message: 'The chosen archive could not be verified.',
      }),
    );
    await userEvent.click(choose);
    await expect(
      await canvas.findByText('The chosen archive could not be verified.'),
    ).toBeVisible();
    await expect(canvas.getByText(portableZip)).toBeVisible();

    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await openDetails();
    const start = await canvas.findByRole('button', { name: /^Play$/ });
    let finishPlay = () => {};
    play.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishPlay = () =>
            resolve({
              state: 'returned',
              receipt: { completed: true, cleanupPending: true, session: sessionDetails },
            });
        }),
    );
    start.focus();
    try {
      await userEvent.keyboard('{Enter}');
      const review = await findReview();
      await expect(within(review).getByText(portableZip)).toBeVisible();
      await expect(within(review).getByText('Tracking off')).toBeVisible();
      await expect(within(review).getByText('Start fresh and discard save changes')).toBeVisible();
      const back = within(review).getByRole('button', { name: 'Back' });
      await expect(back).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await waitFor(() => expect(review).not.toBeInTheDocument());
      await expect(start).toHaveFocus();
      await expect(play).not.toHaveBeenCalled();

      await userEvent.keyboard('{Enter}');
      await startReviewed(userEvent);
      await expect(await canvas.findByText('Close PPSSPP when you finish playing.')).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: 'PPSSPP setup' }));
      const replacementZip = 'C:\\Fixtures\\Replacement PPSSPP.zip';
      chooseAndSavePackage.mockImplementationOnce(async () => {
        savedArchive = replacementZip;
        return replacementZip;
      });
      await userEvent.click(await canvas.findByRole('button', { name: 'Choose PPSSPP ZIP' }));
      await expect(await canvas.findByText(replacementZip)).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
      await openDetails();
    } finally {
      finishPlay();
    }
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(
      canvas.getByText('RAbbitDen could not confirm cleanup of all temporary session files.'),
    ).toBeVisible();
    await expect(play).toHaveBeenCalledTimes(1);
    await expect(play).toHaveBeenCalledWith(copyId, sourceSha256, portableZip);
  },
};

export const KeepRefusalWhenSavedPackageChangesDuringReview: Story = {
  beforeEach: () => {
    savedArchive = null;
    readSavedPackage.mockReset();
    choosePackage.mockReset();
    play.mockReset();
    play.mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_emulator_installation',
        message: 'The reviewed PPSSPP ZIP could not be verified.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
    );
    const originalAction = await canvas.findByRole('button', { name: 'Choose PPSSPP and review' });
    await userEvent.click(originalAction);
    await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
    const replacement = 'C:\\Fixtures\\New saved PPSSPP.zip';
    savedArchive = replacement;
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByText('Play', { selector: 'button' })).toBe(originalAction);
      await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
      await startReviewed(userEvent);
      await expect(play).toHaveBeenCalledWith(copyId, sourceSha256, portableZip);
      await expect(
        await canvas.findByText('The reviewed PPSSPP ZIP could not be verified.'),
      ).toBeVisible();
      await expect(originalAction).toHaveFocus();
      await userEvent.keyboard('{Enter}');
      await expect(within(await findReview()).getByText(replacement)).toBeVisible();
      await expect(play).toHaveBeenCalledTimes(1);
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

export const ReloadPpssppSetupAfterFailedRead: Story = {
  beforeEach: () => {
    savedArchive = portableZip;
    readSavedPackage.mockReset();
    readSavedPackage.mockRejectedValue(new Error('Emulator setup is temporarily unavailable.'));
    choosePackage.mockReset();
    choosePackage.mockResolvedValueOnce(null);
    play.mockReset();
  },
  play: async ({ canvas, userEvent }) => {
    const openDetails = async () => {
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
    };
    await openDetails();
    await expect(await canvas.findByText(/Could not read the saved PPSSPP ZIP/)).toBeVisible();
    const chooseForThisSession = canvas.getByRole('button', { name: 'Choose PPSSPP and review' });
    await userEvent.click(chooseForThisSession);
    await waitFor(() => expect(chooseForThisSession).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(screen.queryByRole('dialog', { name: 'Review PPSSPP launch' })).toBeNull();
    await expect(play).not.toHaveBeenCalled();
    await userEvent.click(chooseForThisSession);
    await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
    await userEvent.click(within(await findReview()).getByRole('button', { name: 'Back' }));
    await waitFor(() => expect(chooseForThisSession).toHaveFocus());
    await userEvent.click(canvas.getByRole('link', { name: 'PPSSPP setup' }));
    await expect(await canvas.findByText(/Could not read the saved PPSSPP ZIP/)).toBeVisible();
    await expect(canvas.queryByText('No ZIP saved')).not.toBeInTheDocument();

    readSavedPackage.mockResolvedValueOnce(portableZip);
    const reload = canvas.getByRole('button', { name: 'Reload saved ZIP' });
    await userEvent.click(reload);
    await expect(await canvas.findByText(portableZip)).toBeVisible();
    await expect(reload).toHaveFocus();

    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await openDetails();
    await expect(await canvas.findByText(/Could not reload the saved PPSSPP ZIP/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: /^Play$/ }));
    await startReviewed(userEvent);
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenCalledWith(copyId, sourceSha256, portableZip);
  },
};

export const RecoverWithASessionOnlyPackageAfterTheSavedPackageMoves: Story = {
  beforeEach: () => {
    savedArchive = portableZip;
    readSavedPackage.mockReset();
    choosePackage.mockReset();
    chooseAndSavePackage.mockClear();
    play.mockReset();
    play.mockRejectedValueOnce(
      new ApplicationError({
        code: 'filesystem_error',
        message: 'The saved PPSSPP ZIP could not be opened.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const movedZip = 'C:\\Fixtures\\Moved PPSSPP.zip';
    choosePackage.mockResolvedValue(movedZip);
    await userEvent.click(
      await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Play' }));
    await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
    await startReviewed(userEvent);
    await expect(
      await canvas.findByText('The saved PPSSPP ZIP could not be opened.'),
    ).toBeVisible();

    const choose = canvas.getByRole('button', { name: 'Choose PPSSPP for this session' });
    choose.focus();
    await userEvent.keyboard('{Enter}');
    await expect(within(await findReview()).getByText(movedZip)).toBeVisible();
    await expect(play).toHaveBeenCalledTimes(1);
    await userEvent.click(within(await findReview()).getByRole('button', { name: 'Back' }));
    await waitFor(() => expect(choose).toHaveFocus());
    await userEvent.keyboard('{Enter}');
    await expect(within(await findReview()).getByText(movedZip)).toBeVisible();
    await startReviewed(userEvent);
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256, movedZip);
    await expect(chooseAndSavePackage).not.toHaveBeenCalled();

    const pickerError = 'The PPSSPP package picker could not open.';
    choosePackage.mockRejectedValueOnce(new Error(pickerError));
    await userEvent.click(choose);
    await expect(await canvas.findByText(pickerError)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Play' }));
    await expect(within(await findReview()).getByText(portableZip)).toBeVisible();
    await startReviewed(userEvent);
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(canvas.queryByText(pickerError)).not.toBeInTheDocument();
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256, portableZip);

    await userEvent.click(choose);
    const review = await findReview();
    savedArchive = null;
    try {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      const fallback = await canvas.findByText('Choose PPSSPP and review', { selector: 'button' });
      await expect(choose).not.toBeInTheDocument();
      await expect(within(review).getByText(movedZip)).toBeVisible();
      await userEvent.click(within(review).getByRole('button', { name: 'Back' }));
      await waitFor(() => expect(fallback).toHaveFocus());
    } finally {
      focusManager.setFocused(undefined);
    }
  },
};

const appImage = '/fixtures/PPSSPP-v1.20.4-Linux-x64.AppImage';

export const SaveLinuxAppImageAndPlayFromLibrary: Story = {
  args: {
    client: {
      ...client,
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        ppssppPackage: 'app_image',
      }),
    },
  },
  beforeEach: () => {
    savedArchive = null;
    readSavedPackage.mockReset();
    chooseAndSavePackage.mockReset();
    play.mockReset();
    chooseAndSavePackage.mockImplementationOnce(async () => {
      savedArchive = appImage;
      return appImage;
    });
  },
  play: async ({ canvas, userEvent }) => {
    const openDetails = async () => {
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
    };
    await openDetails();
    await userEvent.click(await canvas.findByRole('link', { name: 'Set up PPSSPP' }));
    const choose = await canvas.findByRole('button', { name: 'Choose PPSSPP AppImage' });
    await expect(choose).toBeVisible();
    await expect(canvas.getByText('No AppImage saved')).toBeVisible();
    await userEvent.click(choose);
    await expect(await canvas.findByText(appImage)).toBeVisible();
    await expect(chooseAndSavePackage).toHaveBeenCalledWith('app_image');
    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await openDetails();
    await userEvent.click(await canvas.findByRole('button', { name: /^Play$/ }));
    await startReviewed(userEvent);
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenCalledWith(copyId, sourceSha256, appImage);
    const details = canvas.getByText('Session details', { selector: 'summary' });
    const receipt = details.closest('details');
    if (!receipt) throw new Error('Expected the session details disclosure');
    const evidence = within(receipt);
    await expect(evidence.getByText(sessionDetails.packageSha256)).not.toBeVisible();
    await userEvent.click(details);
    await expect(details).toHaveFocus();
    await expect(evidence.getByText(sessionDetails.version)).toBeVisible();
    await expect(evidence.getByText(sessionDetails.packageSha256)).toBeVisible();
    await expect(evidence.getByText(sessionDetails.homebrewSha256)).toBeVisible();
    await expect(evidence.getByText('Process exit code')).toBeVisible();
    await expect(evidence.getByText('0', { selector: 'dd' })).toBeVisible();

    play.mockResolvedValueOnce({
      state: 'returned',
      receipt: {
        completed: false,
        cleanupPending: false,
        session: { ...sessionDetails, exitCode: null },
      },
    });
    const start = () => canvas.getByRole('button', { name: /^Play$/ });
    await userEvent.click(start());
    await startReviewed(userEvent);
    await expect(
      await canvas.findByText(
        'RAbbitDen could not confirm that PPSSPP started this game and closed normally.',
      ),
    ).toBeVisible();
    await expect(canvas.queryByText('Process exit code')).not.toBeInTheDocument();
    await expect(canvas.getByText('Session details', { selector: 'summary' })).toBeInTheDocument();

    play.mockResolvedValueOnce({ state: 'unavailable' });
    await userEvent.click(start());
    await startReviewed(userEvent);
    await expect(
      await canvas.findByText('Temporary PPSSPP play is unavailable on this device.'),
    ).toBeVisible();
    await expect(
      canvas.queryByText('Session details', { selector: 'summary' }),
    ).not.toBeInTheDocument();
  },
};

export const CheckPspHomebrewWithoutStartingIt: Story = {
  args: {
    client: {
      ...client,
      reviewDiscPbp: async () => null,
    },
  },
  beforeEach: () => {
    savedArchive = null;
    readSavedPackage.mockReset();
    checkHomebrew.mockReset();
    play.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
    );
    const check = await canvas.findByRole('button', { name: 'Check PSP homebrew' });
    await expect(
      canvas.getByRole('button', { name: 'Review PlayStation disc layout' }),
    ).toBeVisible();
    await userEvent.click(check);
    await expect(await canvas.findByText('PSP homebrew checked.')).toBeVisible();
    await expect(canvas.getByText('Checked homebrew SHA-256')).toBeVisible();
    await expect(checkHomebrew).toHaveBeenCalledWith(copyId, sourceSha256);
    await expect(check).toHaveFocus();
    await expect(
      canvas.queryByRole('button', { name: 'Review PlayStation disc layout' }),
    ).not.toBeInTheDocument();
    await expect(canvas.getByRole('button', { name: 'Choose PPSSPP and review' })).toBeVisible();
    await expect(play).not.toHaveBeenCalled();

    let declineCheck: (() => void) | undefined;
    checkHomebrew.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          declineCheck = () =>
            reject(
              new ApplicationError({
                code: 'library_changed',
                message: 'Selection no longer matches',
              }),
            );
        }),
    );
    await userEvent.click(check);
    try {
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
      await userEvent.click(
        await canvas.findByRole('button', { name: (label) => label.startsWith(fileName) }),
      );
      await expect(
        await canvas.findByRole('button', { name: 'Checking PSP homebrew…' }),
      ).toHaveAttribute('aria-disabled', 'true');
    } finally {
      declineCheck?.();
    }
    await expect(
      await canvas.findByText('This copy changed. Scan its folder and select the copy again.'),
    ).toBeVisible();
    await expect(canvas.queryByText('PSP homebrew checked.')).not.toBeInTheDocument();
    await expect(
      canvas.getByRole('button', { name: 'Review PlayStation disc layout' }),
    ).toBeVisible();
    await expect(play).not.toHaveBeenCalled();
  },
};

export const PlayHomebrewFromALibraryZip: Story = {
  args: {
    client: {
      ...client,
      retroAchievements: {
        read: async (id, systemId) => ({
          identity: { copyId: id, systemId, observation: null, state: 'unobserved' },
          ownership: { state: 'hash_unavailable' },
        }),
        readSavedGame: async () => null,
        check: async () => {
          throw new Error('The cartridge check was not requested in this story.');
        },
        readProgress: async () => null,
        readAchievementDates: unavailableAchievementDates,
        refreshProgress: async () => {},
      },
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        ppssppPackage: 'app_image',
      }),
    },
  },
  beforeEach: () => {
    savedArchive = appImage;
    readSavedPackage.mockReset();
    checkHomebrew.mockReset();
    play.mockReset();
    checkHomebrew.mockResolvedValueOnce({
      homebrewSha256: sourceSha256,
      archiveSha256: zipSha256,
    });
    play.mockResolvedValueOnce({
      state: 'returned',
      receipt: {
        completed: true,
        cleanupPending: false,
        session: { ...sessionDetails, archiveSha256: zipSha256 },
      },
    });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: (label) => label.startsWith(zipName) }),
    );
    await expect(canvas.getByRole('combobox', { name: 'Cartridge system' })).toBeVisible();
    const summary = canvas.getByText('PSP homebrew in ZIP', { selector: 'summary' });
    await expect(
      canvas.queryByRole('button', { name: 'Check PSP homebrew' }),
    ).not.toBeInTheDocument();
    await userEvent.click(summary);
    await userEvent.click(await canvas.findByRole('button', { name: 'Check PSP homebrew' }));
    await expect(await canvas.findByText('PSP homebrew checked.')).toBeVisible();
    const disclosure = summary.closest('details');
    if (!disclosure) throw new Error('Expected the PSP homebrew ZIP disclosure');
    const zip = within(disclosure);
    await expect(zip.getByText(zipSha256)).toBeVisible();
    await expect(zip.getByText(sourceSha256)).toBeVisible();
    await expect(checkHomebrew).toHaveBeenCalledWith(zipCopyId, zipSha256);
    await expect(play).not.toHaveBeenCalled();

    await userEvent.click(zip.getByRole('button', { name: 'Play' }));
    const review = within(await findReview());
    await expect(review.getByText(zipName)).toBeVisible();
    await userEvent.click(review.getByText('Copy details', { selector: 'summary' }));
    await expect(review.getByText(zipSha256)).toBeVisible();
    await expect(review.queryByText(sourceSha256)).not.toBeInTheDocument();
    await expect(play).not.toHaveBeenCalled();
    await startReviewed(userEvent);
    await expect(await zip.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenCalledWith(zipCopyId, zipSha256, appImage);
    const details = zip.getByText('Session details', { selector: 'summary' });
    await userEvent.click(details);
    const receipt = details.closest('details');
    if (!receipt) throw new Error('Expected the PPSSPP session disclosure');
    const facts = within(receipt);
    await expect(facts.getByText(zipSha256)).toBeVisible();
    await expect(facts.getByText(sourceSha256)).toBeVisible();
    await expect(facts.getByText(sessionDetails.packageSha256)).toBeVisible();
  },
};
