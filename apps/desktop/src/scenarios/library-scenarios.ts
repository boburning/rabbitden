import type {
  Capabilities,
  LibrarySnapshot,
  RaIdentity,
  ScanIssue,
  ScanJob,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';

import type { ApplicationClient } from '../lib/application-client';
import { createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { fixtureLibraryReads } from '../lib/fixture-library';
import { sampleLibrary } from '../lib/samples';

export type LibraryScenario =
  | 'offline'
  | 'read-error'
  | 'read-recovery'
  | 'refresh-error'
  | 'scan-read-error'
  | 'persisted-scan-recovery'
  | 'partial'
  | 'cancel-recording-error'
  | 'scan-recovery';

export async function unavailableAchievementDates(gameId: number, accountUlid: string) {
  return { gameId, accountUlid, state: 'snapshot_unavailable' as const };
}

const fixtureCapabilities: Capabilities = {
  localInventory: true,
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

function handheldFixtureRoot(snapshot: LibrarySnapshot) {
  const root = snapshot.roots.find(({ id }) => id === 'handheld');
  if (!root) throw new Error('The library scenario requires its Handheld folder.');
  return root;
}

export function fixtureScanReport(snapshot: LibrarySnapshot, complete = true): ScanReport {
  const root = handheldFixtureRoot(snapshot);
  return {
    jobId: 'fixture-scan',
    rootId: root.id,
    rootPath: root.path,
    startedAt: '2026-12-02T12:00:00Z',
    completedAt: '2026-12-02T12:00:05Z',
    filesScanned: complete ? 3 : 2,
    filesAdded: 0,
    filesUpdated: 0,
    filesUnchanged: complete ? 3 : 2,
    filesMissing: 0,
    symlinksSkipped: 0,
    complete,
    issueCount: complete ? 0 : 1,
  };
}

/** Used only by stories and tests. Scans change an in-memory fixture, never native storage. */
export function createLibraryScenario(scenario: LibraryScenario): ApplicationClient {
  const snapshot = sampleLibrary();
  let reads = 0;
  let scans = 0;
  let scanFailed = false;
  if (scenario === 'partial') snapshot.lastScan = fixtureScanReport(snapshot, false);
  const source = createFixtureClient(`scenario-${scenario}`, snapshot, true, [
    {
      path: `${handheldFixtureRoot(snapshot).path}/Pocket Circuit.gb`,
      code: 'file_unreadable',
      message: 'The file could not be read. Its previous observation has been retained.',
    },
  ]);
  const fixture: ApplicationClient = {
    ...source,
    environment: 'fixture',
    readLibraryOverview: async () => {
      reads += 1;
      if (
        scenario === 'read-error' ||
        ((scenario === 'read-recovery' || scenario === 'persisted-scan-recovery') && reads === 1) ||
        (scenario === 'scan-read-error' && scanFailed) ||
        (scenario === 'refresh-error' && reads === 2)
      )
        throw new ApplicationError({
          code: 'database_error',
          message:
            scenario === 'scan-read-error' && reads > 2
              ? 'The local library is still unavailable. Your files are unchanged.'
              : 'The local library could not be opened. Your files are unchanged.',
        });
      return source.readLibraryOverview();
    },
    readScanActivity: async () => {
      if (scenario === 'read-recovery' && reads < 2)
        throw new ApplicationError({
          code: 'database_error',
          message: 'The local library could not be opened. Your files are unchanged.',
        });
      return { latest: null, lastCompletedAt: snapshot.lastScan?.completedAt ?? null };
    },
    readCapabilities: async () => ({ ...fixtureCapabilities }),
    selectFolder: async () => handheldFixtureRoot(snapshot).path,
    refreshRoot: async (rootId) => {
      const root = snapshot.roots.find(({ id }) => id === rootId);
      if (!root) throw new Error('Unexpected fixture root');
      return fixture.scanFolder(root.path);
    },
    scanFolder: async () => {
      if (scenario === 'scan-read-error') {
        scanFailed = true;
        throw new ApplicationError({
          code: 'database_error',
          message: 'The scan could not save its results.',
        });
      }
      scans += 1;
      snapshot.lastScan = {
        ...fixtureScanReport(snapshot, scenario !== 'partial'),
        jobId: `fixture-scan-${scans}`,
      };
      return structuredClone(snapshot.lastScan);
    },
  };
  if (scenario === 'persisted-scan-recovery')
    return scanRecoveryFixture(fixture, snapshot, 'interrupted');
  return scenario === 'scan-recovery' || scenario === 'cancel-recording-error'
    ? scanRecoveryFixture(fixture, snapshot, undefined, scenario === 'cancel-recording-error')
    : fixture;
}

export function createScanActivityScenario(resumed = false) {
  const snapshot = sampleLibrary();
  return scanRecoveryFixture(
    {
      ...createFixtureClient('scenario-managed-scan', snapshot, true),
      environment: 'fixture',
      readCapabilities: async () => ({ ...fixtureCapabilities }),
      selectFolder: async () => handheldFixtureRoot(snapshot).path,
    },
    snapshot,
    resumed ? 'running' : undefined,
  );
}

function scanRecoveryFixture(
  fixture: ApplicationClient,
  snapshot: LibrarySnapshot,
  initialState?: 'running' | 'interrupted',
  recordingFailure = false,
) {
  const report = fixtureScanReport(snapshot);
  const jobs: ScanJob[] = [];
  const listeners = new Set<(update: ScanUpdate | null) => void>();
  let rejectActiveScan: ((reason: Error) => void) | undefined;
  function runningJob(rootPath: string, refreshRootId: string | null = null): ScanJob {
    return {
      id: 'fixture-scan',
      rootPath,
      rebindRootId: null,
      refreshRootId,
      retryOf: null,
      state: 'running',
      cancelRequested: false,
      filesExamined: 3,
      startedAt: report.startedAt,
      updatedAt: report.startedAt,
      errorCode: null,
    };
  }
  if (initialState) jobs.unshift({ ...runningJob(report.rootPath), state: initialState });
  function announce(job: ScanJob) {
    for (const handler of listeners) {
      handler({
        jobId: job.id,
        rootPath: job.rootPath,
        state: job.state,
        filesExamined: job.filesExamined,
      });
    }
  }
  function scanFolder(path: string, refreshRootId: string | null = null): Promise<ScanReport> {
    return new Promise((_, reject) => {
      if (jobs.length > 0 || path !== report.rootPath) {
        reject(new Error('Unexpected fixture scan'));
        return;
      }
      rejectActiveScan = reject;
      const job = runningJob(path, refreshRootId);
      jobs.unshift(job);
      announce(job);
    });
  }
  return {
    ...fixture,
    finishWithoutEvent() {
      const job = jobs[0];
      if (!job || job.state !== 'running') throw new Error('Fixture has no running scan');
      job.state = 'completed';
      job.updatedAt = report.completedAt;
      snapshot.lastScan = report;
    },
    failActiveScan() {
      const job = jobs[0];
      if (!job || job.state !== 'running' || !rejectActiveScan) {
        throw new Error('Fixture has no running scan to fail');
      }
      job.state = 'failed';
      job.updatedAt = report.completedAt;
      job.errorCode = 'database_error';
      announce(job);
      rejectActiveScan(
        new ApplicationError({ code: 'database_error', message: 'Fixture publication failed.' }),
      );
      rejectActiveScan = undefined;
    },
    readScanActivity: async () => ({
      latest: jobs[0] ? structuredClone(jobs[0]) : null,
      lastCompletedAt: jobs.find((job) => job.state === 'completed')?.updatedAt ?? null,
    }),
    watchScanUpdates: async (handler) => {
      listeners.add(handler);
      return () => listeners.delete(handler);
    },
    scanFolder,
    refreshRoot: async (rootId: string) => {
      const root = snapshot.roots.find(({ id }) => id === rootId);
      if (!root) throw new Error('Unexpected fixture root');
      return scanFolder(root.path, rootId);
    },
    cancelScan: async (jobId) => {
      const job = jobs[0];
      if (!job || job.id !== jobId || job.state !== 'running' || !rejectActiveScan) {
        throw new Error('Unexpected fixture cancellation');
      }
      // A failed final write leaves the persisted job running, with cancellation requested.
      job.state = recordingFailure ? 'running' : 'cancelled';
      job.cancelRequested = true;
      job.errorCode = recordingFailure ? null : 'scan_cancelled';
      announce(job);
      rejectActiveScan(
        new ApplicationError({
          code: 'scan_cancelled',
          recordingCode: recordingFailure ? 'database_error' : null,
          message: recordingFailure
            ? 'The scan was cancelled, but its final status could not be saved.'
            : 'Fixture scan cancelled',
        }),
      );
      rejectActiveScan = undefined;
      return structuredClone(job);
    },
    retryScan: async (jobId) => {
      const previous = jobs[0];
      if (
        !previous ||
        previous.id !== jobId ||
        !['cancelled', 'failed', 'interrupted'].includes(previous.state)
      ) {
        throw new Error('Unexpected fixture retry');
      }
      snapshot.lastScan = { ...report, jobId: 'fixture-retry' };
      const completed: ScanJob = {
        ...previous,
        id: 'fixture-retry',
        retryOf: previous.id,
        state: 'completed',
        cancelRequested: false,
        updatedAt: report.completedAt,
        errorCode: null,
      };
      jobs.unshift(completed);
      announce(completed);
      return structuredClone(snapshot.lastScan);
    },
  } satisfies ApplicationClient & { finishWithoutEvent(): void; failActiveScan(): void };
}

export function createPagedLibraryScenario({ raChecks = false }: { raChecks?: boolean } = {}) {
  const snapshot = sampleLibrary();
  const firstEntry = snapshot.entries[0];
  if (!firstEntry) throw new Error('The paged scenario needs a synthetic source entry.');
  const entry = firstEntry;
  snapshot.entries = Array.from({ length: 123 }, (_, index) => {
    const fileName = `Synthetic file ${String(index + 1).padStart(3, '0')}.bin`;
    const rootId = index < 75 ? 'console' : 'handheld';
    return {
      ...entry,
      id: `paged-${index + 1}`,
      rootId,
      fileName,
      relativePath: fileName,
      path: `/example/Games/${rootId === 'console' ? 'Console' : 'Handheld'}/${fileName}`,
      extension: 'bin',
      availability: index % 3 === 0 ? 'missing' : 'present',
    };
  });
  const issues: ScanIssue[] = Array.from({ length: 57 }, (_, index) => ({
    path: `/example/Games/Handheld/Unreadable ${String(index + 1).padStart(3, '0')}.bin`,
    code: 'file_unreadable',
    message: `Synthetic diagnostic ${String(index + 1).padStart(3, '0')}. The previous observation was retained.`,
  }));
  snapshot.lastScan = { ...fixtureScanReport(snapshot, false), issueCount: issues.length };
  let revision = 0;
  const source = {
    ...createFixtureClient('scenario-paged-library', snapshot, true, issues),
    ...fixtureLibraryReads(snapshot, issues, () => `fixture-revision-${revision}`),
  };
  let pageFailure = false;
  let issueFailure = false;
  let issueReads = 0;
  let publishBeforePage = false;
  const identities = new Map<string, RaIdentity>();
  const retroAchievements = {
    read: async (copyId, systemId) => {
      const identity = identities.get(copyId);
      return {
        identity: identity ?? { copyId, systemId, observation: null, state: 'unobserved' },
        ownership: identity ? { state: 'unknown' } : { state: 'hash_unavailable' },
      };
    },
    readSavedGame: async () => null,
    check: async (copyId, systemId) => {
      const copy = snapshot.entries.find((candidate) => candidate.id === copyId);
      if (!copy) throw new Error('The checked fixture copy must exist.');
      const observation = {
        raHash: 'e'.repeat(32),
        fileSha256: copy.sha256,
        engineVersion: 'fixture',
        readerVersion: 'fixture',
        validatorVersion: 'fixture',
      };
      const identity: RaIdentity = {
        copyId,
        systemId,
        observation: { ...observation, observedAt: '2026-12-03T12:00:00Z' },
        state: 'unknown',
      };
      identities.set(copyId, identity);
      revision += 1;
      return {
        probe: { copyId, systemId, result: { state: 'computed', ...observation } },
        identity,
      };
    },
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {
      throw new Error('This fixture has no selected RetroAchievements profile.');
    },
  } satisfies NonNullable<ApplicationClient['retroAchievements']>;
  const listeners = new Set<(update: ScanUpdate | null) => void>();
  function publishRevision(notify = false) {
    revision += 1;
    if (snapshot.lastScan)
      snapshot.lastScan = { ...snapshot.lastScan, jobId: `fixture-revision-${revision}` };
    const fileName = `Synthetic file ${String(snapshot.entries.length + 1).padStart(3, '0')}.bin`;
    snapshot.entries.push({
      ...entry,
      id: `published-${revision}`,
      rootId: 'console',
      fileName,
      relativePath: fileName,
      path: `/example/Games/Console/${fileName}`,
      extension: 'bin',
    });
    if (notify && snapshot.lastScan) {
      for (const handler of listeners)
        handler({
          jobId: snapshot.lastScan.jobId,
          rootPath: snapshot.lastScan.rootPath,
          state: 'completed',
          filesExamined: snapshot.entries.length,
        });
    }
  }
  return {
    ...source,
    environment: 'fixture',
    retroAchievements: raChecks ? retroAchievements : null,
    readCapabilities: async () => ({ ...fixtureCapabilities }),
    get issueReads() {
      return issueReads;
    },
    publishRevision,
    watchScanUpdates: async (handler) => {
      listeners.add(handler);
      return () => listeners.delete(handler);
    },
    publishBeforeNextPageRead() {
      publishBeforePage = true;
    },
    failNextPageRead() {
      pageFailure = true;
    },
    failNextIssueRead() {
      issueFailure = true;
    },
    readLibraryPage: async (request) => {
      if (publishBeforePage) {
        publishBeforePage = false;
        publishRevision();
      }
      if (pageFailure) {
        pageFailure = false;
        throw new ApplicationError({
          code: 'database_error',
          message: 'The requested file page could not be read.',
        });
      }
      return source.readLibraryPage(request);
    },
    readScanIssues: async (request) => {
      issueReads += 1;
      if (issueFailure) {
        issueFailure = false;
        throw new ApplicationError({
          code: 'database_error',
          message: 'The requested issue page could not be read.',
        });
      }
      return source.readScanIssues(request);
    },
  } satisfies ApplicationClient & {
    readonly issueReads: number;
    publishRevision(notify?: boolean): void;
    publishBeforeNextPageRead(): void;
    failNextPageRead(): void;
    failNextIssueRead(): void;
  };
}
