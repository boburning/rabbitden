import type { LibraryEntry, LibrarySnapshot } from '@rabbitden/contracts';

// Entirely synthetic UI examples. These do not describe real files, games, or RA support.
const scannedAt = '2026-12-02T12:00:00Z';
const rows = [
  ['sample-1', 'handheld', 'Moonlit Meadow.gbc', 'gbc', 1048576, 'present'],
  ['sample-2', 'console', 'Orbit Runner.nes', 'nes', 262144, 'present'],
  ['sample-3', 'handheld', 'Pocket Circuit.gb', 'gb', 524288, 'present'],
  ['sample-4', 'console', 'Lantern Valley.sfc', 'sfc', 2097152, 'present'],
  ['sample-5', 'console', 'Signal Lost.bin', 'bin', 16777216, 'missing'],
  ['sample-6', 'handheld', 'Collection notes.txt', 'txt', 1024, 'present'],
] as const;

export function sampleLibrary(): LibrarySnapshot {
  const entries: LibraryEntry[] = rows.map(
    ([id, rootId, fileName, extension, sizeBytes, availability], index) => ({
      id,
      rootId,
      path: `/example/Games/${rootId === 'handheld' ? 'Handheld' : 'Console'}/${fileName}`,
      relativePath: fileName,
      fileName,
      extension,
      sizeBytes,
      sha256: (index + 1).toString(16).repeat(64),
      compatibility: 'not_checked',
      availability,
      firstSeenAt: scannedAt,
      scannedAt,
    }),
  );
  return {
    schemaVersion: 1,
    roots: [
      {
        id: 'handheld',
        path: '/example/Games/Handheld',
        addedAt: scannedAt,
        lastScannedAt: scannedAt,
      },
      {
        id: 'console',
        path: '/example/Games/Console',
        addedAt: scannedAt,
        lastScannedAt: scannedAt,
      },
    ],
    entries,
    lastScan: {
      jobId: 'sample-scan',
      rootId: 'console',
      rootPath: '/example/Games/Console',
      startedAt: scannedAt,
      completedAt: scannedAt,
      filesScanned: 2,
      filesAdded: 0,
      filesUpdated: 0,
      filesUnchanged: 2,
      filesMissing: 1,
      symlinksSkipped: 0,
      failedFiles: 0,
      complete: true,
      issueCount: 0,
    },
  };
}
