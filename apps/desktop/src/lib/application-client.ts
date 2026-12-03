import type {
  Capabilities,
  LibraryCounts,
  LibraryOverview,
  LibraryPage,
  LibraryPageRequest,
  LibrarySnapshot,
  ScanJob,
  ScanReport,
  ScanUpdate,
} from '@rabbitden/contracts';
import {
  cancelScan,
  chooseFolder,
  getCapabilities,
  getLibraryOverview,
  getLibraryPage,
  getLibraryReport,
  getScanJobs,
  isDesktop,
  retryScan,
  scanLibrary,
  watchScanUpdates,
} from './native';
import { emptyLibrary } from './library-state';
import { sampleLibrary } from './samples';

/** The frontend depends on this application contract, not a transport or database. */
export interface ApplicationClient {
  readonly id: string;
  readonly environment: 'native' | 'preview' | 'fixture';
  readonly samples: boolean;
  readLibraryOverview(): Promise<LibraryOverview>;
  readLibraryPage(request: LibraryPageRequest): Promise<LibraryPage>;
  readLibraryReport(revision: string): Promise<ScanReport | null>;
  readCapabilities(): Promise<Capabilities>;
  selectFolder(): Promise<string | null>;
  scanFolder(rootPath: string): Promise<ScanReport>;
  readScanJobs(): Promise<ScanJob[]>;
  cancelScan(jobId: string): Promise<ScanJob>;
  retryScan(jobId: string): Promise<ScanReport>;
  watchScanUpdates(handler: (update: ScanUpdate | null) => void): Promise<() => void>;
}

const nativeClient: ApplicationClient = {
  id: 'native',
  environment: 'native',
  samples: false,
  readLibraryOverview: getLibraryOverview,
  readLibraryPage: getLibraryPage,
  readLibraryReport: getLibraryReport,
  readCapabilities: getCapabilities,
  selectFolder: chooseFolder,
  scanFolder: scanLibrary,
  readScanJobs: getScanJobs,
  cancelScan,
  retryScan,
  watchScanUpdates,
};

const previewCapabilities: Capabilities = {
  localInventory: false,
  raIdentification: false,
  accountSync: false,
  emulatorLaunch: false,
  patching: false,
  creatorStudio: false,
  offlineProxy: false,
};

function fixtureRevision(snapshot: LibrarySnapshot): string {
  const report = snapshot.lastScan;
  return report ? `${report.completedAt}:${report.rootId}:${report.complete}` : '0';
}

function inventoryCounts(entries: LibrarySnapshot['entries']): LibraryCounts {
  const missing = entries.filter((entry) => entry.availability === 'missing').length;
  return { files: entries.length, present: entries.length - missing, missing };
}

/** Read-only fixtures are replaceable without adding a second native implementation. */
export function createFixtureClient(
  id: string,
  snapshot: LibrarySnapshot,
  samples = false,
): ApplicationClient {
  return {
    id,
    environment: 'preview',
    samples,
    readLibraryOverview: async () => ({
      revision: fixtureRevision(snapshot),
      lastScanAt: snapshot.lastScan?.completedAt ?? null,
      counts: inventoryCounts(snapshot.entries),
      roots: snapshot.roots.map((root) => ({
        root: structuredClone(root),
        counts: inventoryCounts(snapshot.entries.filter((entry) => entry.rootId === root.id)),
      })),
    }),
    readLibraryPage: async ({ rootId, availability, query, pageSize, cursor }) => {
      const fragment = query?.trim().toLowerCase() ?? '';
      const entries = snapshot.entries
        .filter(
          (entry) =>
            (!rootId || entry.rootId === rootId) &&
            (!availability || entry.availability === availability) &&
            (entry.fileName.toLowerCase().includes(fragment) ||
              entry.relativePath.toLowerCase().includes(fragment)),
        )
        .sort((a, b) =>
          a.path === b.path ? a.id.localeCompare(b.id) : a.path.localeCompare(b.path),
        );
      const start = Number(cursor ?? 0);
      const end = start + pageSize;
      return {
        revision: fixtureRevision(snapshot),
        entries: structuredClone(entries.slice(start, end)),
        nextCursor: entries.length > end ? String(end) : null,
      };
    },
    readLibraryReport: async () => structuredClone(snapshot.lastScan),
    readCapabilities: async () => ({ ...previewCapabilities }),
    selectFolder: async () => {
      throw new Error(
        'Choose a folder in the desktop application. Browser previews cannot scan your device.',
      );
    },
    scanFolder: async () => {
      throw new Error('Scanning requires the desktop application. Preview files are synthetic.');
    },
    readScanJobs: async () => [],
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
export const defaultClient = isDesktop ? nativeClient : emptyPreviewClient;
