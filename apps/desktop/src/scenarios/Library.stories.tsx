import type { Meta, StoryObj } from '@storybook/react-vite';
import { onlineManager } from '@tanstack/react-query';
import { expect, fn, waitFor, within } from 'storybook/test';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { fixtureLibraryReads } from '../lib/fixture-library';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import {
  createLibraryScenario,
  createPagedLibraryScenario,
  createScanActivityScenario,
  fixtureScanReport,
} from './library-scenarios';

const meta = { title: 'Screens/Library', component: ApplicationScenario } satisfies Meta<
  typeof ApplicationScenario
>;
export default meta;
type Story = StoryObj<typeof meta>;

const verifyPreparedCopy = fn<NonNullable<ApplicationClient['verifyPreparedCopyReceipt']>>();
const receiptLibrary = createLibraryScenario('offline');

export const VerifiesPreparedFileFromReceipt: Story = {
  args: {
    scenario: 'offline',
    client: { ...receiptLibrary, verifyPreparedCopyReceipt: verifyPreparedCopy },
  },
  beforeEach: () => {
    verifyPreparedCopy
      .mockReset()
      .mockResolvedValueOnce({
        candidate: '/example/Portable/Orbit.col',
        verification: { state: 'verified', raHash: '0f757f32a971bddc2018b4de39257f37' },
      })
      .mockResolvedValueOnce(null)
      .mockResolvedValueOnce({
        candidate: '/example/Portable/Orbit.col',
        verification: { state: 'output_changed' },
      })
      .mockResolvedValueOnce({
        candidate: '/example/Portable/Orbit.col',
        verification: {
          state: 'unsupported_cartridge',
          reason: {
            state: 'archive_rejected',
            reason: { kind: 'resourceLimit', resource: 'decodedBytes', limit: '1' },
          },
        },
      });
  },
  play: async ({ canvas, userEvent }) => {
    const action = await canvas.findByRole('button', { name: 'Verify preparation receipt' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    const verified = await canvas.findByText('Orbit.col matches the preparation receipt.');
    await expect(verified).toBeVisible();

    await userEvent.click(action);
    await waitFor(async () => {
      await expect(verifyPreparedCopy).toHaveBeenCalledTimes(2);
      await expect(action).not.toHaveAttribute('aria-disabled', 'true');
    });
    await expect(verified).toBeVisible();

    await userEvent.click(action);
    await expect(
      await canvas.findByText(
        'Couldn’t verify Orbit.col. Its contents or location may have changed.',
      ),
    ).toBeVisible();
    await expect(
      canvas.queryByText('Orbit.col matches the preparation receipt.'),
    ).not.toBeInTheDocument();
    await userEvent.click(action);
    await expect(await canvas.findByText(/exceeded the current read limit/)).toBeVisible();
  },
};

const relinkSnapshot = sampleLibrary();
const exampleCartridge = relinkSnapshot.entries.find(
  (entry) => entry.fileName === 'Pocket Circuit.gb',
);
if (!exampleCartridge) throw new Error('The recovery fixture requires a cartridge.');

type ManualSaves = NonNullable<ApplicationClient['manualSaves']>;
const keepManualSave = fn<ManualSaves['keep']>();
const listManualSaves = fn<ManualSaves['list']>();
const exportManualSave = fn<ManualSaves['exportCopy']>();
const manualSave = {
  id: 'new-manual-snapshot',
  copyId: exampleCartridge.id,
  copySha256: exampleCartridge.sha256,
  fileName: 'Pocket Circuit.srm',
  capturedAt: '2026-01-02T15:00:00Z',
  sizeBytes: 8192,
  sha256: 'b'.repeat(64),
};
const earlierManualSave = {
  ...manualSave,
  id: 'earlier-manual-snapshot',
  copySha256: 'a'.repeat(64),
  fileName: 'Earlier save.srm',
  capturedAt: '2026-01-01T15:00:00Z',
};

const historyCopy = {
  ...exampleCartridge,
  id: 'prepared-copy-with-history',
  fileName: 'Prepared Pocket Circuit.gb',
  path: '/example/Prepared/Prepared Pocket Circuit.gb',
  sha256: 'c'.repeat(64),
};
const historySnapshot = {
  ...manualSave,
  id: 'prepared-copy-snapshot',
  copyId: historyCopy.id,
  copySha256: historyCopy.sha256,
};
type SaveHistory = NonNullable<ApplicationClient['saveHistory']>;
const listSaveHistory = fn<SaveHistory['list']>();
const openHistoryCopy = fn<SaveHistory['open']>();
const listReviewedSaves = fn<ManualSaves['list']>();

export const ReviewsASavedCopyAcrossHistoryPages: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      saveHistory: { list: listSaveHistory, open: openHistoryCopy },
      manualSaves: {
        list: listReviewedSaves,
        keep: async () => null,
        exportCopy: async () => null,
      },
    },
  },
  beforeEach: () => {
    const firstPage = {
      entries: [
        {
          snapshot: historySnapshot,
          copyFileName: historyCopy.fileName,
          copyPath: historyCopy.path,
          copyState: 'current' as const,
        },
        {
          snapshot: { ...historySnapshot, id: 'distinct-copy-save', copyId: 'distinct-copy' },
          copyFileName: historyCopy.fileName,
          copyPath: '/example/Separate/Prepared Pocket Circuit.gb',
          copyState: 'current' as const,
        },
      ],
      nextBefore: historySnapshot.id,
    };
    listSaveHistory
      .mockReset()
      .mockRejectedValueOnce(new Error('Could not open the saved page.'))
      .mockResolvedValueOnce(firstPage)
      .mockRejectedValueOnce(new Error('Could not read the saved page.'))
      .mockResolvedValueOnce({
        entries: [
          {
            snapshot: earlierManualSave,
            copyFileName: exampleCartridge.fileName,
            copyPath: exampleCartridge.path,
            copyState: 'earlier_version',
          },
        ],
        nextBefore: null,
      })
      .mockResolvedValue(firstPage);
    openHistoryCopy
      .mockReset()
      .mockResolvedValueOnce({ entry: exampleCartridge, snapshot: historySnapshot })
      .mockResolvedValueOnce({ entry: historyCopy, snapshot: historySnapshot });
    listReviewedSaves
      .mockReset()
      .mockResolvedValue({ snapshots: [historySnapshot], nextBefore: null });
  },
  play: async ({ canvas, userEvent }) => {
    const summary = await canvas.findByText('Save history', { selector: 'summary' });
    await userEvent.click(summary);
    const retry = await canvas.findByRole('button', { name: 'Retry save history' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(summary).toHaveFocus();
    const preparedName = /Review saved copy of Prepared Pocket Circuit.*from \/example\/Prepared\//;
    const duplicateName =
      /Review saved copy of Prepared Pocket Circuit.*from \/example\/Separate\//;
    const review = await canvas.findByRole('button', { name: preparedName });
    await expect(canvas.getByRole('button', { name: duplicateName })).toBeVisible();
    await expect(canvas.getAllByText('Saved version cccccccc')).toHaveLength(2);
    await userEvent.click(await canvas.findByRole('button', { name: 'Earlier saves' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not load that save history page.',
    );
    await expect(review).toBeVisible();
    await userEvent.click(await canvas.findByRole('button', { name: 'Earlier saves' }));
    await expect(
      await canvas.findByText('Kept for an earlier version of this file.'),
    ).toBeVisible();
    await expect(listSaveHistory).toHaveBeenLastCalledWith(historySnapshot.id);
    await expect(canvas.queryByRole('button', { name: preparedName })).not.toBeInTheDocument();
    await expect(canvas.queryByRole('button', { name: duplicateName })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Newer saves' }));
    const currentReview = await canvas.findByRole('button', { name: preparedName });
    await expect(listSaveHistory).toHaveBeenLastCalledWith(null);

    currentReview.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('alert')).toHaveTextContent('no longer available');
    await expect(currentReview).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    const title = await canvas.findByRole('heading', { name: historyCopy.fileName });
    await expect(title).toHaveFocus();
    await expect(openHistoryCopy).toHaveBeenLastCalledWith(historySnapshot.id);
    await waitFor(() => expect(listReviewedSaves).toHaveBeenCalledWith(historyCopy.id, null));
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await expect(currentReview).toHaveFocus();
  },
};

const compareHistory = fn<NonNullable<SaveHistory['compare']>>();

export const ComparesTwoSavedFilesAcrossHistoryPages: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      saveHistory: {
        list: async (before) =>
          before === null
            ? {
                entries: [
                  {
                    snapshot: historySnapshot,
                    copyFileName: historyCopy.fileName,
                    copyPath: historyCopy.path,
                    copyState: 'current',
                  },
                  {
                    snapshot: { ...historySnapshot, id: 'same-name-and-time-record' },
                    copyFileName: historyCopy.fileName,
                    copyPath: historyCopy.path,
                    copyState: 'current',
                  },
                ],
                nextBefore: historySnapshot.id,
              }
            : {
                entries: [
                  {
                    snapshot: earlierManualSave,
                    copyFileName: exampleCartridge.fileName,
                    copyPath: exampleCartridge.path,
                    copyState: 'earlier_version',
                  },
                ],
                nextBefore: null,
              },
        open: async () => null,
        compare: compareHistory,
      },
    },
  },
  beforeEach: () => {
    compareHistory
      .mockReset()
      .mockRejectedValueOnce(new Error('The saved bytes do not match the snapshot fingerprint.'))
      .mockResolvedValue({
        first: historySnapshot,
        second: earlierManualSave,
        bytesMatch: false,
        sameCopyVersion: false,
      });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
    await userEvent.click(await canvas.findByRole('button', { name: 'Compare saves' }));
    const first = await canvas.findByRole('checkbox', {
      name: new RegExp(`Select for comparison, .* record ${historySnapshot.id}`),
    });
    await expect(
      canvas.getByRole('checkbox', {
        name: /Select for comparison, .* record same-name-and-time-record/,
      }),
    ).toBeVisible();
    first.focus();
    await userEvent.keyboard(' ');
    await expect(first).toBeChecked();
    await expect(first).toHaveAccessibleName(new RegExp(historySnapshot.id));
    const compare = canvas.getByRole('button', { name: 'Compare selected saves' });
    await expect(compare).toHaveAttribute('aria-disabled', 'true');

    await userEvent.click(canvas.getByRole('button', { name: 'Earlier saves' }));
    await userEvent.click(await canvas.findByRole('checkbox', { name: /Select for comparison,/ }));
    await userEvent.click(compare);
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Could not compare the saved files.',
    );
    await expect(compare).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('The saved bytes differ.')).toBeVisible();
    await expect(
      canvas.getByText('The saves record different copies or file versions.'),
    ).toBeVisible();
    await expect(compareHistory).toHaveBeenCalledTimes(2);
    await expect(compareHistory).toHaveBeenLastCalledWith(historySnapshot.id, earlierManualSave.id);
    compareHistory.mockResolvedValueOnce({
      first: { ...historySnapshot, sha256: '2'.repeat(64) },
      second: earlierManualSave,
      bytesMatch: false,
      sameCopyVersion: false,
    });
    await userEvent.click(compare);
    await expect(await canvas.findByRole('alert')).toHaveTextContent('The saved records changed.');
    await expect(canvas.queryByText('The saved bytes differ.')).toBeNull();
    await userEvent.click(canvas.getByRole('button', { name: 'Reload saved records' }));
    await expect(
      await canvas.findByRole('checkbox', { name: /Select for comparison,/ }),
    ).not.toBeChecked();
    await expect(compare).toHaveAttribute('aria-disabled', 'true');
  },
};

