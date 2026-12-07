import type {
  Capabilities,
  LibraryOverview,
  LibraryPage,
  LibraryPageRequest,
  PpssppPackage,
  RaPublicCatalogRequest,
  RetroArchSetupProfile,
  ScanActivity,
  ScanIssuePage,
  ScanIssuePageRequest,
  ScanJob,
  ScanJobPage,
  ScanJobPageRequest,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';
import {
  commands,
  events,
  type CartridgeSaveHandoffReview,
  type CommandError,
  type DiagnosticSelection,
  type DiscPlaylistCopy,
  type NotificationChoices,
  type PlayMode,
  type RaAchievementProgressFilter,
  type RaCatalogPatchReview,
  type RaLocalNesPatchFormat,
  type ReviewedHashPageImport,
  type RaNesPatchReview,
  type RaPlayerGoalKind,
  type RaPreparedCopy,
  type RaPreparedCopyHistoryCursor,
  type RaPreparedCopyOpenRequest,
  type RaPreparedCopyRecovery,
  type RaPreparedCopyRecoveryInput,
  type RaSavedPreparedRelink,
  type RaWorkingOnMoveDirection,
  type RestoreDestination,
  type RetroArchPlayScope,
  type SaveComparison,
  type MemoryFields_Deserialize,
  type MemoryImageEdit,
  type RetroArchFiles,
  type RetroArchPlayRequest_Deserialize,
  type RetroArchRecoveryKind,
  type RetroArchSetupSystem,
} from '@rabbitden/contracts/native';
import { convertFileSrc, isTauri } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';

import { ApplicationError } from './errors';
import { ppssppPackages } from './ppsspp-package';

export const isNative = isTauri();

export function cachedGameIconUrl(systemId: number, gameId: number, sourcePath: string) {
  const asset = /^\/Images\/([0-9]{1,12})\.png$/.exec(sourcePath)?.[1];
  return asset ? convertFileSrc(`${systemId}-${gameId}-${asset}`, 'raden-icon') : undefined;
}

export function cachedGamePageIconUrl(gameId: number) {
  return convertFileSrc(`game-${gameId}`, 'raden-icon');
}

type CommandOutcome<T> = { status: 'ok'; data: T } | { status: 'error'; error: CommandError };

/** A native framework rejection is not guaranteed to match the Rust error type. */
function isApplicationError(error: unknown): error is CommandError {
  return (
    !!error &&
    typeof error === 'object' &&
    'kind' in error &&
    error.kind === 'application' &&
    'code' in error &&
    typeof error.code === 'string' &&
    'recordingCode' in error &&
    (error.recordingCode === null || typeof error.recordingCode === 'string') &&
    'message' in error &&
    typeof error.message === 'string'
  );
}

function unwrapCommand<T>(result: CommandOutcome<T>): T {
  if (result.status === 'ok') return result.data;
  if (isApplicationError(result.error)) throw new ApplicationError(result.error);
  throw new Error('The native command could not be completed.', { cause: result.error });
}

export async function getLibraryOverview(): Promise<LibraryOverview> {
  return unwrapCommand(await commands.getLibraryOverview());
}

export async function getLibraryPage(request: LibraryPageRequest): Promise<LibraryPage> {
  return unwrapCommand(await commands.getLibraryPage(request));
}

export async function reviewDiscPlaylist(
  copyId: string,
  sourceSha256: string,
  verifyFiles = false,
) {
  return unwrapCommand(await commands.reviewLibraryDiscPlaylist(copyId, sourceSha256, verifyFiles));
}

export async function exportReviewedDiscPlaylist(
  copyId: string,
  sourceSha256: string,
  copies: DiscPlaylistCopy[],
) {
  const destination = await save({
    title: 'Save new disc playlist',
    defaultPath: 'disc-order.m3u',
    filters: [{ name: 'M3U playlist', extensions: ['m3u'] }],
  });
  if (!destination) return null;
  const receipt = unwrapCommand(
    await commands.exportReviewedDiscPlaylist(copyId, sourceSha256, copies, destination),
  );
  if (!receipt) throw new Error('Saving a disc playlist is unavailable on this device.');
  return receipt;
}

export async function verifyDiscPlaylistTracks(copyId: string, sourceSha256: string) {
  return unwrapCommand(await commands.verifyLibraryDiscPlaylistTracks(copyId, sourceSha256));
}

export async function reviewCueSheet(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryCueSheet(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscGdi(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryDiscGdi(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscToc(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryDiscToc(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscCcd(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryDiscCcd(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscMds(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryDiscMds(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscWbfs(copyId: string, sourceSha256: string, verifyFiles = false) {
  return unwrapCommand(await commands.reviewLibraryDiscWbfs(copyId, sourceSha256, verifyFiles));
}

export async function reviewDiscUsbExtreme(
  copyId: string,
  sourceSha256: string,
  entryNumber: number | null = null,
  verifyFiles = false,
) {
  return unwrapCommand(
    await commands.reviewLibraryDiscUsbExtreme(copyId, sourceSha256, entryNumber, verifyFiles),
  );
}

export async function reviewDiscPbp(copyId: string, sourceSha256: string) {
  return unwrapCommand(await commands.reviewLibraryDiscPbp(copyId, sourceSha256));
}

export async function reviewDiscChd(copyId: string, sourceSha256: string) {
  return unwrapCommand(await commands.reviewLibraryDiscChd(copyId, sourceSha256));
}

export async function compareDiscChdParent(copyId: string, sourceSha256: string) {
  const candidate = await open({
    title: 'Choose a scanned CHD parent',
    directory: false,
    multiple: false,
  });
  if (typeof candidate !== 'string') return null;
  return unwrapCommand(await commands.compareLibraryDiscChdParent(copyId, sourceSha256, candidate));
}

export async function getScanIssues(request: ScanIssuePageRequest): Promise<ScanIssuePage> {
  return unwrapCommand(await commands.getScanIssues(request));
}

export function getCapabilities(): Promise<Capabilities> {
  return commands.getCapabilities();
}

export const publicCatalog = {
  systems: async (after: number | null) =>
    unwrapCommand(await commands.getRaPublicCatalogSystems(after)),
  page: async (request: RaPublicCatalogRequest) =>
    unwrapCommand(await commands.getRaPublicCatalogPage(request)),
  compare: async (systemId: number, gameIds: number[]) =>
    unwrapCommand(await commands.getRaPublicCatalogComparison(systemId, gameIds)),
  draw: async ({
    systemId,
    query,
    achievements,
  }: Pick<RaPublicCatalogRequest, 'systemId' | 'query' | 'achievements'>) =>
    unwrapCommand(await commands.drawRaPublicCatalogGame(systemId, query, achievements)),
};

export async function importSavedPublicCatalog(capturedAt: string) {
  const files = await open({
    title: 'Choose saved All Games pages',
    directory: false,
    multiple: true,
    filters: [{ name: 'Saved HTML pages', extensions: ['html', 'htm'] }],
  });
  if (!files?.length) return null;
  return unwrapCommand(await commands.importSavedRaPublicCatalog(files, capturedAt));
}

export const savedPublicHashPage = {
  review: async (capturedAt: string) => {
    const file = await open({
      title: 'Choose a saved Supported Game Hashes page',
      directory: false,
      multiple: false,
      filters: [{ name: 'Saved HTML page', extensions: ['html', 'htm'] }],
    });
    if (typeof file !== 'string') return null;
    const listing = unwrapCommand(await commands.reviewSavedRaHashPage(file, capturedAt));
    return {
      listing,
      request: {
        file,
        capturedAt,
        candidateSha256: listing.candidate.captureSha256,
        previousSha256: listing.previous?.captureSha256 ?? null,
      } satisfies ReviewedHashPageImport,
    };
  },
  import: async (review: ReviewedHashPageImport) =>
    unwrapCommand(await commands.importSavedRaHashPage(review)),
};

async function chooseSavedLibraryGamePage() {
  const file = await open({
    title: 'Choose a saved RetroAchievements game page',
    directory: false,
    multiple: false,
    filters: [{ name: 'Saved HTML page', extensions: ['html', 'htm'] }],
  });
  return typeof file === 'string' ? file : null;
}

export const homeGameChoice = {
  read: async () => unwrapCommand(await commands.getRaHomeGameChoice()),
  write: async (gameId: number | null) => unwrapCommand(await commands.setRaHomeGameChoice(gameId)),
};

export const savedLibraryGames = {
  page: async (after: number | null, query: string | null) =>
    unwrapCommand(await commands.getSavedLibraryGames(after, query)),
  save: async (capturedAt: string) => {
    const file = await chooseSavedLibraryGamePage();
    return file ? unwrapCommand(await commands.importSavedLibraryGame(file, capturedAt)) : null;
  },
  remove: async (gameId: number, savedAt: string) =>
    unwrapCommand(await commands.removeSavedLibraryGame(gameId, savedAt)),
  undo: async (gameId: number, removalId: string) =>
    unwrapCommand(await commands.undoSavedLibraryGameRemoval(gameId, removalId)),
};

export async function exportShelfChecklistReference(
  shelfId: string,
  revision: number,
  includePrivateNote: boolean,
) {
  const destination = await save({
    title: 'Save offline checklist reference',
    defaultPath: `checklist-revision-${revision}.html`,
    filters: [{ name: 'HTML', extensions: ['html'] }],
  });
  if (!destination) return null;
  return unwrapCommand(
    await commands.exportRaShelfChecklistReference(
      shelfId,
      revision,
      destination,
      includePrivateNote,
    ),
  );
}

export const shelfChecklistRevisions = {
  compare: async (shelfId: string, link: string) =>
    unwrapCommand(await commands.compareRaShelfChecklistRevision(shelfId, link)),
  adopt: async (shelfId: string, link: string, reviewedToken: string) =>
    unwrapCommand(await commands.adoptRaShelfChecklistRevision(shelfId, link, reviewedToken)),
};

export const smartShelves = {
  list: async (after: string | null) => unwrapCommand(await commands.getSmartShelves(after)),
  matches: async (shelfId: string, cursor: string | null) =>
    unwrapCommand(await commands.getSmartShelfMatches(shelfId, cursor)),
  create: async (draft: Parameters<typeof commands.createSmartShelf>[0]) =>
    unwrapCommand(await commands.createSmartShelf(draft)),
  edit: async (
    shelfId: string,
    expectedRevision: string,
    draft: Parameters<typeof commands.editSmartShelf>[2],
  ) => unwrapCommand(await commands.editSmartShelf(shelfId, expectedRevision, draft)),
  preview: async (systemId: number | null, query: string | null, after: number | null) =>
    unwrapCommand(await commands.previewSmartShelfRule(systemId, query, after)),
};

export const manualShelves = {
  create: async (name: string) => unwrapCommand(await commands.createManualShelf(name)),
  addGame: async (shelfId: string, gameId: number) =>
    unwrapCommand(await commands.addManualShelfGame(shelfId, gameId)),
  removeGame: async (shelfId: string, gameId: number) =>
    unwrapCommand(await commands.removeManualShelfGame(shelfId, gameId)),
  undoRemoveGame: async (shelfId: string, gameId: number, removalId: string) =>
    unwrapCommand(await commands.undoManualShelfGameRemoval(shelfId, gameId, removalId)),
  moveGame: async (shelfId: string, gameId: number, direction: 'earlier' | 'later') =>
    unwrapCommand(await commands.moveManualShelfGame(shelfId, gameId, direction)),
  list: async (after: string | null, archived: boolean) =>
    unwrapCommand(await commands.getManualShelves(after, archived)),
  games: async (shelfId: string, after: string | null) =>
    unwrapCommand(await commands.getManualShelfGames(shelfId, after)),
  checklistSource: async (shelfId: string, revision: number | null, offset: number) =>
    unwrapCommand(await commands.getRaShelfChecklistSource(shelfId, revision, offset)),
  restore: async (shelfId: string) => unwrapCommand(await commands.restoreManualShelf(shelfId)),
  archive: async (shelfId: string) => unwrapCommand(await commands.archiveManualShelf(shelfId)),
  rename: async (shelfId: string, expectedName: string, name: string) =>
    unwrapCommand(await commands.renameManualShelf(shelfId, expectedName, name)),
  notes: {
    read: async (shelfId: string) => unwrapCommand(await commands.getManualShelfNotes(shelfId)),
    save: async (shelfId: string, expectedNotes: string, notes: string) =>
      unwrapCommand(await commands.saveManualShelfNotes(shelfId, expectedNotes, notes)),
  },
};

export async function readSavedGameCredits(gameId: number) {
  const file = await chooseSavedLibraryGamePage();
  return file ? unwrapCommand(await commands.inspectSavedGameCredits(gameId, file)) : null;
}

export async function readSavedGameSetProgress(gameId: number, accountUlid: string) {
  return unwrapCommand(await commands.getRaSavedGameSetProgress(gameId, accountUlid));
}

export const savedGameMembership = {
  read: async (gameId: number) =>
    unwrapCommand(await commands.getSavedLibraryGameMembership(gameId)),
  save: async (gameId: number, capturedAt: string) => {
    const file = await chooseSavedLibraryGamePage();
    return file
      ? unwrapCommand(await commands.importReviewedSavedLibraryGame(gameId, file, capturedAt))
      : null;
  },
  remove: savedLibraryGames.remove,
  undo: savedLibraryGames.undo,
};

export const androidInventory = {
  folders: async () => unwrapCommand(await commands.getAndroidFolders()),
  folderAccess: async (rootId: string) =>
    unwrapCommand(await commands.checkAndroidFolderAccess(rootId)),
  files: async (rootId: string, cursor: string | null) =>
    unwrapCommand(await commands.getAndroidFiles(rootId, cursor)),
  pickFolder: async () => unwrapCommand(await commands.pickAndroidFolder()),
  rescanFolder: async (rootId: string) => unwrapCommand(await commands.rescanAndroidFolder(rootId)),
  reconnectFolder: async (rootId: string) =>
    unwrapCommand(await commands.reconnectAndroidFolder(rootId)),
  checkNes: async (rootId: string, documentId: number[]) =>
    unwrapCommand(await commands.checkAndroidNes(rootId, documentId)),
  checkPspHomebrew: async (rootId: string, documentId: number[]) =>
    unwrapCommand(await commands.checkAndroidPspHomebrew(rootId, documentId)),
  readNesCheck: async (rootId: string, documentId: number[]) =>
    unwrapCommand(await commands.getAndroidNesCheck(rootId, documentId)),
  importHashPage: async (rootId: string, documentId: number[], capturedAt: string) =>
    unwrapCommand(await commands.importAndroidRaHashPage(rootId, documentId, capturedAt)),
  openPspInPpsspp: async (request: Parameters<typeof commands.openAndroidPspInPpsspp>[0]) =>
    unwrapCommand(await commands.openAndroidPspInPpsspp(request)),
  exportPsp: async (request: Parameters<typeof commands.exportAndroidPspCopy>[0]) =>
    unwrapCommand(await commands.exportAndroidPspCopy(request)),
  exportNes: async (request: Parameters<typeof commands.exportAndroidNesCopy>[0]) =>
    unwrapCommand(await commands.exportAndroidNesCopy(request)),
};

export async function scanLibrary(rootPath: string): Promise<ScanReport> {
  return unwrapCommand(await commands.scanLibrary(rootPath));
}

export async function refreshRoot(rootId: string): Promise<ScanReport> {
  return unwrapCommand(await commands.refreshRoot(rootId));
}

export const rebindRoot = {
  review: async (rootId: string, displayedPath: string) =>
    unwrapCommand(await commands.reviewDesktopFolderRebind(rootId, displayedPath)),
  apply: async (review: Parameters<typeof commands.rebindDesktopFolder>[0], replacement: string) =>
    unwrapCommand(await commands.rebindDesktopFolder(review, replacement)),
};

export async function reconcileFolders() {
  return unwrapCommand(await commands.reconcileFolders());
}

export const folderWatch = {
  read: async () => unwrapCommand(await commands.getFolderWatch()),
  start: async (rootId: string) => unwrapCommand(await commands.startFolderWatch(rootId)),
  stop: async (rootId: string) => unwrapCommand(await commands.stopFolderWatch(rootId)),
};

export async function getScanActivity(): Promise<ScanActivity> {
  return unwrapCommand(await commands.getScanActivity());
}

export async function getScanJobPage(request: ScanJobPageRequest): Promise<ScanJobPage> {
  return unwrapCommand(await commands.getScanJobPage(request));
}

export async function cancelScan(jobId: string): Promise<ScanJob> {
  return unwrapCommand(await commands.cancelScan(jobId));
}

export async function retryScan(jobId: string): Promise<ScanReport> {
  return unwrapCommand(await commands.retryScan(jobId));
}

export async function watchScanUpdates(handler: (update: ScanUpdate | null) => void) {
  const unlisten = await events.scanProgressChanged.listen(({ payload }) => handler(payload));
  return () => {
    void Promise.resolve(unlisten()).catch(() => undefined);
  };
}

export async function chooseFolder(title = 'Add a folder to RAbbitDen'): Promise<string | null> {
  const result = await open({
    directory: true,
    multiple: false,
    title,
  });
  return typeof result === 'string' ? result : null;
}

function chooseRelinkFile(extension: string) {
  const medium =
    extension === 'fds' || extension === 'd88'
      ? 'disk image'
      : extension === 'pbp'
        ? 'file'
        : 'cartridge';
  return open({
    title: extension === 'zip' ? 'Locate ZIP' : `Locate .${extension} ${medium}`,
    directory: false,
    multiple: false,
  });
}

export async function locateCartridge(copyId: string, sourceSha256: string, extension: string) {
  const path = await chooseRelinkFile(extension);
  return typeof path === 'string'
    ? unwrapCommand(await commands.relinkCartridge(copyId, sourceSha256, path))
    : null;
}

function chooseCartridgeSaveDestination(title: string, fileName: string) {
  return save({
    title,
    defaultPath: fileName,
    filters: [{ name: 'Cartridge save', extensions: ['srm'] }],
  });
}

export const retroArchSetup = {
  selectFile: async (
    kind: 'executable' | 'core',
    system: RetroArchSetupSystem,
    profile: RetroArchSetupProfile,
  ) => {
    const executable = kind === 'executable';
    const linux = profile === 'linux_x11';
    const core = {
      nes_famicom: 'fceumm_libretro',
      game_boy: 'gambatte_libretro',
      super_nintendo: 'snes9x_libretro',
      game_boy_advance: 'mgba_libretro',
    }[system];
    const extension = linux ? 'so' : 'dll';
    const filter = executable
      ? { name: 'Windows program', extensions: ['exe'] }
      : { name: 'Libretro core', extensions: [extension] };
    const selected = await open({
      title: executable
        ? linux
          ? 'Choose retroarch'
          : 'Choose retroarch.exe'
        : `Choose ${core}.${extension}`,
      directory: false,
      multiple: false,
      ...((!linux || !executable) && { filters: [filter] }),
    });
    return typeof selected === 'string' ? selected : null;
  },
  check: async (executable: string, core: string, system: RetroArchSetupSystem) =>
    unwrapCommand(await commands.checkRetroarchSetup(executable, core, system)),
  readSaved: async (system: RetroArchSetupSystem) =>
    unwrapCommand(await commands.getRetroarchFiles(system)),
  readRecentPlay: async (forHome: boolean) =>
    unwrapCommand(await commands.getRecentRetroarchPlay(forHome)),
  readActivity: async () => unwrapCommand(await commands.getRetroarchActivity()),
  readGamePlayTargets: async (gameId: number) =>
    unwrapCommand(await commands.getGameRetroarchPlayTargets(gameId)),
  readRecovery: async (copyId: string, sourceSha256: string, kind: RetroArchRecoveryKind) =>
    unwrapCommand(await commands.getRetroarchRecoveryFiles(copyId, sourceSha256, kind)),
  keepRecoveredFile: async (
    copyId: string,
    sourceSha256: string,
    kind: RetroArchRecoveryKind,
    path: string,
    recordSha256: string,
  ) =>
    unwrapCommand(
      await commands.keepRetroarchRecoveryFile(copyId, sourceSha256, kind, path, recordSha256),
    ),
  exportRecovery: async (
    copyId: string,
    sourceSha256: string,
    kind: RetroArchRecoveryKind,
    path: string,
  ) => {
    const destination =
      kind === 'checkpoint'
        ? await save({
            title: 'Export recovery checkpoint',
            // Windows appends the compound suffix again when a filter supplies it.
            defaultPath: 'recovered-checkpoint.state.auto',
          })
        : await chooseCartridgeSaveDestination(
            'Export recovery save',
            'recovered-cartridge-save.srm',
          );
    if (!destination) return null;
    return unwrapCommand(
      await commands.exportRetroarchRecoveryFile(copyId, sourceSha256, kind, path, destination),
    );
  },
  readHistory: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    raHash: string,
    before: string | null,
  ) =>
    unwrapCommand(
      await commands.getRetroarchSaveHistory(copyId, sourceSha256, pageGameId, raHash, before),
    ),
  readCheckpoint: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    raHash: string,
    system: RetroArchSetupSystem,
    gameBoyColor = false,
    reviewedId?: string,
  ) =>
    unwrapCommand(
      await commands.getRetroarchCheckpoint({
        copyId,
        sourceSha256,
        pageGameId,
        raHash,
        system,
        gameBoyColor,
        reviewedId: reviewedId ?? null,
      }),
    ),
  exportSave: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    raHash: string,
    snapshotId: string,
    fileName: string,
  ) => {
    const destination = await chooseCartridgeSaveDestination('Export cartridge save', fileName);
    if (!destination) return null;
    return unwrapCommand(
      await commands.exportRetroarchSave(
        copyId,
        sourceSha256,
        pageGameId,
        raHash,
        snapshotId,
        destination,
      ),
    );
  },
  exportSaveReceipt: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    raHash: string,
    snapshotId: string,
  ) => {
    const destination = await save({
      title: 'Export save handoff receipt',
      defaultPath: 'cartridge-save.receipt.json',
      filters: [{ name: 'Save handoff receipt', extensions: ['json'] }],
    });
    if (!destination) return null;
    return unwrapCommand(
      await commands.exportRetroarchSaveReceipt(
        copyId,
        sourceSha256,
        pageGameId,
        raHash,
        snapshotId,
        destination,
      ),
    );
  },
  compareSave: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    raHash: string,
    snapshotId: string,
  ) => {
    const selected = await open({
      title: 'Choose a cartridge save to compare',
      directory: false,
      multiple: false,
      filters: [{ name: 'Cartridge save', extensions: ['srm'] }],
    });
    if (typeof selected !== 'string') return null;
    const result = unwrapCommand(
      await commands.compareRetroarchSave(
        copyId,
        sourceSha256,
        pageGameId,
        raHash,
        snapshotId,
        selected,
      ),
    );
    return result ? { source: selected, result } : null;
  },
  save: async (files: RetroArchFiles, system: RetroArchSetupSystem) =>
    unwrapCommand(await commands.saveRetroarchFiles(files, system)),
  readActiveWindow: async (copyId: string, sourceSha256: string, pageGameId: number) =>
    unwrapCommand(await commands.getRetroarchActiveWindow(copyId, sourceSha256, pageGameId)),
  returnToWindow: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    sessionId: number,
  ) =>
    unwrapCommand(
      await commands.returnToRetroarchWindow(copyId, sourceSha256, pageGameId, sessionId),
    ),
  play: async (request: RetroArchPlayRequest_Deserialize) =>
    unwrapCommand(await commands.playRetroarch(request)),
};

function choosePreparationReceipt() {
  return open({
    title: 'Choose a preparation receipt',
    multiple: false,
    directory: false,
    filters: [{ name: 'Preparation receipt', extensions: ['json'] }],
  });
}

export async function openPreparedCopyReceipt(copyId: string, sourceSha256: string) {
  const receipt = await choosePreparationReceipt();
  return typeof receipt === 'string'
    ? unwrapCommand(await commands.openPreparedCopyReceipt(receipt, copyId, sourceSha256))
    : null;
}

export const preparedCopyHistory = {
  list: async (copyId: string, before: RaPreparedCopyHistoryCursor | null) =>
    unwrapCommand(await commands.getPreparedCopyHistory(copyId, before)),
  status: async (copyId: string, output: string) =>
    unwrapCommand(await commands.getSavedPreparedCopyStatus(copyId, output)),
  locate: async (review: RaSavedPreparedRelink, extension: string) => {
    const path = await chooseRelinkFile(extension);
    return typeof path === 'string'
      ? unwrapCommand(await commands.relinkSavedPreparedCopy(review, path))
      : null;
  },
  open: async (copyId: string, sourceSha256: string, output: string) =>
    unwrapCommand(await commands.openSavedPreparedCopy(copyId, sourceSha256, output)),
  rebuild: async (
    copyId: string,
    sourceSha256: string,
    output: string,
    recovery: RaPreparedCopyRecovery,
  ) => {
    let input: RaPreparedCopyRecoveryInput;
    if (recovery.kind === 'local_nes') {
      const patch = await nesPatchPreparation.choosePatch(recovery.format);
      if (!patch) return { state: 'picker_canceled' } as const;
      input = { ...recovery, patch };
    } else {
      input = recovery;
    }
    return unwrapCommand(
      await commands.rebuildSavedPreparedCopy(copyId, sourceSha256, output, input),
    );
  },
};

export async function verifyPreparedCopyReceipt() {
  const receipt = await choosePreparationReceipt();
  if (typeof receipt !== 'string') return null;
  const candidate = await open({
    title: 'Choose the prepared cartridge or disk image',
    multiple: false,
    directory: false,
  });
  if (typeof candidate !== 'string') return null;
  return {
    candidate,
    verification: unwrapCommand(await commands.verifyPreparedCopyReceipt(receipt, candidate)),
  };
}

async function openPreparedCopy(request: RaPreparedCopyOpenRequest) {
  return unwrapCommand(await commands.openPreparedCatalogCopy(request));
}

async function openPreparedCartridgeCopy(copy: RaPreparedCopy) {
  if (copy.outputBytes === null) return { state: 'output_changed' } as const;
  return openPreparedCopy({
    sourceCopyId: copy.copyId,
    sourceSha256: copy.sourceSha256,
    output: copy.output,
    outputSha256: copy.outputSha256,
    outputBytes: copy.outputBytes,
    raHash: copy.raHash,
    systemId: copy.systemId,
    pageGameId: copy.listing.pageGameId,
    listingCaptureSha256: copy.listing.captureSha256,
  });
}

export async function exportPreparedCopyReceipt(copy: RaPreparedCopy) {
  const destination = await save({
    title: 'Export preparation receipt',
    defaultPath: copy.output + '.receipt.json',
    filters: [{ name: 'Preparation receipt', extensions: ['json'] }],
  });
  if (!destination) return null;
  const receipt = JSON.stringify({ state: 'prepared', copy }, null, 2) + '\n';
  return unwrapCommand(await commands.exportPreparedCopyReceipt(receipt, destination));
}

const cartridgeCopyFormats = {
  arduboy: 'Arduboy package',
  nds: 'Nintendo DS cartridge',
  dsi: 'Nintendo DSi cartridge',
  col: 'ColecoVision cartridge',
  vec: 'Vectrex cartridge',
  chf: 'Fairchild Channel F cartridge',
  sv: 'Watara Supervision cartridge',
  pce: 'PC Engine HuCard',
  duck: 'Mega Duck cartridge',
  neo: 'Consolidated Neo Geo cartridge',
  nes: 'NES cartridge',
  gb: 'Game Boy cartridge',
  gbc: 'Game Boy Color cartridge',
  gba: 'Game Boy Advance cartridge',
  sfc: 'Super Nintendo cartridge',
  z64: 'Nintendo 64 cartridge',
  md: 'Mega Drive / Genesis cartridge',
  sms: 'Master System cartridge',
  gg: 'Game Gear cartridge',
  '32x': 'Sega 32X cartridge',
  sg: 'SG-1000 cartridge',
  a26: 'Atari 2600 cartridge',
  a78: 'Atari 7800 cartridge',
  lnx: 'Atari Lynx cartridge',
  jag: 'Atari Jaguar cartridge',
  ngp: 'Neo Geo Pocket cartridge',
  ws: 'WonderSwan cartridge',
  vb: 'Virtual Boy cartridge',
  min: 'Pokémon Mini cartridge',
  fds: 'Famicom Disk System disk image',
  d88: 'PC-8000 / PC-8800 disk image',
  tvc: 'Elektor TVC program',
  uze: 'Uzebox package',
  dsk: 'Amstrad CPC disk image',
  po: 'Apple II ProDOS disk image',
  '2mg': 'Apple II 2IMG disk image',
  cas: 'MSX cassette image',
};

function chooseCartridgeCopyDestination(
  defaultPath: string,
  extension: keyof typeof cartridgeCopyFormats,
  extensions: string[] = [extension],
) {
  return save({
    title:
      extension === 'arduboy' || extension === 'tvc' || extension === 'uze'
        ? `Save prepared ${cartridgeCopyFormats[extension]}`
        : extension === 'cas'
          ? 'Save prepared cassette image'
          : ['fds', 'd88', 'dsk', 'po', '2mg'].includes(extension)
            ? 'Save prepared disk image'
            : 'Save prepared cartridge',
    defaultPath,
    filters: [
      {
        name: cartridgeCopyFormats[extension],
        extensions,
      },
    ],
  });
}

function verifiedCopyService(
  extension: keyof typeof cartridgeCopyFormats,
  saveCopy: typeof commands.saveVerifiedNesCopy,
  alternateExtensions: readonly string[] = [],
) {
  const extensions = [extension, ...alternateExtensions];
  return {
    open: openPreparedCartridgeCopy,
    save: async (
      copyId: string,
      sourceSha256: string,
      pageGameId: number,
      captureSha256: string,
      preferredExtension?: string,
    ) => {
      const suffix =
        preferredExtension && extensions.includes(preferredExtension)
          ? preferredExtension
          : extension;
      const destination = await chooseCartridgeCopyDestination(
        `verified-copy.${suffix}`,
        extension,
        extensions,
      );
      if (!destination) return null;
      return unwrapCommand(
        await saveCopy(copyId, sourceSha256, pageGameId, captureSha256, destination),
      );
    },
  };
}

export const verifiedNesCopy = verifiedCopyService('nes', commands.saveVerifiedNesCopy);
export const verifiedGameBoyCopy = verifiedCopyService('gb', commands.saveVerifiedGameBoyCopy);
export const verifiedGameBoyColorCopy = verifiedCopyService(
  'gbc',
  commands.saveVerifiedGameBoyColorCopy,
);
export const verifiedGameBoyAdvanceCopy = verifiedCopyService(
  'gba',
  commands.saveVerifiedGameBoyAdvanceCopy,
);

export const verifiedSuperNintendoCopy = verifiedCopyService(
  'sfc',
  commands.saveVerifiedSuperNintendoCopy,
);

export const verifiedNintendo64Copy = verifiedCopyService(
  'z64',
  commands.saveVerifiedNintendo64Copy,
  ['v64', 'n64'],
);

export const verifiedMegaDriveCopy = verifiedCopyService('md', commands.saveVerifiedMegaDriveCopy);

function verifiedMasterSystemOrGameGearCopy(extension: 'sms' | 'gg') {
  return verifiedCopyService(extension, (...args) =>
    commands.saveVerifiedMasterSystemOrGameGearCopy(extension, ...args),
  );
}

export const verifiedMasterSystemCopy = verifiedMasterSystemOrGameGearCopy('sms');
export const verifiedGameGearCopy = verifiedMasterSystemOrGameGearCopy('gg');
function verifiedSega32XOrSg1000Copy(extension: '32x' | 'sg') {
  return verifiedCopyService(extension, (...args) =>
    commands.saveVerifiedSega32xOrSg1000Copy(extension, ...args),
  );
}

export const verifiedSega32XCopy = verifiedSega32XOrSg1000Copy('32x');
export const verifiedSg1000Copy = verifiedSega32XOrSg1000Copy('sg');
function verifiedAtariCopy(extension: 'a26' | 'a78' | 'lnx' | 'jag') {
  return verifiedCopyService(extension, (...args) =>
    commands.saveVerifiedAtariCopy(extension, ...args),
  );
}

export const verifiedAtari2600Copy = verifiedAtariCopy('a26');
export const verifiedAtari7800Copy = verifiedAtariCopy('a78');
export const verifiedAtariLynxCopy = verifiedAtariCopy('lnx');
export const verifiedAtariJaguarCopy = verifiedAtariCopy('jag');
export const verifiedNeoGeoPocketCopy = verifiedCopyService(
  'ngp',
  (...args) => commands.saveVerifiedPocketOrWonderswanCopy('ngp', ...args),
  ['ngc'],
);
export const verifiedWonderSwanCopy = verifiedCopyService(
  'ws',
  (...args) => commands.saveVerifiedPocketOrWonderswanCopy('ws', ...args),
  ['wsc'],
);
export const verifiedVirtualBoyCopy = verifiedCopyService('vb', (...args) =>
  commands.saveVerifiedVirtualBoyOrPokemonMiniCopy('vb', ...args),
);
export const verifiedPokemonMiniCopy = verifiedCopyService('min', (...args) =>
  commands.saveVerifiedVirtualBoyOrPokemonMiniCopy('min', ...args),
);
export const verifiedNintendoDsCopy = verifiedCopyService('nds', (...args) =>
  commands.saveVerifiedNintendoDsCopy(false, ...args),
);
export const verifiedNintendoDsiCopy = verifiedCopyService('dsi', (...args) =>
  commands.saveVerifiedNintendoDsCopy(true, ...args),
);
export const verifiedColecoVisionCopy = verifiedCopyService('col', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('col', ...args),
);
export const verifiedVectrexCopy = verifiedCopyService('vec', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('vec', ...args),
);
export const verifiedChannelFCopy = verifiedCopyService('chf', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('chf', ...args),
);
export const verifiedSupervisionCopy = verifiedCopyService('sv', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('sv', ...args),
);
export const verifiedPcEngineCopy = verifiedCopyService('pce', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('pce', ...args),
);
export const verifiedApple2ProDosCopy = verifiedCopyService('po', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('po', ...args),
);
export const verifiedApple2ContainerCopy = verifiedCopyService('2mg', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('2mg', ...args),
);
export const verifiedMsxCassetteCopy = verifiedCopyService('cas', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('cas', ...args),
);
export const verifiedAmstradCpcDiskCopy = verifiedCopyService('dsk', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('dsk', ...args),
);
export const verifiedPc8800DiskCopy = verifiedCopyService('d88', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('d88', ...args),
);
export const verifiedElektorTvcCopy = verifiedCopyService('tvc', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('tvc', ...args),
);
export const verifiedUzeboxCopy = verifiedCopyService('uze', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('uze', ...args),
);
export const verifiedArduboyPackageCopy = verifiedCopyService('arduboy', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('arduboy', ...args),
);
export const verifiedMegaDuckCopy = verifiedCopyService('duck', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('duck', ...args),
);
export const verifiedNeoGeoCopy = verifiedCopyService('neo', (...args) =>
  commands.saveVerifiedDedicatedCartridgeCopy('neo', ...args),
);
export const verifiedFamicomDiskCopy = verifiedCopyService(
  'fds',
  commands.saveVerifiedFamicomDiskCopy,
);

export const nesPatchPreparation = {
  open: openPreparedCopy,
  choosePatch: async (format: RaLocalNesPatchFormat) => {
    const selected = await open({
      title: format === 'ips' ? 'Choose an IPS patch' : 'Choose a BPS patch',
      directory: false,
      multiple: false,
      filters: [
        {
          name: format.toUpperCase() + ' patch or archive',
          extensions: [format, 'zip', '7z', 'gz', 'gzip'],
        },
      ],
    });
    return typeof selected === 'string' ? selected : null;
  },
  review: async (
    copyId: string,
    sourceSha256: string,
    pageGameId: number,
    patch: string,
    ipsSourceSha256?: string,
  ) =>
    unwrapCommand(
      await commands.reviewNesPatch(
        copyId,
        sourceSha256,
        pageGameId,
        patch,
        ipsSourceSha256 ?? null,
      ),
    ),
  save: async (review: RaNesPatchReview, patch: string) => {
    const destination = await chooseCartridgeCopyDestination('prepared.nes', 'nes');
    if (!destination) return null;
    return unwrapCommand(await commands.saveReviewedNesPatch(review, patch, destination));
  },
};

export const catalogPatchPreparation = {
  open: openPreparedCartridgeCopy,
  review: async (
    copyId: string,
    sourceSha256: string,
    systemId: number,
    pageGameId: number,
    targetRaHash?: string,
  ) =>
    unwrapCommand(
      await commands.reviewCatalogPatch(
        copyId,
        sourceSha256,
        systemId,
        pageGameId,
        targetRaHash ?? null,
      ),
    ),
  save: async (review: RaCatalogPatchReview, extensions: string[]) => {
    const destination = await save({
      title: 'Save prepared cartridge',
      defaultPath: `prepared.${extensions[0]}`,
      filters: [{ name: 'Cartridge copy', extensions }],
    });
    if (!destination) return null;
    return unwrapCommand(await commands.saveReviewedCatalogPatch(review, destination));
  },
};

async function choosePpssppPackage(format: PpssppPackage) {
  const { pickerTitle, release, extensions } = ppssppPackages[format];
  const path = await open({
    title: pickerTitle,
    directory: false,
    multiple: false,
    filters: [{ name: `PPSSPP ${release}`, extensions }],
  });
  return typeof path === 'string' ? path : null;
}

export const ppssppPlay = {
  checkHomebrew: async (copyId: string, sourceSha256: string) =>
    unwrapCommand(await commands.checkPspHomebrew(copyId, sourceSha256)),
  readSavedPackage: async () => unwrapCommand(await commands.getPpssppPackagePath()),
  choosePackage: choosePpssppPackage,
  chooseAndSavePackage: async (format: PpssppPackage) => {
    const path = await choosePpssppPackage(format);
    return path ? unwrapCommand(await commands.savePpssppPackagePath(path)) : null;
  },
  play: async (copyId: string, sourceSha256: string, packagePath: string) => {
    const receipt = unwrapCommand(
      await commands.playPspHomebrew(copyId, sourceSha256, packagePath),
    );
    return receipt
      ? ({ state: 'returned', receipt } as const)
      : ({ state: 'unavailable' } as const);
  },
};

export async function readSavedMatchingListings(
  systemId: number,
  raHash: string,
  cursor: string | null,
) {
  return unwrapCommand(await commands.getRaListingMatches(systemId, raHash, 10, cursor));
}

export const retroAchievements = {
  read: async (copyId: string, systemId: number) =>
    unwrapCommand(await commands.getRaGameOwnership(copyId, systemId)),
  readSavedGame: async (gameId: number) => unwrapCommand(await commands.getRaSavedGame(gameId)),
  check: async (copyId: string, systemId: number) =>
    unwrapCommand(await commands.identifyRaCopy(copyId, systemId)),
  readProgress: async (gameId: number) =>
    unwrapCommand(await commands.getRaSavedGameProgress(gameId)),
  readAchievementDates: async (
    gameId: number,
    accountUlid: string,
    cursor: string | null,
    filter: RaAchievementProgressFilter,
  ) =>
    unwrapCommand(await commands.getRaSavedAchievementDates(gameId, accountUlid, cursor, filter)),
  refreshProgress: async (gameId: number, accountUlid: string): Promise<void> => {
    unwrapCommand(await commands.refreshRaGameProgress(gameId, accountUlid));
  },
};

export const retroAchievementsSets = {
  read: async (gameId: number) => unwrapCommand(await commands.getRaGameSets(gameId)),
  refresh: async (gameId: number) => unwrapCommand(await commands.refreshRaGameSets(gameId)),
};

export async function previewRaChecklistLink(link: string) {
  return unwrapCommand(await commands.previewRaChecklistLink(link));
}

export async function checkRaChecklistSavedRoutes(link: string, offset: number, pageSize: number) {
  return unwrapCommand(await commands.checkRaChecklistSavedRoutes(link, offset, pageSize));
}

export async function adoptRaGameChecklist(name: string, link: string) {
  return unwrapCommand(await commands.adoptRaGameChecklist(name, link));
}

export const raContentAdvisories = {
  read: async (gameId: number, setId: number) =>
    unwrapCommand(await commands.getRaSavedSetAdvisories(gameId, setId)),
  readArtwork: async (gameId: number) =>
    unwrapCommand(await commands.getRaSavedArtworkAdvisories(gameId)),
};

export const savedRaGoals = {
  page: async (accountUlid: string, afterGameId: number | null, query: string | null) =>
    unwrapCommand(await commands.getRaPlayerGoalPage(accountUlid, afterGameId, 20, query)),
};

export const raPlayerGoal = {
  assess: async (gameId: number, accountUlid: string) =>
    unwrapCommand(await commands.getRaPlayerGoalAssessment(gameId, accountUlid)),
  read: async (gameId: number, accountUlid: string) =>
    unwrapCommand(await commands.getRaPlayerGoal(gameId, accountUlid)),
  save: async (
    gameId: number,
    accountUlid: string,
    setId: number,
    kind: RaPlayerGoalKind,
    mode: PlayMode,
  ) => unwrapCommand(await commands.saveRaPlayerGoal(gameId, accountUlid, setId, kind, mode)),
  clear: async (
    gameId: number,
    accountUlid: string,
    setId: number,
    kind: RaPlayerGoalKind,
    mode: PlayMode,
  ) => unwrapCommand(await commands.clearRaPlayerGoal(gameId, accountUlid, setId, kind, mode)),
};

export const raGameWrapUps = {
  page: async (gameId: number, accountUlid: string, after: string | null) =>
    unwrapCommand(await commands.getRaGameWrapUps(gameId, accountUlid, after)),
  read: async (gameId: number, accountUlid: string, entryId: string) =>
    unwrapCommand(await commands.getRaGameWrapUp(gameId, accountUlid, entryId)),
  save: async (
    gameId: number,
    accountUlid: string,
    entryId: string,
    leftOff: string,
    nextStep: string,
  ) =>
    unwrapCommand(await commands.saveRaGameWrapUp(gameId, accountUlid, entryId, leftOff, nextStep)),
};

export const raWorkingOn = {
  move: async (
    gameId: number,
    setId: number,
    accountUlid: string,
    achievementId: number,
    direction: RaWorkingOnMoveDirection,
  ) =>
    unwrapCommand(
      await commands.moveRaWorkingOn(gameId, setId, accountUlid, achievementId, direction),
    ),
  remove: async (gameId: number, setId: number, accountUlid: string, achievementId: number) =>
    unwrapCommand(await commands.removeRaWorkingOn(gameId, setId, accountUlid, achievementId)),
  add: async (gameId: number, setId: number, accountUlid: string, achievementId: number) =>
    unwrapCommand(await commands.addRaWorkingOn(gameId, setId, accountUlid, achievementId)),
  read: async (gameId: number, setId: number, accountUlid: string, cursor: string | null) =>
    unwrapCommand(await commands.getRaWorkingOnPage(gameId, setId, accountUlid, 20, cursor)),
};

export const raWorkingOnNotes = {
  read: async (gameId: number, setId: number, accountUlid: string, achievementId: number) =>
    unwrapCommand(await commands.getRaWorkingOnNote(gameId, setId, accountUlid, achievementId)),
  save: async (
    gameId: number,
    setId: number,
    accountUlid: string,
    achievementId: number,
    expectedNotes: string | null,
    notes: string,
  ) =>
    unwrapCommand(
      await commands.saveRaWorkingOnNote(
        gameId,
        setId,
        accountUlid,
        achievementId,
        expectedNotes,
        notes,
      ),
    ),
};

export const retroAchievementsCredentials = {
  status: async () => unwrapCommand(await commands.getRaCredentialStatus()),
  store: async (key: string) => unwrapCommand(await commands.storeRaWebApiKey(key)),
  remove: async () => unwrapCommand(await commands.removeRaWebApiKey()),
};

export const trackedRetroArchSignIn = {
  status: async () => unwrapCommand(await commands.getTrackedRetroarchStatus()),
  setUp: async (accountUlid: string, username: string, password: string) =>
    unwrapCommand(await commands.setUpTrackedRetroarch(accountUlid, username, password)),
  remove: async () => unwrapCommand(await commands.removeTrackedRetroarch()),
};

export const launchModePreference = {
  read: async (gameId: number | null) =>
    unwrapCommand(await commands.getLaunchModePreference(gameId)),
  save: async (gameId: number | null, mode: PlayMode | null): Promise<void> => {
    unwrapCommand(await commands.saveLaunchModePreference(gameId, mode));
  },
};

export const notificationProfiles = {
  view: async (gameId: number | null, device: string | null) =>
    unwrapCommand(await commands.getNotificationProfileView(gameId, device)),
  list: async (after: string | null) =>
    unwrapCommand(await commands.getNotificationProfiles(after)),
  presets: async () => unwrapCommand(await commands.getNotificationPresets()),
  /** Replace the draft's scope only if it still has the version the draft opened. */
  replace: async (
    gameId: number | null,
    device: string | null,
    choices: NotificationChoices,
    expectedUpdatedAt: string | null,
  ) =>
    unwrapCommand(
      await commands.replaceNotificationProfile(gameId, device, choices, expectedUpdatedAt),
    ),
};

export const blindMode = {
  read: async () => unwrapCommand(await commands.getBlindMode()),
  save: async (enabled: boolean) => unwrapCommand(await commands.setBlindMode(enabled)),
};

export const memories = {
  list: async (gameId: number | null, revealSpoilers: boolean, after: string | null) =>
    unwrapCommand(await commands.getMemories(gameId, revealSpoilers, after)),
  read: async (memoryId: string) => unwrapCommand(await commands.getMemory(memoryId)),
  /** Ask for an image file. Its contents are copied when the memory is saved. */
  chooseImage: async () => {
    const file = await open({
      title: 'Choose an image for this memory',
      directory: false,
      multiple: false,
      filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
    });
    return typeof file === 'string' ? file : null;
  },
  add: async (fields: MemoryFields_Deserialize, imagePath: string | null) =>
    unwrapCommand(await commands.addMemory(fields, imagePath)),
  /** Change the memory only if it still has the version the edit opened. */
  edit: async (
    memoryId: string,
    expectedUpdatedAt: string,
    fields: MemoryFields_Deserialize,
    image: MemoryImageEdit,
  ) => unwrapCommand(await commands.editMemory(memoryId, expectedUpdatedAt, fields, image)),
  remove: async (memoryId: string, expectedUpdatedAt: string): Promise<void> => {
    unwrapCommand(await commands.removeMemory(memoryId, expectedUpdatedAt));
  },
  /** Save a copy of the image to a new file. Returns null when the person cancels. */
  exportImage: async (memoryId: string, imageType: string) => {
    const extension = imageType.slice('image/'.length).replace('jpeg', 'jpg');
    const destination = await save({
      title: 'Save a copy of this image',
      defaultPath: `memory.${extension}`,
      filters: [{ name: 'Image', extensions: [extension] }],
    });
    if (!destination) return null;
    return unwrapCommand(await commands.exportMemoryImage(memoryId, destination));
  },
  /** The version gives an edited image a new address, so an earlier image is not reused. */
  imageUrl: (memoryId: string, updatedAt: string) =>
    // `convertFileSrc` percent-encodes `/`, so the version joins with `-`, as icon addresses do.
    convertFileSrc(`${memoryId}-${updatedAt.replace(/\D/g, '').slice(0, 32)}`, 'raden-memory'),
};

export const retroAchievementsProfiles = {
  selected: async () => unwrapCommand(await commands.getSelectedRaProfile()),
  find: async (identifier: string) => unwrapCommand(await commands.findRaProfile(identifier)),
  select: async (accountUlid: string | null) =>
    unwrapCommand(await commands.selectRaProfile(accountUlid)),
};

export const saveHistory = {
  list: async (before: string | null) => unwrapCommand(await commands.getSaveHistory(before)),
  open: async (snapshotId: string) =>
    unwrapCommand(await commands.getSaveHistorySelection(snapshotId)),
  compare: async (firstId: string, secondId: string) =>
    unwrapCommand(await commands.compareSaveHistory(firstId, secondId)),
};

export const manualSaves = {
  list: async (copyId: string, before: string | null) =>
    unwrapCommand(await commands.getManualSaveSnapshots(copyId, before)),
  keep: async (copyId: string, copySha256: string) => {
    const path = await open({ title: 'Choose save file', multiple: false, directory: false });
    return typeof path === 'string'
      ? unwrapCommand(await commands.snapshotSelectedSave(copyId, copySha256, path))
      : null;
  },
  exportCopy: async (copyId: string, snapshotId: string, fileName: string) => {
    const destination = await save({ title: 'Export a save copy', defaultPath: fileName });
    return destination
      ? unwrapCommand(await commands.exportManualSaveSnapshot(copyId, snapshotId, destination))
      : null;
  },
};

export const saveHandoff = {
  selectReceipt: async () => {
    const path = await open({
      title: 'Choose save receipt',
      multiple: false,
      directory: false,
      filters: [{ name: 'Save receipt', extensions: ['json'] }],
    });
    return typeof path === 'string' ? path : null;
  },
  selectSave: async () => {
    const path = await open({ title: 'Choose received save', multiple: false, directory: false });
    return typeof path === 'string' ? path : null;
  },
  verify: async (receipt: string, source: string) =>
    unwrapCommand(await commands.verifySaveHandoff(receipt, source)),
  keepCopy: async (receipt: string, source: string, reviewed: SaveComparison) => {
    const destination = await save({ title: 'Keep a separate save copy' });
    return destination
      ? unwrapCommand(await commands.keepSaveHandoffCopy(receipt, source, reviewed, destination))
      : null;
  },
};

export const cartridgeSaveHandoff = {
  selectReceipt: saveHandoff.selectReceipt,
  selectSave: saveHandoff.selectSave,
  review: async (scope: RetroArchPlayScope, receipt: string, save: string) =>
    unwrapCommand(await commands.reviewCartridgeSaveHandoff(scope, receipt, save)),
  keep: async (
    scope: RetroArchPlayScope,
    receipt: string,
    save: string,
    reviewed: CartridgeSaveHandoffReview,
  ) => unwrapCommand(await commands.keepCartridgeSaveHandoff(scope, receipt, save, reviewed)),
};

export const workspaceDiagnostics = {
  preview: async (selection: DiagnosticSelection) =>
    unwrapCommand(await commands.previewWorkspaceDiagnostics(selection)),
  save: async (selection: DiagnosticSelection, fingerprint: string) => {
    const path = await save({
      title: 'Save diagnostic report',
      defaultPath: 'rabbitden-diagnostics.json',
      filters: [{ name: 'JSON report', extensions: ['json'] }],
    });
    if (!path) return null;
    const destination = unwrapCommand(
      await commands.exportWorkspaceDiagnostics(selection, fingerprint, path),
    );
    if (!destination) throw new Error('Saving a diagnostic report is unavailable on this device.');
    return destination;
  },
};

export const workspaceRecovery = {
  selectOutput: () =>
    save({ title: 'Save workspace backup', defaultPath: 'rabbitden-backup.sqlite3' }),
  selectDestinationOutput: () =>
    save({ title: 'Save destination backup', defaultPath: 'rabbitden-destination-backup.sqlite3' }),
  selectArchive: (title = 'Choose workspace backup') =>
    open({ title, multiple: false, directory: false }),
  selectDirectory: () => chooseFolder('Choose a restore folder'),
  backup: async (path: string) => unwrapCommand(await commands.createWorkspaceBackup(path)),
  backupDestination: async (
    destination: RestoreDestination,
    reviewedDatabasePath: string,
    output: string,
  ) =>
    unwrapCommand(
      await commands.createRestoreDestinationBackup(destination, reviewedDatabasePath, output),
    ),
  preview: async (archive: string, destination: RestoreDestination) =>
    unwrapCommand(await commands.previewRestore(archive, destination)),
  restore: async (archive: string, destination: RestoreDestination, fingerprint: string) =>
    unwrapCommand(await commands.restoreWorkspace(archive, destination, fingerprint)),
  reviewChange: async (request: Parameters<typeof commands.reviewWorkspaceChange>[0]) =>
    unwrapCommand(await commands.reviewWorkspaceChange(request)),
  applyChange: async (
    request: Parameters<typeof commands.applyWorkspaceChange>[0],
    fingerprint: string,
  ) => unwrapCommand(await commands.applyWorkspaceChange(request, fingerprint)),
};

export const portableFolders = {
  selectOutput: () =>
    save({ title: 'Save library export', defaultPath: 'rabbitden-library-export.sqlite3' }),
  selectArchive: () =>
    open({ title: 'Open portable library export', multiple: false, directory: false }),
  selectFolder: () => chooseFolder('Choose local library folder'),
  export: async (path: string) => unwrapCommand(await commands.exportPortableFolders(path)),
  readFolders: async (path: string, after: string | null, fingerprint: string | null) =>
    unwrapCommand(await commands.reviewPortableFolders(path, after, fingerprint)),
  readCopies: async (path: string, root: string, after: string | null, fingerprint: string) =>
    unwrapCommand(await commands.reviewPortableCopies(path, root, after, fingerprint)),
  bind: async (path: string, root: string, directory: string, fingerprint: string) =>
    unwrapCommand(await commands.bindPortableFolder(path, root, directory, fingerprint)),
};
