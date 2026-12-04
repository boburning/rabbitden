import type { LibraryPage, ScanIssuePage } from '@rabbitden/contracts';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { ApplicationError } from './errors';
import { libraryPageRequest } from './library-search';
import { getLibraryOverview, getLibraryPage, getScanIssues, scanLibrary } from './native';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@tauri-apps/api/core')>()),
  invoke,
}));

beforeEach(() => invoke.mockReset());

describe('generated native command boundary', () => {
  it('preserves nullable fields and safe integers through the bounded command', async () => {
    const page = {
      revision: 'revision-1',
      nextCursor: null,
      entries: [
        {
          id: 'entry',
          rootId: 'root',
          path: '/games/synthetic',
          relativePath: 'synthetic',
          fileName: 'synthetic',
          extension: null,
          sizeBytes: Number.MAX_SAFE_INTEGER,
          sha256: 'synthetic-fingerprint',
          compatibility: 'not_checked',
          availability: 'present',
          firstSeenAt: '2026-12-02T00:00:00Z',
          scannedAt: '2026-12-02T00:00:00Z',
        },
      ],
    } satisfies LibraryPage;
    const request = libraryPageRequest({ folder: 'root', q: 'synthetic' });
    invoke.mockResolvedValueOnce(page);
    await expect(getLibraryPage(request)).resolves.toEqual(page);
    expect(invoke).toHaveBeenCalledWith('get_library_page', { request }, undefined);
  });

  it('forwards the selected diagnostic page through the generated command', async () => {
    const request = { jobId: 'scan-1', cursor: 'page-2', pageSize: 25 };
    const page = {
      jobId: request.jobId,
      issues: [
        {
          path: '/games/synthetic',
          code: 'file_changed',
          message: 'The file changed during this scan.',
        },
      ],
      nextCursor: null,
    } satisfies ScanIssuePage;
    invoke.mockResolvedValueOnce(page);
    await expect(getScanIssues(request)).resolves.toEqual(page);
    expect(invoke).toHaveBeenCalledWith('get_scan_issues', { request }, undefined);
  });

  it('translates an expected native failure into a typed application error', async () => {
    invoke.mockRejectedValueOnce({
      kind: 'application',
      code: 'invalid_root',
      recordingCode: null,
      message: 'Select an existing folder.',
    });
    const result = scanLibrary('/example/missing');
    await expect(result).rejects.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toMatchObject({
      kind: 'application',
      code: 'invalid_root',
      recordingCode: null,
      message: 'Select an existing folder.',
    });
    expect(invoke).toHaveBeenCalledWith(
      'scan_library',
      { rootPath: '/example/missing' },
      undefined,
    );
  });

  it('preserves a recording failure alongside the original cancellation', async () => {
    invoke.mockRejectedValueOnce({
      kind: 'application',
      code: 'scan_cancelled',
      recordingCode: 'database_error',
      message: 'The scan was cancelled, but its final status could not be saved.',
    });
    const result = scanLibrary('/example/Games');
    await expect(result).rejects.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toMatchObject({
      kind: 'application',
      code: 'scan_cancelled',
      recordingCode: 'database_error',
      message: 'The scan was cancelled, but its final status could not be saved.',
    });
  });

  it('keeps malformed native application payloads out of the typed error family', async () => {
    const malformed = {
      kind: 'application',
      code: 'scan_cancelled',
      recordingCode: 42,
      message: 'Malformed native payload.',
    };
    invoke.mockRejectedValueOnce(malformed);
    const result = scanLibrary('/example/Games');
    await expect(result).rejects.not.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toHaveProperty('cause', malformed);
  });

  it('keeps a framework string rejection out of the application-error family', async () => {
    invoke.mockRejectedValueOnce('command transport unavailable');
    const result = getLibraryOverview();
    await expect(result).rejects.toBeInstanceOf(Error);
    await expect(result).rejects.not.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toHaveProperty('cause', 'command transport unavailable');
    expect(invoke).toHaveBeenCalledWith('get_library_overview', undefined, undefined);
  });

  it('preserves JavaScript transport errors without reclassifying them', async () => {
    const error = new Error('IPC disconnected');
    invoke.mockRejectedValueOnce(error);
    await expect(getLibraryOverview()).rejects.toBe(error);
  });
});