const listHistoryWhileSaving = fn<SaveHistory['list']>();
const keepWhileOpeningHistory = fn<ManualSaves['keep']>();
let finishOldHistoryRead: () => void;

export const RefreshesSaveHistoryWhenItsFirstReadIsPending: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      saveHistory: { list: listHistoryWhileSaving, open: async () => null },
      manualSaves: {
        list: async () => ({ snapshots: [], nextBefore: null }),
        keep: keepWhileOpeningHistory,
        exportCopy: async () => null,
      },
    },
  },
  beforeEach: () => {
    const stale = new Promise<Awaited<ReturnType<SaveHistory['list']>>>((resolve) => {
      finishOldHistoryRead = () => resolve({ entries: [], nextBefore: null });
    });
    listHistoryWhileSaving
      .mockReset()
      .mockImplementationOnce(() => stale)
      .mockResolvedValue({
        entries: [
          {
            snapshot: manualSave,
            copyFileName: exampleCartridge.fileName,
            copyPath: exampleCartridge.path,
            copyState: 'current',
          },
        ],
        nextBefore: null,
      });
    keepWhileOpeningHistory.mockReset().mockResolvedValue(manualSave);
  },
  play: async ({ canvas, userEvent }) => {
    try {
      await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
      await waitFor(() => expect(listHistoryWhileSaving).toHaveBeenCalledTimes(1));
      await userEvent.click(
        await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
      );
      await userEvent.click(await canvas.findByText('Save snapshots', { selector: 'summary' }));
      await userEvent.click(await canvas.findByRole('button', { name: 'Keep a save file' }));
      const recorded = await canvas.findByRole('button', {
        name: /^Review saved copy of Pocket Circuit/,
      });
      await expect(keepWhileOpeningHistory).toHaveBeenCalledTimes(1);
      finishOldHistoryRead();
      await expect(recorded).toBeVisible();
      await expect(canvas.queryByText('No saves kept yet.')).not.toBeInTheDocument();
    } finally {
      finishOldHistoryRead();
    }
  },
};

