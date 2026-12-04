import type {
  ErrorCode,
  LibraryCounts,
  LibraryEntry,
  LibraryOverview,
  LibraryPage,
  LibraryPageRequest,
  LibrarySnapshot,
  ScanIssue,
  ScanIssuePage,
  ScanIssuePageRequest,
} from '@rabbitden/contracts';

import { ApplicationError } from './errors';

function counts(entries: readonly LibraryEntry[]): LibraryCounts {
  const present = entries.filter((entry) => entry.availability === 'present').length;
  return { files: entries.length, present, missing: entries.length - present };
}

function fixturePageSize(value: number, code: ErrorCode) {
  if (!Number.isInteger(value) || value < 1 || value > 200)
    throw new ApplicationError({ code, message: 'Choose a page size between 1 and 200.' });
  return value;
}

function fixtureOffset(cursor: string | null, revision: string, scope: string, code: ErrorCode) {
  if (!cursor) return 0;
  let value: unknown;
  try {
    value = JSON.parse(cursor);
  } catch {
    throw new ApplicationError({
      code,
      message: 'This page is unavailable. Return to the first page.',
    });
  }
  if (
    !Array.isArray(value) ||
    value.length !== 3 ||
    typeof value[0] !== 'string' ||
    value[1] !== scope ||
    !Number.isSafeInteger(value[2]) ||
    typeof value[2] !== 'number' ||
    value[2] < 0
  )
    throw new ApplicationError({
      code,
      message: 'This page is unavailable. Return to the first page.',
    });
  if (value[0] !== revision)
    throw new ApplicationError({
      code: code === 'invalid_library_page' ? 'library_changed' : code,
      message: 'The inventory changed. Return to the first page.',
    });
  return value[2];
}

/** Full synthetic sources stay in the fixture; consumers receive only bounded responses. */
export function fixtureLibraryReads(
  snapshot: LibrarySnapshot,
  issues: readonly ScanIssue[],
  revision = () =>
    snapshot.lastScan
      ? `${snapshot.lastScan.jobId}:${snapshot.lastScan.completedAt}`
      : 'fixture-empty',
) {
  return {
    readLibraryOverview: async (): Promise<LibraryOverview> =>
      structuredClone({
        revision: revision(),
        counts: counts(snapshot.entries),
        roots: snapshot.roots.map((root) => ({
          root,
          counts: counts(snapshot.entries.filter((entry) => entry.rootId === root.id)),
        })),
        lastScan: snapshot.lastScan,
      }),
    readLibraryPage: async (request: LibraryPageRequest): Promise<LibraryPage> => {
      const pageSize = fixturePageSize(request.pageSize, 'invalid_library_page');
      const { cursor, ...filters } = request;
      const scope = JSON.stringify(filters);
      const currentRevision = revision();
      const offset = fixtureOffset(cursor, currentRevision, scope, 'invalid_library_page');
      const query = request.query?.trim().toLowerCase() ?? '';
      const entries = snapshot.entries
        .filter(
          (entry) =>
            (!request.rootId || entry.rootId === request.rootId) &&
            (!request.availability || entry.availability === request.availability) &&
            (entry.fileName.toLowerCase().includes(query) ||
              entry.relativePath.toLowerCase().includes(query)),
        )
        .sort((a, b) => a.path.localeCompare(b.path) || a.id.localeCompare(b.id));
      const page = entries.slice(offset, offset + pageSize);
      return structuredClone({
        revision: currentRevision,
        entries: page,
        nextCursor:
          offset + page.length < entries.length
            ? JSON.stringify([currentRevision, scope, offset + page.length])
            : null,
      });
    },
    readScanIssues: async (request: ScanIssuePageRequest): Promise<ScanIssuePage> => {
      const pageSize = fixturePageSize(request.pageSize, 'invalid_scan_issue_page');
      if (request.jobId !== snapshot.lastScan?.jobId)
        throw new ApplicationError({
          code: 'scan_job_not_found',
          message: 'This scan is unavailable.',
        });
      const scope = JSON.stringify([request.jobId, request.pageSize]);
      const offset = fixtureOffset(request.cursor, request.jobId, scope, 'invalid_scan_issue_page');
      const page = issues.slice(offset, offset + pageSize);
      return structuredClone({
        jobId: request.jobId,
        issues: page,
        nextCursor:
          offset + page.length < issues.length
            ? JSON.stringify([request.jobId, scope, offset + page.length])
            : null,
      });
    },
  };
}
