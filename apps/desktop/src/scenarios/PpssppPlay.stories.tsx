import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { type ApplicationClient, createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';

const fileName = 'Synthetic PSP homebrew.pbp';
const copyId = 'sample-psp';
const sourceSha256 = 'e'.repeat(64);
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
const baseClient = createFixtureClient('fixture-ppsspp', snapshot, true);
type Ppsspp = NonNullable<ApplicationClient['ppssppPlay']>;
const portableZip = 'C:\\Fixtures\\PPSSPP-v1.20.4-Windows-x64.zip';
let savedArchive: string | null = null;
const readSavedArchive = fn<Ppsspp['readSavedArchive']>(async () => savedArchive);
const chooseAndSaveArchive = fn<Ppsspp['chooseAndSaveArchive']>(async () => {
  savedArchive = portableZip;
  return savedArchive;
});
const play = fn<Ppsspp['play']>(async () => ({
  state: 'returned',
  receipt: { completed: true, cleanupPending: false },
}));
const client: ApplicationClient = {
  ...baseClient,
  environment: 'fixture',
  ppssppPlay: { play, readSavedArchive, chooseAndSaveArchive },
  readCapabilities: async () => ({
    ...(await baseClient.readCapabilities()),
    localInventory: true,
    ppssppHomebrewPlay: true,
  }),
};
const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', client },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const PlayPspHomebrewAfterChoosingAnotherZip: Story = {
  beforeEach: () => {
    savedArchive = null;
    readSavedArchive.mockReset();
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
      return canvas.findByRole('button', { name: 'Play PSP homebrew' });
    };
    const button = await openDetails();
    button.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.', {
        selector: '[role="status"]',
      }),
    ).toBeVisible();
    await expect(button).toHaveFocus();

    let returnFromPpsspp = () => {};
    play.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          returnFromPpsspp = () =>
            resolve({
              state: 'returned',
              receipt: { completed: true, cleanupPending: true },
            });
        }),
    );
    let reopened: HTMLElement;
    try {
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText('Choose a ZIP, then close PPSSPP when you finish playing.'),
      ).toBeVisible();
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
    await expect(play).toHaveBeenLastCalledWith(copyId, sourceSha256, null);
    await expect(reopened).toHaveFocus();
  },
};

export const SaveOnePpssppArchiveAndPlayFromLibrary: Story = {
  beforeEach: () => {
    savedArchive = null;
    readSavedArchive.mockReset();
    play.mockReset();
    chooseAndSaveArchive.mockReset();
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

    chooseAndSaveArchive.mockResolvedValueOnce(null);
    await userEvent.click(choose);
    await expect(canvas.getByText(portableZip)).toBeVisible();
    chooseAndSaveArchive.mockRejectedValueOnce(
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
              receipt: { completed: true, cleanupPending: true },
            });
        }),
    );
    start.focus();
    try {
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Close PPSSPP when you finish playing.')).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: 'PPSSPP setup' }));
      const replacementZip = 'C:\\Fixtures\\Replacement PPSSPP.zip';
      chooseAndSaveArchive.mockImplementationOnce(async () => {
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

export const ReloadPpssppSetupAfterFailedRead: Story = {
  beforeEach: () => {
    savedArchive = portableZip;
    readSavedArchive.mockReset();
    readSavedArchive.mockRejectedValue(new Error('Emulator setup is temporarily unavailable.'));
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
    await expect(canvas.getByRole('button', { name: 'Play PSP homebrew' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(canvas.getByRole('link', { name: 'PPSSPP setup' }));
    await expect(await canvas.findByText(/Could not read the saved PPSSPP ZIP/)).toBeVisible();
    await expect(canvas.queryByText('No ZIP saved')).not.toBeInTheDocument();

    readSavedArchive.mockResolvedValueOnce(portableZip);
    const reload = canvas.getByRole('button', { name: 'Reload saved ZIP' });
    await userEvent.click(reload);
    await expect(await canvas.findByText(portableZip)).toBeVisible();
    await expect(reload).toHaveFocus();

    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await openDetails();
    await expect(await canvas.findByText(/Could not reload the saved PPSSPP ZIP/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: /^Play$/ }));
    await expect(await canvas.findByText('PPSSPP started this game and closed.')).toBeVisible();
    await expect(play).toHaveBeenCalledWith(copyId, sourceSha256, portableZip);
  },
};
