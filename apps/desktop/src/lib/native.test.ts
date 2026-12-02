import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';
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
  it('returns a successful snapshot through the generated command', async () => {
    invoke.mockResolvedValueOnce(emptyLibrary);
    await expect(getLibrary()).resolves.toEqual(emptyLibrary);
    expect(invoke).toHaveBeenCalledWith('get_library');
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
    expect(invoke).toHaveBeenCalledWith('scan_library', { rootPath: '/example/missing' });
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