const savedGameBoyArchive = {
  ...exampleCartridge,
  id: 'game-boy-zip-with-save',
  fileName: 'Pocket Circuit.zip',
  path: '/example/Handheld/Pocket Circuit.zip',
  extension: 'zip',
};
const gameBoyArchiveSave = {
  ...manualSave,
  id: 'game-boy-zip-entry',
  copyId: savedGameBoyArchive.id,
  context: {
    systemId: 4,
    pageGameId: 42,
    raHash: 'd'.repeat(32),
    listingCaptureSha256: 'a'.repeat(64),
    contentSha256: 'b'.repeat(64),
    retroarchVersion: '1.20.0',
    executableSha256: 'c'.repeat(64),
    coreSha256: 'd'.repeat(64),
    format: 'srm',
    accountObserved: null,
    modeObserved: null,
  },
};

export const OpensTheRecordedSystemForAnArchivedSave: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createPagedLibraryScenario({ raChecks: true }),
      saveHistory: {
        list: async () => ({
          entries: [
            {
              snapshot: gameBoyArchiveSave,
              copyFileName: savedGameBoyArchive.fileName,
              copyPath: savedGameBoyArchive.path,
              copyState: 'current',
            },
          ],
          nextBefore: null,
        }),
        open: async () => ({ entry: savedGameBoyArchive, snapshot: gameBoyArchiveSave }),
      },
    },
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: /^Review saved copy of Pocket Circuit\.zip/ }),
    );
    const system = await canvas.findByRole('combobox', { name: 'Cartridge system' });
    await expect(system).toHaveValue('4');
  },
};

const movedHistoryCopy = {
  ...historyCopy,
  path: '/example/Relocated/Prepared Pocket Circuit.gb',
  scannedAt: '2099-01-01T12:00:00Z',
};
const relinkHistoryCopy = fn<NonNullable<ApplicationClient['locateCartridge']>>();
const readMovedHistoryCopy = fn<SaveHistory['open']>();
let historyRelinked = false;
const movedHistoryInventory = fixtureLibraryReads(relinkSnapshot, [], () =>
  historyRelinked ? 'after-relink' : 'before-relink',
);

