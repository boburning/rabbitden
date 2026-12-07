import type { Meta, StoryObj } from '@storybook/react-vite';
import { focusManager, onlineManager } from '@tanstack/react-query';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { NES_FAMICOM_SYSTEM_ID } from '../lib/library-queries';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const base = createFixtureClient('scenario-android-library', emptyLibrary);
const rootId = 'fixture-android-folder';
const secondRootId = 'fixture-android-archive';
let retained = false;
let revision = 0;
let firstPageRead: Promise<void> | undefined;
let checkRevision = 0;
let rescanned = false;
let showHashPages = false;
let importedHashPage = false;
const pickFolder = fn(async () => {
  retained = true;
  revision += 1;
  return rootId;
});
type Inventory = NonNullable<ApplicationClient['androidInventory']>;
const reconnectFolder = fn<Inventory['reconnectFolder']>(async (id) => {
  retained = true;
  revision += 1;
  return id;
});
const rescanFolder = fn<Inventory['rescanFolder']>(async (id) => {
  revision += 1;
  checkRevision += 1;
  rescanned = true;
  return id;
});
let lastCheck: Awaited<ReturnType<Inventory['readNesCheck']>> = null;
const checkNes = fn<Inventory['checkNes']>(async () => {
  checkRevision += 1;
  lastCheck = {
    copyId: 'fixture-copy',
    systemId: NES_FAMICOM_SYSTEM_ID,
    state: 'unknown',
    observation: {
      raHash: 'b'.repeat(32),
      fileSha256: 'a'.repeat(64),
      observedAt: '2026-12-04T12:00:01Z',
      engineVersion: 'fixture',
      readerVersion: 'fixture',
      validatorVersion: 'fixture',
    },
  };
  return { state: 'checked' };
});
const importHashPage = fn<Inventory['importHashPage']>(async (_folder, document) => {
  if (document[0] !== 69)
    return { state: 'refused', reason: 'Save the hash page while signed out' };
  const updated = !importedHashPage;
  if (updated) checkRevision += 1;
  importedHashPage = true;
  return { state: 'imported', pageGameId: 73, updated };
});
const openPspInPpsspp = fn<Inventory['openPspInPpsspp']>(async () => ({
  state: 'emulator_unavailable',
}));
const exportPsp = fn<Inventory['exportPsp']>(async () => ({ state: 'cancelled' }));
const exportNes = fn<Inventory['exportNes']>(async () => ({ state: 'cancelled' }));
const pspSha256 = '1'.repeat(64);
const checkPspHomebrew = fn<Inventory['checkPspHomebrew']>(async (_folder, document) =>
  document[0] === 72
    ? { state: 'verified', copyId: 'psp-homebrew-copy', sha256: pspSha256, sizeBytes: 92 }
    : { state: 'unsupported_package' },
);
const client = {
  ...base,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await base.readCapabilities()),
    localInventory: false,
    androidLibrary: true,
  }),
  androidInventory: {
    folders: async () => [
      {
        id: rootId,
        displayName: 'Games',
        completedAt: `2026-12-04T12:0${revision}:00Z`,
      },
      {
        id: secondRootId,
        displayName: 'Archive',
        completedAt: '2026-12-04T11:00:00Z',
      },
    ],
    folderAccess: async () => retained,
    files: async (folderId: string, cursor: string | null) => {
      const prefix = `${checkRevision}:`;
      if (cursor && !cursor.startsWith(prefix))
        throw new ApplicationError({ code: 'library_changed', message: 'Inventory changed.' });
      const page = cursor?.slice(prefix.length);
      if (folderId === secondRootId) {
        if (cursor)
          throw new ApplicationError({
            code: 'invalid_library_page',
            message: 'This page belongs to another folder.',
          });
        return {
          files: [{ documentId: [68], displayName: 'Archived Game.nes', declaredSize: null }],
          nextCursor: null,
        };
      }
      if (page === 'last')
        return {
          files: [{ documentId: [67], displayName: 'Rainy Day Game.nes', declaredSize: null }],
          nextCursor: null,
        };
      if (page === 'middle')
        return {
          files: [{ documentId: [66], displayName: 'Weekend Game.nes', declaredSize: null }],
          nextCursor: `${prefix}last`,
        };
      await firstPageRead;
      return {
        files: [
          { documentId: [65], displayName: 'Evening Game.nes', declaredSize: '16384' },
          ...(rescanned
            ? [{ documentId: [71], displayName: 'New Game.nes', declaredSize: '16384' }]
            : []),
          ...(showHashPages
            ? [
                { documentId: [69], displayName: 'Supported.html', declaredSize: '410' },
                { documentId: [70], displayName: 'Signed in.htm', declaredSize: '423' },
              ]
            : []),
        ],
        nextCursor: `${prefix}middle`,
      };
    },
    pickFolder,
    reconnectFolder,
    rescanFolder,
    checkNes,
    checkPspHomebrew,
    readNesCheck: async () =>
      importedHashPage && lastCheck
        ? {
            ...lastCheck,
            state: 'listed_compatible' as const,
            listing: {
              title: 'Synthetic Android cartridge',
              pageGameId: 73,
              sourceUrl: 'https://retroachievements.org/game/73/hashes',
              capturedAt: '2026-01-01T14:30:00Z',
              captureSha256: 'c'.repeat(64),
              labels: [],
            },
          }
        : lastCheck,
    importHashPage,
    exportNes,
    exportPsp,
    openPspInPpsspp,
  },
} satisfies ApplicationClient;

