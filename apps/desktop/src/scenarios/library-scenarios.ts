import type { Capabilities, LibrarySnapshot, ScanReport } from '@rabbitden/contracts';
import type { ApplicationClient } from '../lib/application-client';
import { createFixtureClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { sampleLibrary } from '../lib/samples';

export type LibraryScenario = 'offline' | 'read-error' | 'partial';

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
  if (scenario === 'partial') snapshot.lastScan = fixtureScanReport(snapshot, false);
  return {
    ...createFixtureClient(`scenario-${scenario}`, snapshot, true),
    environment: 'fixture',
    readLibrary: async () => {
      if (scenario === 'read-error')
        throw new ApplicationError({
          code: 'database_error',
          message: 'The local library could not be opened. Your files are unchanged.',
        });
      return structuredClone(snapshot);
    },
    readCapabilities: async () => ({ ...fixtureCapabilities }),
    selectFolder: async () => snapshot.roots[0]?.path ?? null,
    scanFolder: async () => {
      snapshot.lastScan = fixtureScanReport(snapshot, scenario !== 'partial');
      return structuredClone(snapshot.lastScan);
    },
  };
}