export const KeepsReviewingTheSameSaveAfterLocatingItsFile: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...movedHistoryInventory,
      saveHistory: {
        list: async () => ({
          entries: [
            {
              snapshot: historySnapshot,
              copyFileName: historyCopy.fileName,
              copyPath: historyRelinked ? movedHistoryCopy.path : historyCopy.path,
              copyState: historyRelinked ? 'current' : 'missing',
            },
          ],
          nextBefore: null,
        }),
        open: readMovedHistoryCopy,
      },
      manualSaves: {
        list: async () => ({ snapshots: [historySnapshot], nextBefore: null }),
        keep: async () => null,
        exportCopy: async () => null,
      },
      locateCartridge: relinkHistoryCopy,
    },
  },
  beforeEach: () => {
    historyRelinked = false;
    relinkHistoryCopy.mockReset().mockImplementation(async () => {
      historyRelinked = true;
      return {
        copyId: movedHistoryCopy.id,
        fileName: movedHistoryCopy.fileName,
        path: movedHistoryCopy.path,
      };
    });
    readMovedHistoryCopy
      .mockReset()
      .mockResolvedValueOnce({
        entry: { ...historyCopy, availability: 'missing' },
        snapshot: historySnapshot,
      })
      .mockRejectedValueOnce(new Error('The saved copy read was interrupted.'))
      .mockResolvedValue({ entry: movedHistoryCopy, snapshot: historySnapshot });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await userEvent.click(await canvas.findByText('Save history', { selector: 'summary' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: /^Review saved copy of Prepared Pocket Circuit/ }),
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Locate file' }));
    await expect(
      await canvas.findByText(`Linked ${historyCopy.fileName} to this copy.`),
    ).toBeVisible();
    const title = canvas.getByRole('heading', { name: historyCopy.fileName });
    await expect(title).toBeVisible();
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'File linked. Could not open its new location.',
    );
    await expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument();
    const retry = canvas.getByRole('button', { name: 'Retry reading file location' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    const details = within(canvas.getByRole('complementary', { name: 'Selected file details' }));
    await expect(await details.findByText(movedHistoryCopy.path)).toBeVisible();
    await expect(title).toHaveFocus();
    await expect(relinkHistoryCopy).toHaveBeenCalledTimes(1);
    await expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument();
    await expect(canvas.getByText('Emulator compatibility is unknown.')).toBeVisible();
    await expect(readMovedHistoryCopy).toHaveBeenNthCalledWith(3, historySnapshot.id);
    const review = await canvas.findByRole('button', {
      name: /Review saved copy of Prepared Pocket Circuit.*\/example\/Relocated\//,
    });
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    await expect(review).toHaveFocus();
  },
};

export const KeepsAndExportsAManualSaveSnapshot: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      manualSaves: { list: listManualSaves, keep: keepManualSave, exportCopy: exportManualSave },
    },
  },
  beforeEach: () => {
    listManualSaves.mockReset().mockResolvedValue({ snapshots: [], nextBefore: null });
    keepManualSave
      .mockReset()
      .mockResolvedValueOnce(null)
      .mockImplementationOnce(async () => {
        listManualSaves.mockImplementation(async (_copy, before) =>
          before
            ? { snapshots: [earlierManualSave], nextBefore: null }
            : { snapshots: [manualSave], nextBefore: manualSave.id },
        );
        return manualSave;
      });
    exportManualSave
      .mockReset()
      .mockRejectedValueOnce(
        new ApplicationError({
          code: 'backup_destination_in_use',
          message: 'The destination already exists.',
        }),
      )
      .mockResolvedValueOnce({
        snapshotId: earlierManualSave.id,
        sha256: earlierManualSave.sha256,
        sizeBytes: earlierManualSave.sizeBytes,
        output: '/example/Saves/Recovered.srm',
        directorySyncError: null,
      });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    await userEvent.click(await canvas.findByText('Save snapshots', { selector: 'summary' }));
    await expect(await canvas.findByText('No manual save snapshots yet.')).toBeVisible();
    const keep = canvas.getByRole('button', { name: 'Keep a save file' });
    await userEvent.click(keep);
    await waitFor(() => expect(keep).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(keepManualSave).toHaveBeenCalledTimes(1);
    await expect(keep).toHaveFocus();
    await expect(canvas.queryByText('Kept Pocket Circuit.srm.')).not.toBeInTheDocument();

    await userEvent.click(keep);
    await expect(await canvas.findByText('Kept Pocket Circuit.srm.')).toBeVisible();
    await expect(keepManualSave).toHaveBeenLastCalledWith(
      exampleCartridge.id,
      exampleCartridge.sha256,
    );
    await userEvent.click(await canvas.findByRole('button', { name: 'Show older snapshots' }));
    await expect(await canvas.findByText('Kept for an earlier file version.')).toBeVisible();
    await expect(listManualSaves).toHaveBeenLastCalledWith(exampleCartridge.id, manualSave.id);

    const exportAction = await canvas.findByRole('button', {
      name: /^Export a copy of Earlier save\.srm/,
    });
    await userEvent.click(exportAction);
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The destination already exists.',
    );
    await userEvent.click(exportAction);
    await expect(
      await canvas.findByText('Exported to /example/Saves/Recovered.srm.'),
    ).toBeVisible();
    await expect(exportManualSave).toHaveBeenLastCalledWith(
      exampleCartridge.id,
      earlierManualSave.id,
      earlierManualSave.fileName,
    );
    await expect(exportAction).toHaveFocus();
  },
};

const missingBeforeCartridge = Array.from({ length: 50 }, (_, index) => {
  const fileName = `Earlier missing ${index}.gb`;
  return {
    ...exampleCartridge,
    id: `relink-fixture-${index}`,
    fileName,
    relativePath: fileName,
    path: `/example/Games/Handheld/${fileName}`,
    availability: 'missing' as const,
  };
});
relinkSnapshot.entries.push(...missingBeforeCartridge);

const locatedFile = 'Pocket Circuit recovered.gb';
let relinkRevision = 1;
const locateCartridge = fn<NonNullable<ApplicationClient['locateCartridge']>>(async (copyId) => {
  const path = `/example/Games/Handheld/${locatedFile}`;
  relinkSnapshot.entries = relinkSnapshot.entries.map((entry) =>
    entry.id === copyId
      ? {
          ...entry,
          availability: 'present',
          fileName: locatedFile,
          relativePath: locatedFile,
          path,
        }
      : entry,
  );
  relinkRevision += 1;
  return { copyId, fileName: locatedFile, path };
});

