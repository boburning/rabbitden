import type {
  Capabilities,
  LibrarySnapshot,
  ScanJob,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';
import type { ApplicationClient } from '../lib/application-client';
import { createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { sampleLibrary } from '../lib/samples';

export type LibraryScenario =
  | 'offline'
  | 'read-error'
  | 'read-recovery'
  | 'refresh-error'
  | 'scan-read-error'
  | 'persisted-scan-recovery'
  | 'partial'
  | 'paged'
  | 'page-recovery'
  | 'scan-recovery';

const fixtureCapabilities: Capabilities = {
  localInventory: true,
  raIdentification: false,
  accountSync: false,
  emulatorLaunch: false,
  patching: false,
  creatorStudio: false,
  offlineProxy: false,
};

export function fixtureScanReport(snapshot: LibrarySnapshot, complete = true): ScanReport {
  const root = snapshot.roots[0];
  if (!root) throw new Error('The library scenario requires a synthetic folder.');
  return {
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
    failedFiles: complete ? 0 : 1,
    complete,
    issues: complete
      ? []
      : [
          {
            path: `${root.path}/Pocket Circuit.gb`,
            code: 'read_error',
            message: 'The file could not be read. Its previous observation has been retained.',
          },
        ],
  };
}

/** Used only by stories and tests. Scans change an in-memory fixture, never native storage. */
export function createLibraryScenario(scenario: LibraryScenario): ApplicationClient {
  const snapshot = sampleLibrary();
  if (scenario === 'paged') {
    const template = snapshot.entries[0];
    if (!template) throw new Error('The paged fixture needs a file template.');
    snapshot.entries = Array.from({ length: 52 }, (_, index) => {
      const name = `Synthetic ${String(index + 1).padStart(2, '0')}.gbc`;
      return {
        ...template,
        id: `paged-${index + 1}`,
        relativePath: name,
        fileName: name,
        path: `/example/Games/Handheld/${name}`,
      };
    });
  }
  let reads = 0;
  let pageReads = 0;
  let scanFailed = false;
  if (scenario === 'partial') snapshot.lastScan = fixtureScanReport(snapshot, false);
  const preview = createFixtureClient(`scenario-${scenario}`, snapshot, true);
  const fixture: ApplicationClient = {
    ...preview,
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
      return preview.readLibraryOverview();
    },
    readScanJobs: async () => {
      if (scenario === 'read-recovery' && reads < 2)
        throw new ApplicationError({
          code: 'database_error',
          message: 'The local library could not be opened. Your files are unchanged.',
        });
      return [];
    },
    readLibraryPage: async (request) => {
      pageReads += 1;
      if (scenario === 'page-recovery' && pageReads === 1)
        throw new ApplicationError({
          code: 'database_error',
          message: 'The first page is temporarily unavailable.',
        });
      return preview.readLibraryPage(request);
    },
    readCapabilities: async () => ({ ...fixtureCapabilities }),
    selectFolder: async () => snapshot.roots[0]?.path ?? null,
    scanFolder: async () => {
      if (scenario === 'scan-read-error') {
        scanFailed = true;
        throw new ApplicationError({
          code: 'database_error',
          message: 'The scan could not save its results.',
        });
      }
      snapshot.lastScan = fixtureScanReport(snapshot, scenario !== 'partial');
      return structuredClone(snapshot.lastScan);
    },
  };
  if (scenario === 'persisted-scan-recovery')
    return scanRecoveryFixture(fixture, snapshot, 'interrupted');
  return scenario === 'scan-recovery' ? scanRecoveryFixture(fixture, snapshot) : fixture;
}

export function createScanActivityScenario(resumed = false) {
  const snapshot = sampleLibrary();
  return scanRecoveryFixture(
    {
      ...createFixtureClient('scenario-managed-scan', snapshot, true),
      environment: 'fixture',
      readCapabilities: async () => ({ ...fixtureCapabilities }),
      selectFolder: async () => snapshot.roots[0]?.path ?? null,
    },
    snapshot,
    resumed ? 'running' : undefined,
  );
}

function scanRecoveryFixture(
  fixture: ApplicationClient,
  snapshot: LibrarySnapshot,
  initialState?: 'running' | 'interrupted',
) {
  const report = fixtureScanReport(snapshot);
  const jobs: ScanJob[] = [];
  const listeners = new Set<(update: ScanUpdate | null) => void>();
  let rejectActiveScan: ((reason: Error) => void) | undefined;
  function runningJob(rootPath: string): ScanJob {
    return {
      id: 'fixture-scan',
      rootPath,
      rebindRootId: null,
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
    readScanJobs: async () => structuredClone(jobs),
    watchScanUpdates: async (handler) => {
      listeners.add(handler);
      return () => listeners.delete(handler);
    },
    scanFolder: (path) =>
      new Promise((_, reject) => {
        if (jobs.length > 0 || path !== report.rootPath) {
          reject(new Error('Unexpected fixture scan'));
          return;
        }
        rejectActiveScan = reject;
        const job = runningJob(path);
        jobs.unshift(job);
        announce(job);
      }),
    cancelScan: async (jobId) => {
      const job = jobs[0];
      if (!job || job.id !== jobId || job.state !== 'running' || !rejectActiveScan) {
        throw new Error('Unexpected fixture cancellation');
      }
      job.state = 'cancelled';
      job.cancelRequested = true;
      job.errorCode = 'scan_cancelled';
      announce(job);
      rejectActiveScan(
        new ApplicationError({ code: 'scan_cancelled', message: 'Fixture scan cancelled' }),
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
      snapshot.lastScan = report;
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
      return structuredClone(report);
    },
  } satisfies ApplicationClient & { finishWithoutEvent(): void; failActiveScan(): void };
}