export const CheckARetainedPspHomebrewPackage: Story = {
  args: {
    client: {
      ...client,
      androidInventory: {
        ...client.androidInventory,
        files: async () => ({
          files: [
            { documentId: [72], displayName: 'Homebrew.PBP', declaredSize: '92' },
            { documentId: [73], displayName: 'Unsupported.pbp', declaredSize: '92' },
          ],
          nextCursor: null,
        }),
      },
    },
  },
  beforeEach: () => {
    retained = true;
    checkPspHomebrew.mockClear();
    exportPsp.mockClear();
    openPspInPpsspp.mockClear();
    return () => {
      retained = false;
    };
  },
  play: async ({ canvas, userEvent }) => {
    const unsupported = await canvas.findByRole('button', {
      name: 'PSP package check for Unsupported.pbp',
    });
    await userEvent.click(unsupported);
    await userEvent.click(canvas.getByRole('button', { name: 'Check PSP package' }));
    await expect(await canvas.findByText(/Choose a PBP with a PSP ELF32 executable/)).toBeVisible();
    await expect(checkPspHomebrew).toHaveBeenLastCalledWith(rootId, [73]);
    await userEvent.click(canvas.getByRole('button', { name: 'Close package check' }));
    await expect(unsupported).toHaveFocus();

    await userEvent.click(
      canvas.getByRole('button', { name: 'PSP package check for Homebrew.PBP' }),
    );
    const check = canvas.getByRole('button', { name: 'Check PSP package' });
    await userEvent.click(check);
    await expect(await canvas.findByText('PSP homebrew package verified.')).toBeVisible();
    await expect(canvas.getByText(pspSha256)).toBeVisible();
    await expect(checkPspHomebrew).toHaveBeenLastCalledWith(rootId, [72]);
    await expect(check).toHaveFocus();

    const save = canvas.getByRole('button', { name: 'Save separate PSP copy' });
    await userEvent.click(save);
    await expect(exportPsp).toHaveBeenLastCalledWith({
      rootId,
      documentId: [72],
      sourceSha256: pspSha256,
    });
    await expect(save).toHaveFocus();
    await expect(canvas.queryByText(/Saved verified copy/)).not.toBeInTheDocument();

    exportPsp.mockResolvedValueOnce({ state: 'copy_changed' });
    await userEvent.click(save);
    await expect(await canvas.findByText(/The package changed/)).toBeVisible();
    await expect(canvas.queryByText('PSP homebrew package verified.')).not.toBeInTheDocument();
    await expect(canvas.queryByText(pspSha256)).not.toBeInTheDocument();
    await expect(save).toHaveAttribute('aria-disabled', 'true');
    await expect(save).toHaveFocus();
    await userEvent.click(check);
    await expect(await canvas.findByText('PSP homebrew package verified.')).toBeVisible();
    exportPsp.mockResolvedValueOnce({
      state: 'exported',
      displayName: 'RAbbitDen-01234567.pbp',
      sizeBytes: 92,
      sha256: pspSha256,
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Save separate PSP copy' }));
    await expect(
      await canvas.findByText(/Saved verified copy RAbbitDen-01234567.pbp/),
    ).toBeVisible();

    const openPsp = canvas.getByRole('button', { name: 'Open in PPSSPP' });
    await userEvent.click(openPsp);
    await expect(await canvas.findByText(/Install the official PPSSPP 1.20.4/)).toBeVisible();
    openPspInPpsspp.mockResolvedValueOnce({ state: 'handoff_requested' });
    await userEvent.click(openPsp);
    await expect(await canvas.findByText('Sent the verified package to PPSSPP.')).toBeVisible();
    await expect(openPspInPpsspp).toHaveBeenLastCalledWith({
      rootId,
      documentId: [72],
      sourceSha256: pspSha256,
    });
    await expect(openPsp).toHaveFocus();
  },
};

const rescanFolderAccess = fn<Inventory['folderAccess']>();
const readRescanFolders = fn(client.androidInventory.folders);

export const RescanARetainedFolder: Story = {
  args: {
    client: {
      ...client,
      androidInventory: {
        ...client.androidInventory,
        folderAccess: rescanFolderAccess,
        folders: readRescanFolders,
      },
    },
  },
  beforeEach: () => {
    retained = true;
    rescanned = false;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    rescanFolder.mockClear();
    pickFolder.mockClear();
    rescanFolderAccess.mockReset().mockResolvedValue(true);
    readRescanFolders.mockClear();
    return () => {
      rescanned = false;
      focusManager.setFocused(undefined);
    };
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    const rescan = await canvas.findByRole('button', { name: 'Rescan folder' });
    await userEvent.click(rescan);
    await expect(await canvas.findByText('Folder rescanned.')).toBeVisible();
    await expect(await canvas.findByText('New Game.nes')).toBeVisible();
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveValue(rootId);
    await expect(rescanFolder).toHaveBeenCalledWith(rootId);
    await expect(pickFolder).not.toHaveBeenCalled();
    let finishScan: (error?: Error) => void = () => {};
    const scan = new Promise<string | null>((resolve, reject) => {
      finishScan = (error) => {
        if (error) reject(error);
        else resolve(null);
      };
    });
    let finishAccess = () => {};
    const movedFolder = new Promise<boolean>((resolve) => {
      finishAccess = () => resolve(false);
    });
    rescanFolder.mockReturnValueOnce(scan);
    let providerBusy = false;
    rescanFolderAccess.mockImplementation(async (id) => {
      if (id !== rootId) return true;
      if (providerBusy) throw new Error('Could not check Android folder access.');
      providerBusy = true;
      try {
        return await movedFolder;
      } finally {
        providerBusy = false;
      }
    });
    try {
      await userEvent.click(rescan);
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
      const readsAtResume = readRescanFolders.mock.calls.length;
      const checksAtResume = rescanFolderAccess.mock.calls.length;
      finishScan(new Error('Could not rescan the Android folder.'));
      await waitFor(() =>
        expect(readRescanFolders.mock.calls.length).toBeGreaterThan(readsAtResume),
      );
      await expect(rescanFolderAccess).toHaveBeenCalledTimes(checksAtResume);
    } finally {
      finishScan();
      finishAccess();
    }
    await expect(await canvas.findByText('Could not rescan the Android folder.')).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Reconnect folder' })).toBeVisible();
    await expect(await canvas.findByText('New Game.nes')).toBeVisible();
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Folder' }), secondRootId);
    await expect(await canvas.findByText('Archived Game.nes')).toBeVisible();
    await expect(
      canvas.queryByText('Could not rescan the Android folder.'),
    ).not.toBeInTheDocument();
  },
};

const checkFolderAccess = fn<Inventory['folderAccess']>();
let failAccessCheck: (() => void) | undefined;
let confirmAccess: (() => void) | undefined;

export const RetryFolderAccessWithSavedFiles: Story = {
  args: {
    client: {
      ...client,
      androidInventory: { ...client.androidInventory, folderAccess: checkFolderAccess },
    },
  },
  beforeEach: () => {
    rescanned = false;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    checkFolderAccess.mockReset();
    checkFolderAccess.mockImplementationOnce(
      () =>
        new Promise<boolean>((_, reject) => {
          failAccessCheck = () =>
            reject(
              new ApplicationError({
                code: 'filesystem_error',
                message: 'Android did not finish checking folder access.',
              }),
            );
        }),
    );
    checkFolderAccess.mockImplementation((id) =>
      id === rootId
        ? new Promise<boolean>((resolve) => {
            confirmAccess = () => resolve(true);
          })
        : Promise.resolve(true),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Rescan folder' })).not.toBeInTheDocument();
    failAccessCheck?.();
    await expect(
      await canvas.findByText('Android did not finish checking folder access.'),
    ).toBeVisible();
    await expect(canvas.getByText('Evening Game.nes')).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Reconnect folder' }),
    ).not.toBeInTheDocument();
    await expect(checkFolderAccess).toHaveBeenCalledTimes(1);

    const retry = canvas.getByRole('button', { name: 'Retry access check' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveFocus();
    await waitFor(() => expect(checkFolderAccess.mock.calls).toEqual([[rootId], [rootId]]));
    confirmAccess?.();

    await expect(await canvas.findByRole('button', { name: 'Rescan folder' })).toBeEnabled();
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveValue(rootId);
    await expect(canvas.getByText('Evening Game.nes')).toBeVisible();

    // TanStack Query keeps the last result while reopening the saved folder.
    const folder = canvas.getByRole('combobox', { name: 'Folder' });
    await userEvent.selectOptions(folder, secondRootId);
    await expect(await canvas.findByText('Archived Game.nes')).toBeVisible();
    await userEvent.selectOptions(folder, rootId);
    await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    const rescan = canvas.getByRole('button', { name: 'Rescan folder' });
    await expect(rescan).toHaveAttribute('aria-disabled', 'true');
    await waitFor(() =>
      expect(checkFolderAccess.mock.calls).toEqual([[rootId], [rootId], [secondRootId], [rootId]]),
    );
    confirmAccess?.();
    await waitFor(() => expect(rescan).not.toHaveAttribute('aria-disabled', 'true'));
  },
};

const checkAddedFolderAccess = fn<Inventory['folderAccess']>();
let finishPreGrantCheck: (() => void) | undefined;

export const RecheckAccessAfterAddingTheSameFolder: Story = {
  args: {
    client: {
      ...client,
      androidInventory: { ...client.androidInventory, folderAccess: checkAddedFolderAccess },
    },
  },
  beforeEach: () => {
    rescanned = false;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    pickFolder.mockClear();
    checkAddedFolderAccess.mockReset().mockResolvedValue(true);
    checkAddedFolderAccess.mockImplementationOnce(
      () =>
        new Promise<boolean>((resolve) => {
          finishPreGrantCheck = () => resolve(false);
        }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
    try {
      await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
      await expect(pickFolder).toHaveBeenCalledTimes(1);
      await expect(canvas.getByText('Opening the folder…')).toBeVisible();
      await expect(checkAddedFolderAccess.mock.calls).toEqual([[rootId]]);
    } finally {
      finishPreGrantCheck?.();
    }
    await expect(await canvas.findByText('Folder ready.')).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Rescan folder' })).toBeEnabled();
    await expect(checkAddedFolderAccess.mock.calls).toEqual([[rootId], [rootId]]);
    await expect(canvas.getByText('Evening Game.nes')).toBeVisible();
  },
};

export const RecheckGrantAfterLeavingAnUnfinishedFolder: Story = {
  ...RecheckAccessAfterAddingTheSameFolder,
  beforeEach: () => {
    rescanned = false;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    pickFolder.mockReset();
    pickFolder.mockImplementationOnce(async () => {
      revision += 1;
      return secondRootId;
    });
    checkAddedFolderAccess.mockReset();
    let providerBusy = true;
    const abandonedFolder = new Promise<boolean>((resolve) => {
      finishPreGrantCheck = () => {
        providerBusy = false;
        resolve(false);
      };
    });
    checkAddedFolderAccess.mockImplementation(async (id) => {
      if (id === rootId) return abandonedFolder;
      if (providerBusy) throw new Error('Could not check Android folder access.');
      return true;
    });
    return () => {
      pickFolder.mockImplementation(async () => {
        retained = true;
        revision += 1;
        return rootId;
      });
    };
  },
  play: async ({ canvas, userEvent }) => {
    try {
      await expect(await canvas.findByText('Checking folder access…')).toBeVisible();
      await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Folder' }), secondRootId);
      await expect(await canvas.findByText('Archived Game.nes')).toBeVisible();
      await expect(await canvas.findByRole('button', { name: 'Retry access check' })).toBeVisible();
      await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
      await expect(pickFolder).toHaveBeenCalledTimes(1);
      await expect(canvas.getByText('Opening the folder…')).toBeVisible();
      await expect(checkAddedFolderAccess.mock.calls).toEqual([[rootId], [secondRootId]]);
    } finally {
      finishPreGrantCheck?.();
    }
    await expect(await canvas.findByText('Folder ready.')).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Rescan folder' })).toBeEnabled();
    await expect(checkAddedFolderAccess.mock.calls).toEqual([
      [rootId],
      [secondRootId],
      [secondRootId],
    ]);
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveValue(secondRootId);
    await expect(canvas.getByText('Archived Game.nes')).toBeVisible();
  },
};

export const BrowseSavedFilesAndReconnect: Story = {
  args: { client },
  beforeEach: () => {
    retained = false;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    pickFolder.mockClear();
    reconnectFolder.mockClear();
    const online = onlineManager.isOnline();
    onlineManager.setOnline(false);
    return () => onlineManager.setOnline(online);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(await canvas.findByText(/Folder access unavailable/)).toBeVisible();
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Weekend Game.nes')).toBeVisible();
    await expect(canvas.queryByText('Evening Game.nes')).not.toBeInTheDocument();
    await expect(next).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Rainy Day Game.nes')).toBeVisible();
    await expect(canvas.queryByText('Weekend Game.nes')).not.toBeInTheDocument();
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await expect(next).toHaveFocus();
    const previous = canvas.getByRole('button', { name: 'Previous page' });
    previous.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Weekend Game.nes')).toBeVisible();
    await expect(canvas.queryByText('Rainy Day Game.nes')).not.toBeInTheDocument();
    let releaseFirstPage: (() => void) | undefined;
    firstPageRead = new Promise<void>((resolve) => {
      releaseFirstPage = resolve;
    });
    try {
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByRole('progressbar', { name: 'Opening the file list' }),
      ).toBeVisible();
      await expect(previous).toHaveFocus();
      await expect(previous).toHaveAttribute('aria-disabled', 'true');
      await expect(canvas.queryByText('Weekend Game.nes')).not.toBeInTheDocument();
    } finally {
      firstPageRead = undefined;
      releaseFirstPage?.();
    }
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(previous).toHaveFocus();
    await expect(canvas.queryByText('Weekend Game.nes')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Weekend Game.nes')).toBeVisible();
    const reconnect = canvas.getByRole('button', { name: 'Reconnect folder' });
    reconnectFolder.mockResolvedValueOnce(null);
    reconnect.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(reconnectFolder).toHaveBeenCalledWith(rootId));
    await waitFor(() => expect(reconnect).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(canvas.getByText('Weekend Game.nes')).toBeVisible();
    reconnectFolder.mockRejectedValueOnce(new Error('Could not reconnect the Android folder.'));
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Could not reconnect the Android folder.')).toBeVisible();
    await expect(canvas.getByText('Weekend Game.nes')).toBeVisible();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Folder reconnected.')).toBeVisible();
    await expect(canvas.queryByText(/Folder access unavailable/)).not.toBeInTheDocument();
    await expect(canvas.getByRole('combobox', { name: 'Folder' })).toHaveValue(rootId);
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(canvas.queryByText('Weekend Game.nes')).not.toBeInTheDocument();
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await expect(pickFolder).not.toHaveBeenCalled();
    await expect(reconnectFolder.mock.calls.map(([id]) => id)).toEqual([rootId, rootId, rootId]);
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Weekend Game.nes')).toBeVisible();
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Folder' }), secondRootId);
    await expect(await canvas.findByText('Archived Game.nes')).toBeVisible();
    await expect(canvas.queryByText('Weekend Game.nes')).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('navigation', { name: 'Library pages' }),
    ).not.toBeInTheDocument();
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Folder' }), rootId);
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
  },
};

export const ImportsRetainedHashPage: Story = {
  args: { client },
  beforeEach: () => {
    retained = true;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    lastCheck = null;
    showHashPages = true;
    importedHashPage = false;
    checkNes.mockClear();
    importHashPage.mockClear();
    exportNes.mockClear();
    return () => {
      showHashPages = false;
      importedHashPage = false;
    };
  },
  play: async ({ canvas, userEvent }) => {
    const cartridge = await canvas.findByRole('button', {
      name: 'File check for Evening Game.nes',
    });
    await userEvent.click(cartridge);
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Check file' }));
    await expect(await canvas.findByText('No match in imported public listings')).toBeVisible();

    const action = canvas.getByRole('button', { name: 'Import hashes for Supported.html' });
    await userEvent.click(action);
    await expect(
      canvas.getByRole('heading', { name: 'Import saved supported hashes' }),
    ).toHaveFocus();
    await userEvent.type(canvas.getByLabelText('Capture date and time (UTC)'), '2026-01-01 14:30');
    await userEvent.click(canvas.getByRole('button', { name: 'Import saved page' }));
    await expect(
      await canvas.findByText('Imported supported hashes for RA game 73.'),
    ).toBeVisible();
    await expect(importHashPage).toHaveBeenCalledWith(rootId, [69], '2026-01-01T14:30:00Z');
    await userEvent.click(canvas.getByRole('button', { name: 'Close hash import' }));
    await expect(action).toHaveFocus();

    await userEvent.click(canvas.getByRole('button', { name: 'Import hashes for Signed in.htm' }));
    await userEvent.type(canvas.getByLabelText('Capture date and time (UTC)'), '2026-01-02 14:30');
    await userEvent.click(canvas.getByRole('button', { name: 'Import saved page' }));
    await expect(await canvas.findByText('Save the hash page while signed out')).toBeVisible();
    await userEvent.click(cartridge);
    await expect(await canvas.findByText('Synthetic Android cartridge')).toBeVisible();
    await expect(canvas.getByText('b'.repeat(32))).toBeVisible();
    await expect(checkNes).toHaveBeenCalledTimes(1);

    const save = canvas.getByRole('button', { name: 'Save separate copy' });
    await userEvent.click(save);
    await expect(canvas.queryByText(/Saved verified copy/)).not.toBeInTheDocument();
    await expect(save).toHaveFocus();
    exportNes.mockResolvedValueOnce({ state: 'copy_changed' });
    await userEvent.click(save);
    await expect(await canvas.findByText(/The cartridge changed/)).toBeVisible();
    exportNes.mockResolvedValueOnce({ state: 'preparation_failed' });
    await userEvent.click(save);
    await expect(
      await canvas.findByText('Could not prepare the cartridge. Try again.'),
    ).toBeVisible();
    exportNes.mockResolvedValueOnce({
      state: 'exported',
      displayName: 'RAbbitDen-deadbeef.nes',
      sizeBytes: 16384,
      sha256: 'a'.repeat(64),
    });
    await userEvent.click(save);
    await expect(
      await canvas.findByText(/Saved verified copy RAbbitDen-deadbeef\.nes/),
    ).toBeVisible();
    await expect(exportNes).toHaveBeenLastCalledWith({
      rootId,
      documentId: [65],
      sourceSha256: 'a'.repeat(64),
      captureSha256: 'c'.repeat(64),
      pageGameId: 73,
    });
    await expect(checkNes).toHaveBeenCalledTimes(1);
  },
};

export const ChangedInventoryReturnsToFirstPage: Story = {
  args: { client, initialEntry: `/library?folder=${rootId}&cursor=expired` },
  beforeEach: () => {
    retained = true;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByText('Evening Game.nes')).toBeVisible();
    await expect(
      canvas.getByText('The library changed. Returned to the first page of the current inventory.'),
    ).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await expect(canvas.getByRole('button', { name: 'Next page' })).not.toHaveAttribute(
      'aria-disabled',
      'true',
    );
  },
};

export const ChecksSelectedNesCartridge: Story = {
  args: { client },
  beforeEach: () => {
    retained = true;
    revision = 0;
    checkRevision = 0;
    firstPageRead = undefined;
    lastCheck = null;
    checkNes.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const details = await canvas.findByRole('button', { name: 'File check for Evening Game.nes' });
    await userEvent.click(details);
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Check file' }));
    await expect(checkNes).toHaveBeenCalledWith(rootId, [65]);
    await expect(await canvas.findByText('No match in imported public listings')).toBeVisible();
    await expect(canvas.getByText('b'.repeat(32))).toBeVisible();
    await expect(canvas.getByText('a'.repeat(64))).toBeVisible();
    await userEvent.click(details);
    await expect(canvas.queryByRole('button', { name: 'Check file' })).not.toBeInTheDocument();
    await userEvent.click(details);
    await expect(await canvas.findByText('b'.repeat(32))).toBeVisible();
    await expect(checkNes).toHaveBeenCalledTimes(1);

    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    const nextDetails = await canvas.findByRole('button', {
      name: 'File check for Weekend Game.nes',
    });
    await userEvent.click(nextDetails);
    const check = canvas.getByRole('button', { name: 'Check file' });
    await userEvent.click(check);
    await expect(
      await canvas.findByText(
        'The library changed. Returned to the first page of the current inventory.',
      ),
    ).toBeVisible();
    await expect(
      canvas.getByRole('button', { name: 'File check for Evening Game.nes' }),
    ).toBeVisible();
    await expect(canvas.getByText('Weekend Game.nes')).toBeVisible();
    await expect(canvas.getByText('b'.repeat(32))).toBeVisible();
    await expect(check).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Close file check' }));
    await expect(
      canvas.queryByRole('region', { name: 'RetroAchievements file check' }),
    ).not.toBeInTheDocument();
    await expect(canvas.getByText('1 file on page 1')).toHaveFocus();
  },
};