export const LocateMissingCartridge: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads(relinkSnapshot, [], () => String(relinkRevision)),
      locateCartridge,
    },
  },
  beforeEach: () => {
    relinkRevision = 1;
    relinkSnapshot.entries = relinkSnapshot.entries.map((entry) =>
      entry.id === exampleCartridge.id ? { ...exampleCartridge, availability: 'missing' } : entry,
    );
    locateCartridge.mockClear();
    locateCartridge.mockResolvedValueOnce(null).mockRejectedValueOnce(
      new ApplicationError({
        code: 'invalid_copy_relink',
        message: 'The selected file does not match the saved bytes for this copy.',
      }),
    );
  },
  play: async ({ canvas, userEvent }) => {
    const availability = await canvas.findByRole('combobox', { name: 'File availability' });
    await userEvent.selectOptions(availability, 'missing');
    await userEvent.click(await canvas.findByRole('button', { name: 'Next page' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Pocket Circuit.gb' }),
    );
    const locate = await canvas.findByRole('button', { name: 'Locate file' });
    locate.focus();
    await userEvent.keyboard('{Enter}');
    await waitFor(() => expect(locate).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(locate).toHaveFocus();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();

    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('alert')).toHaveTextContent('saved bytes');
    await expect(locate).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    const receipt = await canvas.findByText(`Linked ${locatedFile} to this copy.`);
    await expect(receipt).toHaveFocus();
    await waitFor(() =>
      expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument(),
    );
    await expect(canvas.getByRole('button', { name: 'Previous page' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await expect(locateCartridge).toHaveBeenCalledTimes(3);
    await expect(locateCartridge).toHaveBeenLastCalledWith(
      exampleCartridge.id,
      exampleCartridge.sha256,
      'gb',
    );
    await userEvent.selectOptions(availability, 'present');
    await expect(
      await canvas.findByRole('button', { name: `View details for ${locatedFile}` }),
    ).toBeVisible();
  },
};

const locatedSuffixes = [
  ['Garden.GG', 'gg'],
  ['Harbor.SMS', 'sms'],
  ['Harbor Disk.FDS', 'fds'],
  ['Orchard Disks.D88', 'd88'],
  ['Orbit.32X', '32x'],
  ['Trail.SG', 'sg'],
  ['Orbit.A26', 'a26'],
  ['Garden.A78', 'a78'],
  ['Harbor.LNX', 'lnx'],
  ['Trail.JAG', 'jag'],
  ['Alternate.J64', 'j64'],
  ['Orbit.NGP', 'ngp'],
  ['Garden.NGC', 'ngc'],
  ['Alternate.NGPC', 'ngpc'],
  ['Harbor.WS', 'ws'],
  ['Trail.WSC', 'wsc'],
  ['Horizon.VB', 'vb'],
  ['Summit.VBOY', 'vboy'],
  ['Ocean.MIN', 'min'],
  ['Orbit.NDS', 'nds'],
  ['Garden.DSI', 'dsi'],
  ['Trail.IDS', 'ids'],
  ['Harbor.PCE', 'pce'],
  ['Horizon.DUCK', 'duck'],
  ['Summit.NEO', 'neo'],
  ['Palace.COL', 'col'],
  ['Garden.CV', 'cv'],
  ['Orbit.VEC', 'vec'],
  ['Harbor.CHF', 'chf'],
  ['Trail.SV', 'sv'],
  ['Disc Set.PBP', 'pbp'],
] as const;
const homebrewZipFile = 'Homebrew.ZIP';
const unsupportedRelinkFiles = ['Generic.BIN', 'Generic.ROM', 'Generic.NPC'];
const fileRelinkCases = [
  ...locatedSuffixes.map(([fileName]) => fileName),
  homebrewZipFile,
  ...unsupportedRelinkFiles,
].map((fileName) => ({
  ...exampleCartridge,
  id: fileName,
  extension: fileName.split('.')[1] ?? null,
  fileName,
  relativePath: fileName,
  path: `/example/Games/${fileName}`,
  availability: 'missing' as const,
}));
const locateAdditionalCartridge = fn<NonNullable<ApplicationClient['locateCartridge']>>(
  async () => null,
);

export const LocatesMissingFilesByTheirSavedSuffix: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads({ ...relinkSnapshot, entries: fileRelinkCases }, [], () => '1'),
      locateCartridge: locateAdditionalCartridge,
    },
  },
  beforeEach: () => {
    locateAdditionalCartridge.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.selectOptions(
      await canvas.findByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    for (const [fileName, extension] of locatedSuffixes) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      const medium =
        extension === 'fds' || extension === 'd88'
          ? 'disk image'
          : extension === 'pbp'
            ? 'file'
            : 'cartridge';
      await expect(canvas.getByRole('region', { name: `Locate ${medium}` })).toBeVisible();
      const locate = canvas.getByRole('button', { name: 'Locate file' });
      await expect(locate).toHaveAccessibleDescription(
        `Choose the matching .${extension} file inside its Library folder.`,
      );
      locate.focus();
      await userEvent.keyboard('{Enter}');
      await expect(locateAdditionalCartridge).toHaveBeenLastCalledWith(
        fileName,
        exampleCartridge.sha256,
        extension,
      );
      await waitFor(() => expect(locate).not.toHaveAttribute('aria-disabled', 'true'));
      await expect(locate).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await userEvent.click(
      await canvas.findByRole('button', { name: `View details for ${homebrewZipFile}` }),
    );
    await expect(canvas.queryByRole('button', { name: 'Locate file' })).not.toBeInTheDocument();
    const locateZip = canvas.getByRole('button', { name: 'Locate ZIP' });
    await expect(locateZip).toHaveAccessibleDescription(
      'Choose the original ZIP inside its Library folder.',
    );
    locateZip.focus();
    await userEvent.keyboard('{Enter}');
    await expect(locateAdditionalCartridge).toHaveBeenLastCalledWith(
      homebrewZipFile,
      exampleCartridge.sha256,
      'zip',
    );
    await waitFor(() => expect(locateZip).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(locateZip).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));

    for (const fileName of unsupportedRelinkFiles) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      await expect(canvas.queryByRole('button', { name: /^Locate / })).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

function scanActivityFixture(value: unknown) {
  if (
    !value ||
    typeof value !== 'object' ||
    !('id' in value) ||
    value.id !== 'scenario-managed-scan' ||
    !('finishWithoutEvent' in value) ||
    typeof value.finishWithoutEvent !== 'function' ||
    !('failActiveScan' in value) ||
    typeof value.failActiveScan !== 'function'
  )
    throw new Error('The story requires its managed scan fixture.');
  // Storybook erases loader result types; the id and controls identify our own fixture factory.
  return value as ReturnType<typeof createScanActivityScenario>;
}

const rejectRedirectedRoot = fn(async (_rootId: string) => {
  throw new ApplicationError({
    code: 'root_binding_changed',
    message:
      'The saved folder location changed. Review its current location before scanning again.',
  });
});

export const RedirectedFolderKeepsItsInventory: Story = {
  args: {
    scenario: 'offline',
    client: { ...createLibraryScenario('offline'), refreshRoot: rejectRedirectedRoot },
  },
  play: async ({ canvas, userEvent }) => {
    const folder = await canvas.findByRole('group', { name: '/example/Games/Handheld' });
    const rescan = within(folder).getByRole('button', { name: 'Rescan' });
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await waitFor(() => expect(rescan).toBeEnabled());
    rescan.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The saved folder location changed.',
    );
    await expect(rejectRedirectedRoot).toHaveBeenCalledWith('handheld');
    await expect(rescan).toHaveFocus();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(canvas.queryByText('Inventory updated')).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Last scan details' }));
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
  },
};

const reconciliationSnapshot = sampleLibrary();
const scannedFile = 'Found on rescan.gb';
let reconciliationRevision = '1';
let finishReconciliation: () => void = () => undefined;
const reconcileFolders = fn<NonNullable<ApplicationClient['reconcileFolders']>>(async () => {
  await new Promise<void>((resolve) => {
    finishReconciliation = resolve;
  });
  reconciliationSnapshot.entries.push({
    ...exampleCartridge,
    id: 'found-by-reconciliation',
    fileName: scannedFile,
    relativePath: scannedFile,
    path: `/example/Games/Handheld/${scannedFile}`,
  });
  reconciliationRevision = '2';
  return {
    completedRoots: 1,
    partialRoots: 0,
    failedRoots: 1,
    firstProblem: {
      kind: 'failed',
      rootId: 'console',
      code: 'invalid_root',
      message: 'The console folder is unavailable.',
    },
  };
});

export const RescansRegisteredFolders: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads(reconciliationSnapshot, [], () => reconciliationRevision),
      reconcileFolders,
    },
  },
  beforeEach: () => {
    reconciliationSnapshot.entries = sampleLibrary().entries;
    reconciliationRevision = '1';
    reconcileFolders.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const rescan = await canvas.findByRole('button', { name: 'Rescan all folders' });
    rescan.focus();
    try {
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Scanning registered folders…')).toBeVisible();
      await expect(rescan).toHaveAttribute('aria-disabled', 'true');
      await userEvent.keyboard('{Enter}');
      await expect(reconcileFolders).toHaveBeenCalledTimes(1);
      await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    } finally {
      finishReconciliation();
    }
    await expect(
      await canvas.findByText('1 folder scanned completely. 1 folder failed.'),
    ).toBeVisible();
    await expect(canvas.getByText('The console folder is unavailable.')).toBeVisible();
    await expect(await canvas.findByText(scannedFile)).toBeVisible();
    await expect(rescan).toHaveFocus();
  },
};

