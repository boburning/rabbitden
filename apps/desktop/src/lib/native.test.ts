import type { LibraryPage } from '@rabbitden/contracts';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { ApplicationError } from './errors';
import { libraryPageRequest } from './library-search';
import { getLibraryOverview, getLibraryPage, scanLibrary } from './native';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@tauri-apps/api/core')>()),
  invoke,
}));

beforeEach(() => invoke.mockReset());

describe('native command result handling', () => {
  it('unwraps a successful command result', async () => {
    const page = {
      revision: 'revision-1',
      nextCursor: null,
      entries: [],
    } satisfies LibraryPage;
    invoke.mockResolvedValueOnce(page);
    await expect(getLibraryPage(libraryPageRequest({}))).resolves.toEqual(page);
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
  });

  it('preserves JavaScript transport errors without reclassifying them', async () => {
    const error = new Error('IPC disconnected');
    invoke.mockRejectedValueOnce(error);
    await expect(getLibraryOverview()).rejects.toBe(error);
  });
});
