import type {
  Capabilities,
  LibraryOverview,
  LibraryPage,
  LibraryPageRequest,
  LibrarySnapshot,
  ScanActivity,
  ScanIssue,
  ScanIssuePage,
  ScanIssuePageRequest,
  ScanJob,
  ScanJobPage,
  ScanJobPageRequest,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';

import { fixtureLibraryReads } from './fixture-library';
import { emptyLibrary } from './library-state';
import {
  androidInventory,
  cachedGameIconUrl,
  cachedGamePageIconUrl,
  cancelScan,
  catalogPatchPreparation,
  chooseFolder,
  getCapabilities,
  getLibraryOverview,
  getLibraryPage,
  getScanActivity,
  getScanIssues,
  getScanJobPage,
  importSavedPublicCatalog,
  savedPublicHashPage,
  isNative,
  launchModePreference,
  locateCartridge,
  notificationProfiles,
  memories,
  blindMode,
  nesPatchPreparation,
  portableFolders,
  ppssppPlay,
  previewRaChecklistLink,
  checkRaChecklistSavedRoutes,
  adoptRaGameChecklist,
  publicCatalog,
  raContentAdvisories,
  raPlayerGoal,
  savedRaGoals,
  raGameWrapUps,
  raWorkingOn,
  raWorkingOnNotes,
  rebindRoot,
  folderWatch,
  reconcileFolders,
  readSavedMatchingListings,
  refreshRoot,
  retroAchievements,
  retroAchievementsCredentials,
  trackedRetroArchSignIn,
  retroAchievementsProfiles,
  homeGameChoice,
  savedLibraryGames,
  manualShelves,
  smartShelves,
  shelfChecklistRevisions,
  exportReviewedDiscPlaylist,
  exportShelfChecklistReference,
  savedGameMembership,
  readSavedGameCredits,
  readSavedGameSetProgress,
  retroAchievementsSets,
  retroArchSetup,
  reviewCueSheet,
  reviewDiscGdi,
  reviewDiscPbp,
  reviewDiscChd,
  compareDiscChdParent,
  reviewDiscToc,
  reviewDiscCcd,
  reviewDiscMds,
  reviewDiscWbfs,
  reviewDiscUsbExtreme,
  reviewDiscPlaylist,
  verifyDiscPlaylistTracks,
  retryScan,
  scanLibrary,
  verifiedNesCopy,
  verifiedGameBoyCopy,
  verifiedGameBoyColorCopy,
  verifiedGameBoyAdvanceCopy,
  verifiedSuperNintendoCopy,
  verifiedNintendo64Copy,
  verifiedMegaDriveCopy,
  verifiedMasterSystemCopy,
  verifiedGameGearCopy,
  verifiedSega32XCopy,
  verifiedSg1000Copy,
  verifiedAtari2600Copy,
  verifiedAtari7800Copy,
  verifiedAtariLynxCopy,
  verifiedAtariJaguarCopy,
  verifiedNeoGeoPocketCopy,
  verifiedWonderSwanCopy,
  verifiedVirtualBoyCopy,
  verifiedPokemonMiniCopy,
  verifiedNintendoDsCopy,
  verifiedNintendoDsiCopy,
  exportPreparedCopyReceipt,
  openPreparedCopyReceipt,
  preparedCopyHistory,
  verifyPreparedCopyReceipt,
  verifiedFamicomDiskCopy,
  verifiedPc8800DiskCopy,
  verifiedElektorTvcCopy,
  verifiedUzeboxCopy,
  verifiedAmstradCpcDiskCopy,
  verifiedApple2ProDosCopy,
  verifiedApple2ContainerCopy,
  verifiedMsxCassetteCopy,
  verifiedArduboyPackageCopy,
  verifiedMegaDuckCopy,
  verifiedNeoGeoCopy,
  verifiedColecoVisionCopy,
  verifiedVectrexCopy,
  verifiedChannelFCopy,
  verifiedSupervisionCopy,
  verifiedPcEngineCopy,
  watchScanUpdates,
  workspaceDiagnostics,
  workspaceRecovery,
  cartridgeSaveHandoff,
  saveHandoff,
  saveHistory,
  manualSaves,
} from './native';
import { sampleLibrary } from './samples';

/** The frontend depends on this application contract, not a transport or database. */
export interface ApplicationClient {
  readonly id: string;
  readonly environment: 'native' | 'preview' | 'fixture';
  readonly samples: boolean;
  readonly publicCatalog: typeof publicCatalog | null;
  readonly cachedGameIconUrl?: typeof cachedGameIconUrl;
  readonly cachedGamePageIconUrl?: typeof cachedGamePageIconUrl;
  readonly homeGameChoice?: typeof homeGameChoice;
  readonly savedLibraryGames: typeof savedLibraryGames | null;
  readonly smartShelves?: typeof smartShelves;
  readonly manualShelves:
    | (Omit<typeof manualShelves, 'notes'> & { notes: (typeof manualShelves)['notes'] | null })
    | null;
  readonly shelfChecklistRevisions: typeof shelfChecklistRevisions | null;
  readonly exportShelfChecklistReference?: typeof exportShelfChecklistReference;
  readonly savedGameMembership: typeof savedGameMembership | null;
  readonly readSavedGameCredits?: typeof readSavedGameCredits;
  readonly readSavedGameSetProgress?: typeof readSavedGameSetProgress;
  readonly importSavedPublicCatalog: typeof importSavedPublicCatalog | null;
  readonly savedPublicHashPage: typeof savedPublicHashPage | null;
  readonly recovery: typeof workspaceRecovery | null;
  readonly diagnostics?: typeof workspaceDiagnostics;
  readonly cartridgeSaveHandoff?: typeof cartridgeSaveHandoff;
  readonly saveHandoff: typeof saveHandoff | null;
  readonly saveHistory?: Omit<typeof saveHistory, 'compare'> &
    Partial<Pick<typeof saveHistory, 'compare'>>;
  readonly manualSaves: typeof manualSaves | null;
  readonly retroAchievements: typeof retroAchievements | null;
  readonly readSavedMatchingListings?: typeof readSavedMatchingListings;
  readonly retroAchievementsCredentials: typeof retroAchievementsCredentials | null;
  readonly trackedRetroArchSignIn?: typeof trackedRetroArchSignIn;
  readonly launchModePreference: typeof launchModePreference | null;
  readonly notificationProfiles: typeof notificationProfiles | null;
  readonly memories: typeof memories | null;
  readonly blindMode: typeof blindMode | null;
  readonly retroAchievementsProfiles: typeof retroAchievementsProfiles | null;
  readonly retroAchievementsSets: typeof retroAchievementsSets | null;
  readonly previewRaChecklistLink: typeof previewRaChecklistLink | null;
  readonly checkRaChecklistSavedRoutes: typeof checkRaChecklistSavedRoutes | null;
  readonly adoptRaGameChecklist: typeof adoptRaGameChecklist | null;
  readonly raContentAdvisories: typeof raContentAdvisories | null;
  readonly raPlayerGoal: typeof raPlayerGoal | null;
  readonly savedRaGoals: typeof savedRaGoals | null;
  readonly raGameWrapUps?: typeof raGameWrapUps;
  readonly raWorkingOn: typeof raWorkingOn | null;
  readonly raWorkingOnNotes: typeof raWorkingOnNotes | null;
  readonly retroArchSetup: typeof retroArchSetup | null;
  readonly ppssppPlay: typeof ppssppPlay | null;
  readonly nesPatchPreparation: typeof nesPatchPreparation | null;
  readonly catalogPatchPreparation: typeof catalogPatchPreparation | null;
  readonly verifiedNesCopy: typeof verifiedNesCopy | null;
  readonly verifiedGameBoyCopy: typeof verifiedGameBoyCopy | null;
  readonly verifiedGameBoyColorCopy: typeof verifiedGameBoyColorCopy | null;
  readonly verifiedGameBoyAdvanceCopy: typeof verifiedGameBoyAdvanceCopy | null;
  readonly verifiedSuperNintendoCopy: typeof verifiedSuperNintendoCopy | null;
  readonly verifiedNintendo64Copy: typeof verifiedNintendo64Copy | null;
  readonly verifiedMegaDriveCopy: typeof verifiedMegaDriveCopy | null;
  readonly verifiedMasterSystemCopy: typeof verifiedMasterSystemCopy | null;
  readonly verifiedGameGearCopy: typeof verifiedGameGearCopy | null;
  readonly verifiedSega32XCopy: typeof verifiedSega32XCopy | null;
  readonly verifiedSg1000Copy: typeof verifiedSg1000Copy | null;
  readonly verifiedAtari2600Copy: typeof verifiedAtari2600Copy | null;
  readonly verifiedAtari7800Copy: typeof verifiedAtari7800Copy | null;
  readonly verifiedAtariLynxCopy: typeof verifiedAtariLynxCopy | null;
  readonly verifiedAtariJaguarCopy: typeof verifiedAtariJaguarCopy | null;
  readonly verifiedNeoGeoPocketCopy: typeof verifiedNeoGeoPocketCopy | null;
  readonly verifiedWonderSwanCopy: typeof verifiedWonderSwanCopy | null;
  readonly verifiedVirtualBoyCopy: typeof verifiedVirtualBoyCopy | null;
  readonly verifiedPokemonMiniCopy: typeof verifiedPokemonMiniCopy | null;
  readonly verifiedNintendoDsCopy: typeof verifiedNintendoDsCopy | null;
  readonly verifiedColecoVisionCopy: typeof verifiedColecoVisionCopy | null;
  readonly verifiedVectrexCopy: typeof verifiedVectrexCopy | null;
  readonly verifiedChannelFCopy: typeof verifiedChannelFCopy | null;
  readonly verifiedSupervisionCopy: typeof verifiedSupervisionCopy | null;
  readonly verifiedPcEngineCopy: typeof verifiedPcEngineCopy | null;
  readonly verifiedArduboyPackageCopy: typeof verifiedArduboyPackageCopy | null;
  readonly verifiedMegaDuckCopy: typeof verifiedMegaDuckCopy | null;
  readonly verifiedNeoGeoCopy: typeof verifiedNeoGeoCopy | null;
  readonly verifiedNintendoDsiCopy: typeof verifiedNintendoDsiCopy | null;
  readonly exportPreparedCopyReceipt?: typeof exportPreparedCopyReceipt;
  readonly openPreparedCopyReceipt?: typeof openPreparedCopyReceipt;
  readonly preparedCopyHistory?: typeof preparedCopyHistory;
  readonly verifyPreparedCopyReceipt?: typeof verifyPreparedCopyReceipt;
  readonly verifiedFamicomDiskCopy: typeof verifiedFamicomDiskCopy | null;
  readonly verifiedElektorTvcCopy: typeof verifiedElektorTvcCopy | null;
  readonly verifiedUzeboxCopy: typeof verifiedUzeboxCopy | null;
  readonly verifiedPc8800DiskCopy: typeof verifiedPc8800DiskCopy | null;
  readonly verifiedAmstradCpcDiskCopy: typeof verifiedAmstradCpcDiskCopy | null;
  readonly verifiedApple2ProDosCopy: typeof verifiedApple2ProDosCopy | null;
  readonly verifiedApple2ContainerCopy: typeof verifiedApple2ContainerCopy | null;
  readonly verifiedMsxCassetteCopy: typeof verifiedMsxCassetteCopy | null;
  readonly locateCartridge: typeof locateCartridge | null;
  readonly reviewDiscPlaylist: typeof reviewDiscPlaylist | null;
  readonly exportReviewedDiscPlaylist?: typeof exportReviewedDiscPlaylist;
  readonly verifyDiscPlaylistTracks: typeof verifyDiscPlaylistTracks | null;
  readonly reviewCueSheet: typeof reviewCueSheet | null;
  readonly reviewDiscGdi: typeof reviewDiscGdi | null;
  readonly reviewDiscPbp: typeof reviewDiscPbp | null;
  readonly reviewDiscChd: typeof reviewDiscChd | null;
  readonly compareDiscChdParent: typeof compareDiscChdParent | null;
  readonly reviewDiscToc: typeof reviewDiscToc | null;
  readonly reviewDiscCcd: typeof reviewDiscCcd | null;
  readonly reviewDiscMds: typeof reviewDiscMds | null;
  readonly reviewDiscWbfs: typeof reviewDiscWbfs | null;
  readonly reviewDiscUsbExtreme: typeof reviewDiscUsbExtreme | null;
  readonly portable: typeof portableFolders | null;
  readonly androidInventory: typeof androidInventory | null;
  readonly folderWatch: typeof folderWatch | null;
  readonly reconcileFolders: typeof reconcileFolders | null;
  readonly rebindRoot: typeof rebindRoot | null;
  readLibraryOverview(): Promise<LibraryOverview>;
  readLibraryPage(request: LibraryPageRequest): Promise<LibraryPage>;
  readScanIssues(request: ScanIssuePageRequest): Promise<ScanIssuePage>;
  readCapabilities(): Promise<Capabilities>;
  selectFolder(title?: string): Promise<string | null>;
  scanFolder(rootPath: string): Promise<ScanReport>;
  refreshRoot(rootId: string): Promise<ScanReport>;
  readScanActivity(): Promise<ScanActivity>;
  readScanJobPage(request: ScanJobPageRequest): Promise<ScanJobPage>;
  cancelScan(jobId: string): Promise<ScanJob>;
  retryScan(jobId: string): Promise<ScanReport>;
  watchScanUpdates(handler: (update: ScanUpdate | null) => void): Promise<() => void>;
}

const nativeClient: ApplicationClient = {
  id: 'native',
  environment: 'native',
  samples: false,
  publicCatalog,
  cachedGameIconUrl,
  cachedGamePageIconUrl,
  homeGameChoice,
  savedLibraryGames,
  manualShelves,
  smartShelves,
  shelfChecklistRevisions,
  exportShelfChecklistReference,
  savedGameMembership,
  readSavedGameCredits,
  readSavedGameSetProgress,
  importSavedPublicCatalog,
  savedPublicHashPage,
  recovery: workspaceRecovery,
  diagnostics: workspaceDiagnostics,
  cartridgeSaveHandoff,
  saveHandoff,
  saveHistory,
  manualSaves,
  portable: portableFolders,
  retroAchievements,
  readSavedMatchingListings,
  retroAchievementsCredentials,
  trackedRetroArchSignIn,
  launchModePreference,
  notificationProfiles,
  memories,
  blindMode,
  retroAchievementsProfiles,
  retroAchievementsSets,
  previewRaChecklistLink,
  checkRaChecklistSavedRoutes,
  adoptRaGameChecklist,
  raContentAdvisories,
  raPlayerGoal,
  savedRaGoals,
  raGameWrapUps,
  raWorkingOn,
  raWorkingOnNotes,
  retroArchSetup,
  ppssppPlay,
  nesPatchPreparation,
  catalogPatchPreparation,
  verifiedNesCopy,
  verifiedGameBoyCopy,
  verifiedGameBoyColorCopy,
  verifiedGameBoyAdvanceCopy,
  verifiedSuperNintendoCopy,
  verifiedNintendo64Copy,
  verifiedMegaDriveCopy,
  verifiedMasterSystemCopy,
  verifiedGameGearCopy,
  verifiedSega32XCopy,
  verifiedSg1000Copy,
  verifiedAtari2600Copy,
  verifiedAtari7800Copy,
  verifiedAtariLynxCopy,
  verifiedAtariJaguarCopy,
  verifiedNeoGeoPocketCopy,
  verifiedWonderSwanCopy,
  verifiedVirtualBoyCopy,
  verifiedPokemonMiniCopy,
  verifiedNintendoDsCopy,
  verifiedNintendoDsiCopy,
  exportPreparedCopyReceipt,
  openPreparedCopyReceipt,
  preparedCopyHistory,
  verifyPreparedCopyReceipt,
  verifiedFamicomDiskCopy,
  verifiedPc8800DiskCopy,
  verifiedElektorTvcCopy,
  verifiedUzeboxCopy,
  verifiedAmstradCpcDiskCopy,
  verifiedApple2ProDosCopy,
  verifiedApple2ContainerCopy,
  verifiedMsxCassetteCopy,
  verifiedArduboyPackageCopy,
  verifiedMegaDuckCopy,
  verifiedNeoGeoCopy,
  verifiedColecoVisionCopy,
  verifiedVectrexCopy,
  verifiedChannelFCopy,
  verifiedSupervisionCopy,
  verifiedPcEngineCopy,
  locateCartridge,
  reviewDiscPlaylist,
  exportReviewedDiscPlaylist,
  verifyDiscPlaylistTracks,
  reviewCueSheet,
  reviewDiscGdi,
  reviewDiscPbp,
  reviewDiscChd,
  compareDiscChdParent,
  reviewDiscToc,
  reviewDiscCcd,
  reviewDiscMds,
  reviewDiscWbfs,
  reviewDiscUsbExtreme,
  androidInventory,
  folderWatch,
  reconcileFolders,
  rebindRoot,
  readLibraryOverview: getLibraryOverview,
  readLibraryPage: getLibraryPage,
  readScanIssues: getScanIssues,
  readCapabilities: getCapabilities,
  selectFolder: chooseFolder,
  scanFolder: scanLibrary,
  refreshRoot,
  readScanActivity: getScanActivity,
  readScanJobPage: getScanJobPage,
  cancelScan,
  retryScan,
  watchScanUpdates,
};

const previewCapabilities: Capabilities = {
  localInventory: false,
  androidLibrary: false,
  raIdentification: false,
  accountSync: false,
  raWebApiCredentials: false,
  retroarchSetup: false,
  retroarchSetupProfile: null,
  emulatorLaunch: false,
  retroarchGameBoyPlay: false,
  retroarchGameBoyColorTemporaryPlay: false,
  retroarchSuperNintendoTemporaryPlay: false,
  retroarchGameBoyAdvanceTemporaryPlay: false,
  retroarchNesTemporaryPlay: false,
  ppssppHomebrewPlay: false,
  ppssppPackage: null,
  patching: false,
  verifiedNesCopy: false,
  verifiedGameBoyCopy: false,
  verifiedSuperNintendoCopy: false,
  verifiedNintendo64Copy: false,
  verifiedMegaDriveCopy: false,
  verifiedMasterSystemAndGameGearCopy: false,
  verifiedSega32xAndSg1000Copy: false,
  verifiedAtariCopy: false,
  verifiedPocketAndWonderswanCopy: false,
  verifiedVirtualBoyAndPokemonMiniCopy: false,
  verifiedNintendoDsCopy: false,
  verifiedDedicatedCartridgeCopy: false,
  verifiedFamicomDiskCopy: false,
  creatorStudio: false,
  offlineProxy: false,
};

/** Read-only fixtures are replaceable without adding a second native implementation. */
export function createFixtureClient(
  id: string,
  snapshot: LibrarySnapshot,
  samples = false,
  issues: readonly ScanIssue[] = [],
): ApplicationClient {
  return {
    id,
    environment: 'preview',
    samples,
    publicCatalog: null,
    savedLibraryGames: null,
    manualShelves: null,
    shelfChecklistRevisions: null,
    savedGameMembership: null,
    importSavedPublicCatalog: null,
    savedPublicHashPage: null,
    recovery: null,
    saveHandoff: null,
    manualSaves: null,
    portable: null,
    retroAchievements: null,
    retroAchievementsCredentials: null,
    launchModePreference: null,
    notificationProfiles: null,
    memories: null,
    blindMode: null,
    retroAchievementsProfiles: null,
    retroAchievementsSets: null,
    previewRaChecklistLink: null,
    checkRaChecklistSavedRoutes: null,
    adoptRaGameChecklist: null,
    raContentAdvisories: null,
    raPlayerGoal: null,
    savedRaGoals: null,
    raWorkingOn: null,
    raWorkingOnNotes: null,
    retroArchSetup: null,
    ppssppPlay: null,
    nesPatchPreparation: null,
    catalogPatchPreparation: null,
    verifiedNesCopy: null,
    verifiedGameBoyCopy: null,
    verifiedGameBoyColorCopy: null,
    verifiedGameBoyAdvanceCopy: null,
    verifiedSuperNintendoCopy: null,
    verifiedNintendo64Copy: null,
    verifiedMegaDriveCopy: null,
    verifiedMasterSystemCopy: null,
    verifiedGameGearCopy: null,
    verifiedSega32XCopy: null,
    verifiedSg1000Copy: null,
    verifiedAtari2600Copy: null,
    verifiedAtari7800Copy: null,
    verifiedAtariLynxCopy: null,
    verifiedAtariJaguarCopy: null,
    verifiedNeoGeoPocketCopy: null,
    verifiedWonderSwanCopy: null,
    verifiedVirtualBoyCopy: null,
    verifiedPokemonMiniCopy: null,
    verifiedNintendoDsCopy: null,
    verifiedColecoVisionCopy: null,
    verifiedVectrexCopy: null,
    verifiedChannelFCopy: null,
    verifiedSupervisionCopy: null,
    verifiedPcEngineCopy: null,
    verifiedArduboyPackageCopy: null,
    verifiedMegaDuckCopy: null,
    verifiedNeoGeoCopy: null,
    verifiedNintendoDsiCopy: null,
    verifiedFamicomDiskCopy: null,
    verifiedPc8800DiskCopy: null,
    verifiedElektorTvcCopy: null,
    verifiedUzeboxCopy: null,
    verifiedAmstradCpcDiskCopy: null,
    verifiedApple2ProDosCopy: null,
    verifiedApple2ContainerCopy: null,
    verifiedMsxCassetteCopy: null,
    locateCartridge: null,
    reviewDiscPlaylist: null,
    verifyDiscPlaylistTracks: null,
    reviewCueSheet: null,
    reviewDiscGdi: null,
    reviewDiscPbp: null,
    reviewDiscChd: null,
    compareDiscChdParent: null,
    reviewDiscToc: null,
    reviewDiscCcd: null,
    reviewDiscMds: null,
    reviewDiscWbfs: null,
    reviewDiscUsbExtreme: null,
    androidInventory: null,
    folderWatch: null,
    reconcileFolders: null,
    rebindRoot: null,
    ...fixtureLibraryReads(snapshot, issues),
    readCapabilities: async () => ({ ...previewCapabilities }),
    selectFolder: async () => {
      throw new Error(
        'Choose a folder in the desktop application. Browser previews cannot scan your device.',
      );
    },
    scanFolder: async () => {
      throw new Error('Scanning requires the desktop application. Preview files are synthetic.');
    },
    refreshRoot: async () => {
      throw new Error('Rescanning requires the desktop application. Preview files are synthetic.');
    },
    readScanActivity: async () => ({ latest: null, lastCompletedAt: null }),
    readScanJobPage: async () => ({ jobs: [], nextCursor: null }),
    cancelScan: async () => {
      throw new Error('There is no active scan in this preview.');
    },
    retryScan: async () => {
      throw new Error('There is no scan to retry in this preview.');
    },
    watchScanUpdates: async () => () => undefined,
  };
}

const emptyPreviewClient = createFixtureClient('preview-empty', emptyLibrary);
export const samplePreviewClient = createFixtureClient('preview-samples', sampleLibrary(), true);
export const defaultClient = isNative ? nativeClient : emptyPreviewClient;