const scanNavigationSnapshot = sampleLibrary();
const scanNavigationReport = { ...fixtureScanReport(scanNavigationSnapshot), jobId: 'route-scan' };
let finishNavigationScan: () => void = () => undefined;
const scanFromLibrary = fn<ApplicationClient['scanFolder']>(async () => {
  await new Promise<void>((resolve) => {
    finishNavigationScan = resolve;
  });
  scanNavigationSnapshot.lastScan = scanNavigationReport;
  return scanNavigationReport;
});

export const KeepsNavigationDuringAScan: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads(scanNavigationSnapshot, []),
      selectFolder: async () => scanNavigationReport.rootPath,
      scanFolder: scanFromLibrary,
    },
  },
  beforeEach: () => {
    scanNavigationSnapshot.lastScan = null;
    scanFromLibrary.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    try {
      await expect(
        await canvas.findByRole('progressbar', { name: 'Scanning local files' }),
      ).toBeVisible();
      await userEvent.click(canvas.getByRole('link', { name: 'Discover' }));
      await expect(
        await canvas.findByRole('heading', { name: 'Discover', level: 1 }),
      ).toBeVisible();
    } finally {
      finishNavigationScan();
    }
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'Discover' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    await expect(canvas.getByRole('heading', { name: 'Discover', level: 1 })).toHaveFocus();
  },
};

const relocatedLibrary = sampleLibrary();
const oldLocation = '/example/Games/Handheld';
const newLocation = '/example/Moved/Handheld';
let relocationRevision = '1';
const chooseRelocation = fn<ApplicationClient['selectFolder']>();
type FolderRebind = NonNullable<ApplicationClient['rebindRoot']>;
const reviewedFolder = {
  rootId: 'handheld',
  path: oldLocation,
  completedRebind: null,
  workspaceGeneration: '0',
};
const reviewFolder = fn<FolderRebind['review']>(async () => reviewedFolder);
const rebindFolder = fn<FolderRebind['apply']>(async ({ rootId }) => {
  const root = relocatedLibrary.roots.find(({ id }) => id === rootId);
  if (!root) throw new Error('Missing fixture folder');
  root.path = newLocation;
  relocatedLibrary.entries = relocatedLibrary.entries.map((entry) =>
    entry.rootId === rootId ? { ...entry, path: `${newLocation}/${entry.relativePath}` } : entry,
  );
  relocationRevision = '2';
  relocatedLibrary.lastScan = fixtureScanReport(relocatedLibrary);
  return relocatedLibrary.lastScan;
});

