import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';
import type { LibrarySnapshot } from '@rabbitden/contracts';
import { ApplicationError } from './errors';
import { emptyLibrary } from './library-state';
import { getLibrary, scanLibrary } from './native';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@tauri-apps/api/core')>()),
  invoke,
}));

beforeEach(() => invoke.mockReset());

describe('generated native command boundary', () => {
  it('preserves nullable fields and safe integers through the generated command', async () => {
    const snapshot = {
      ...emptyLibrary,
      roots: [{ id: 'root', path: '/games', addedAt: '2026-12-02T00:00:00Z', lastScannedAt: null }],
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
    } satisfies LibrarySnapshot;
    invoke.mockResolvedValueOnce(snapshot);
    await expect(getLibrary()).resolves.toEqual(snapshot);
    expect(invoke).toHaveBeenCalledWith('get_library', undefined, undefined);
  });

  it('translates an expected native failure into a typed application error', async () => {
    invoke.mockRejectedValueOnce({
      kind: 'application',
      code: 'invalid_root',
      message: 'Select an existing folder.',
    });
    const result = scanLibrary('/example/missing');
    await expect(result).rejects.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toMatchObject({
      kind: 'application',
      code: 'invalid_root',
      message: 'Select an existing folder.',
    });
    expect(invoke).toHaveBeenCalledWith(
      'scan_library',
      { rootPath: '/example/missing' },
      undefined,
    );
  });

  it('keeps a framework string rejection out of the application-error family', async () => {
    invoke.mockRejectedValueOnce('command transport unavailable');
    const result = getLibrary();
    await expect(result).rejects.toBeInstanceOf(Error);
    await expect(result).rejects.not.toBeInstanceOf(ApplicationError);
    await expect(result).rejects.toHaveProperty('cause', 'command transport unavailable');
  });

  it('preserves JavaScript transport errors without reclassifying them', async () => {
    const error = new Error('IPC disconnected');
    invoke.mockRejectedValueOnce(error);
    await expect(getLibrary()).rejects.toBe(error);
  });
});
