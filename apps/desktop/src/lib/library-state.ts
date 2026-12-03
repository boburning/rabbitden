import type { LibraryOverview, LibrarySnapshot } from '@rabbitden/contracts';

export const emptyLibrary: LibrarySnapshot = {
  schemaVersion: 1,
  roots: [],
  entries: [],
  lastScan: null,
};

export const emptyOverview: LibraryOverview = {
  revision: '0',
  lastScanAt: null,
  counts: { files: 0, present: 0, missing: 0 },
  roots: [],
};