export const LocateMovedFolder: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads(relocatedLibrary, [], () => relocationRevision),
      selectFolder: chooseRelocation,
      rebindRoot: { review: reviewFolder, apply: rebindFolder },
    },
  },
  beforeEach: () => {
    Object.assign(relocatedLibrary, sampleLibrary());
    relocationRevision = '1';
    chooseRelocation.mockReset();
    chooseRelocation.mockResolvedValueOnce(null).mockResolvedValueOnce(newLocation);
    reviewFolder.mockClear();
    rebindFolder.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const folder = await canvas.findByRole('group', { name: oldLocation });
    const locate = within(folder).getByRole('button', { name: 'Locate folder' });
    await userEvent.click(locate);
    await waitFor(() => expect(locate).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(rebindFolder).not.toHaveBeenCalled();
    await expect(folder).toBeVisible();
    await userEvent.click(locate);
    await expect(await canvas.findByRole('group', { name: newLocation })).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(reviewFolder).toHaveBeenLastCalledWith('handheld', oldLocation);
    await expect(rebindFolder).toHaveBeenCalledWith(reviewedFolder, newLocation);
    await expect(chooseRelocation).toHaveBeenLastCalledWith('Choose the folder’s new location');
  },
};

export const OfflineInventory: Story = {
  args: { scenario: 'offline' },
  beforeEach: () => {
    const online = onlineManager.isOnline();
    onlineManager.setOnline(false);
    return () => onlineManager.setOnline(online);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(
      await canvas.findByRole('complementary', { name: 'Selected file details' }),
    ).toHaveTextContent('Moonlit Meadow.gbc');
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(await canvas.findByText('1 file')).toBeVisible();
    await expect(await canvas.findByText('Signal Lost.bin')).toBeVisible();
    await expect(canvas.queryByText('Moonlit Meadow.gbc')).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('complementary', { name: 'Selected file details' }),
    ).not.toBeInTheDocument();

    const libraryLink = canvas.getByRole('link', { name: /^Library/ });
    const consoleLink = canvas.getByRole('link', { name: /^Console/ });
    await userEvent.click(consoleLink);
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(consoleLink).toHaveAttribute('aria-current', 'page');
    await expect(libraryLink).toHaveAttribute('aria-current', 'page');
    await expect(canvas.getByRole('link', { name: /^Handheld/ })).not.toHaveAttribute(
      'aria-current',
    );

    const roadmapLink = canvas.getByRole('link', { name: 'What’s next' });
    await userEvent.click(roadmapLink);
    await expect(await canvas.findByRole('heading', { name: 'What’s next' })).toBeVisible();
    await expect(roadmapLink).toHaveAttribute('aria-current', 'page');
    await expect(libraryLink).not.toHaveAttribute('aria-current');
    await expect(consoleLink).not.toHaveAttribute('aria-current');
  },
};

export const ReadFailure: Story = {
  args: { scenario: 'read-error' },
  play: async ({ canvas }) => {
    const alert = await canvas.findByRole('alert');
    await expect(alert).toHaveTextContent(
      'The local library could not be opened. Your files are unchanged.',
    );
    await expect(canvas.getByRole('button', { name: 'Reload library' })).toBeEnabled();
    await expect(canvas.queryByRole('table')).not.toBeInTheDocument();
    await expect(canvas.queryByText('Add your first folder')).not.toBeInTheDocument();
    await expect(
      canvas.queryByText('Add folders to keep a local record of your files.'),
    ).not.toBeInTheDocument();
    await expect(canvas.getAllByRole('alert')).toHaveLength(1);
  },
};

export const ReadFailureRecovery: Story = {
  args: { scenario: 'read-recovery' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load your library');
    await userEvent.click(canvas.getByRole('button', { name: 'Reload library' }));
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await waitFor(() => expect(canvas.queryByRole('alert')).not.toBeInTheDocument());
  },
};

export const RefreshFailureRetainsInventory: Story = {
  args: { scenario: 'refresh-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    const warning = await canvas.findByRole('alert');
    await expect(warning).toHaveTextContent('Couldn’t refresh your library');
    await expect(warning).toHaveTextContent('Showing the last loaded inventory.');
    await expect(canvas.getByRole('table')).toBeVisible();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    await expect(canvas.getAllByRole('alert')).toHaveLength(1);
    await userEvent.click(canvas.getByRole('button', { name: 'Reload library' }));
    await waitFor(() => expect(canvas.queryByRole('alert')).not.toBeInTheDocument());
    await expect(canvas.getByRole('table')).toBeVisible();
  },
};

export const ReadRetryPreservesOperationFailure: Story = {
  args: { scenario: 'scan-read-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('The scan could not save its results.')).toBeVisible();
    const warning = canvas
      .getAllByRole('alert')
      .find((alert) => within(alert).queryByText('Couldn’t refresh your library'));
    if (!warning) throw new Error('The failed read must keep the previous inventory visible.');
    await userEvent.click(within(warning).getByRole('button', { name: 'Reload library' }));
    await expect(await canvas.findByText(/The local library is still unavailable/)).toBeVisible();
    await expect(canvas.getByText('The scan could not save its results.')).toBeVisible();
    await expect(canvas.getByRole('table')).toBeVisible();
  },
};

export const PersistedScanRetryAfterReadFailure: Story = {
  args: { scenario: 'persisted-scan-recovery' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load your library');
    const retry = await canvas.findByRole('button', { name: 'Retry scan' });
    await waitFor(() => expect(retry).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(retry);
    await expect(await canvas.findByRole('heading', { level: 1, name: 'Handheld' })).toBeVisible();
    await expect(await canvas.findByRole('table')).toBeVisible();
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const RetainedPartialScan: Story = {
  args: { scenario: 'partial' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await expect(canvas.getByText(/Previously recorded files stay in the library/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Dismiss scan result' }));
    await expect(canvas.queryByText('Scan finished with issues')).not.toBeInTheDocument();
    await userEvent.click(
      canvas.getByRole('button', { name: 'Latest scan incomplete · View details' }),
    );
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await userEvent.click(canvas.getByText('Review 1 issue'));
    await expect(
      await canvas.findByText(
        'The file could not be read. Its previous observation has been retained.',
      ),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Dismiss scan result' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByRole('heading', { name: 'Handheld', level: 1 })).toBeVisible();
    await expect(await canvas.findByText('Scan finished with issues')).toBeVisible();
    await expect(canvas.queryByText('Signal Lost.bin')).not.toBeInTheDocument();
  },
};

export const CancelAndRetryScan: Story = {
  args: { scenario: 'scan-recovery' },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    const cancel = canvas.getByRole('button', { name: 'Cancel scan' });
    cancel.focus();
    await userEvent.keyboard('{Enter}');
    const retry = await canvas.findByRole('button', { name: 'Retry scan' });
    await expect(retry).toBeEnabled();
    await expect(cancel).not.toBeInTheDocument();
    await expect(retry).not.toHaveFocus();
    await expect(canvas.getByRole('main')).toHaveFocus();
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { level: 1, name: 'Handheld' })).toBeVisible();
    await expect(await canvas.findByText('Inventory updated')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const CancellationRecordingFailure: Story = {
  args: { scenario: 'cancel-recording-error' },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('table')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Cancel scan' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The scan was cancelled, but its final status could not be saved.',
    );
    await expect(canvas.getByRole('table')).toBeVisible();
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Moonlit Meadow.gbc' }),
    );
    await expect(
      canvas.getByRole('complementary', { name: 'Selected file details' }),
    ).toHaveTextContent('Moonlit Meadow.gbc');
    await expect(canvas.getByRole('alert')).toHaveTextContent('final status could not be saved');
  },
};

export const RecoveredProgressWithoutEvent: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario(true) })],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={scanActivityFixture(loaded.fixture)} />
  ),
  play: async ({ canvas, loaded }) => {
    const fixture = scanActivityFixture(loaded.fixture);
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    const cancel = canvas.getByRole('button', { name: 'Cancel scan' });
    cancel.focus();
    await expect(cancel).toHaveFocus();
    fixture.finishWithoutEvent();
    // With no event, the one-second job poll must run before the report can load.
    await expect(await canvas.findByText(/3 files read/, {}, { timeout: 3000 })).toBeVisible();
    await expect(cancel).not.toBeInTheDocument();
    await expect(canvas.getByRole('main')).toHaveFocus();
  },
};

export const RetryAfterFailedScan: Story = {
  args: { scenario: 'scan-recovery' },
  loaders: [async () => ({ fixture: createScanActivityScenario() })],
  render: (args, { loaded }) => (
    <ApplicationScenario {...args} client={scanActivityFixture(loaded.fixture)} />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = scanActivityFixture(loaded.fixture);
    await userEvent.click(await canvas.findByRole('button', { name: 'Add folder' }));
    await expect(await canvas.findByText('3 files examined')).toBeVisible();
    fixture.failActiveScan();
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Fixture publication failed.');
    await userEvent.click(await canvas.findByRole('button', { name: 'Retry scan' }));
    await expect(await canvas.findByText(/3 files read/)).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

type FolderWatchClient = NonNullable<ApplicationClient['folderWatch']>;
type WatchStatus = Awaited<ReturnType<FolderWatchClient['read']>>;
let watchStatus: WatchStatus = { state: 'idle' };
const startFolderWatch = fn<FolderWatchClient['start']>(async (rootId) => {
  watchStatus = { state: 'watching', rootId, notifications: true };
  return watchStatus;
});
const stopFolderWatch = fn<FolderWatchClient['stop']>(async (rootId) => {
  watchStatus = { state: 'idle' };
  return { state: 'stopping', rootId };
});

export const ControlsAutomaticFolderRefresh: Story = {
  args: {
    scenario: 'offline',
    client: {
      ...createLibraryScenario('offline'),
      folderWatch: {
        read: async () => watchStatus,
        start: startFolderWatch,
        stop: stopFolderWatch,
      },
    },
  },
  beforeEach: () => {
    watchStatus = { state: 'idle' };
    startFolderWatch.mockClear();
    stopFolderWatch.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const handheld = within(await canvas.findByRole('group', { name: '/example/Games/Handheld' }));
    const other = within(await canvas.findByRole('group', { name: '/example/Games/Console' }));
    const start = await handheld.findByRole('button', { name: 'Refresh automatically' });
    start.focus();
    await userEvent.keyboard('{Enter}');
    await expect(startFolderWatch).toHaveBeenCalledWith('handheld');
    await expect(await handheld.findByText('Automatic refresh is on.')).toBeVisible();
    await expect(other.getByRole('button', { name: 'Refresh automatically' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );

    const stop = handheld.getByRole('button', { name: 'Stop automatic refresh' });
    await expect(stop).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(stopFolderWatch).toHaveBeenCalledWith('handheld');
    await expect(await handheld.findByText('Stopping after the current scan.')).toBeVisible();
    await waitFor(
      () => expect(handheld.getByRole('button', { name: 'Refresh automatically' })).toBeEnabled(),
      {
        timeout: 3500,
      },
    );
    await userEvent.click(handheld.getByRole('button', { name: 'Refresh automatically' }));
    await expect(await handheld.findByText('Automatic refresh is on.')).toBeVisible();
    watchStatus = {
      state: 'stopped',
      rootId: 'handheld',
      message: 'The saved folder location changed.',
    };
    await waitFor(
      () =>
        expect(
          handheld.getByText('Automatic refresh stopped. The saved folder location changed.'),
        ).toBeVisible(),
      { timeout: 3500 },
    );
    await expect(canvas.getByText('Moonlit Meadow.gbc')).toBeVisible();
  },
};
