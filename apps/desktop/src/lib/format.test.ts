import { describe, expect, it } from 'vite-plus/test';

import { displayPath } from './format';

describe('displayPath', () => {
  it('shows drive and UNC paths without the verbatim prefix', () => {
    expect(displayPath('\\\\?\\C:\\Games\\Moonlit Color.gbc')).toBe('C:\\Games\\Moonlit Color.gbc');
    expect(displayPath('\\\\?\\d:\\')).toBe('d:\\');
    expect(displayPath('\\\\?\\UNC\\nas\\games\\GBC\\Copy.gbc')).toBe(
      '\\\\nas\\games\\GBC\\Copy.gbc',
    );
    expect(displayPath('\\\\?\\unc\\nas\\games')).toBe('\\\\nas\\games');
    // A plain path of 259 characters fits MAX_PATH with its terminator.
    const longest = `C:\\${'a'.repeat(247)}\\game.gbc`;
    expect(longest).toHaveLength(259);
    expect(displayPath(`\\\\?\\${longest}`)).toBe(longest);
  });

  it('keeps the verbatim form when the plain path could name a different file', () => {
    const kept = [
      // A plain path of 260 characters or more needs long-path support.
      `\\\\?\\C:\\${'a'.repeat(250)}\\game.gbc`,
      // Windows maps these names to devices or rewrites them in plain paths.
      '\\\\?\\C:\\Games\\CON',
      '\\\\?\\C:\\Games\\nul.gbc',
      '\\\\?\\C:\\Games\\com1 .sav',
      '\\\\?\\C:\\Games\\COM\u00b9.sav',
      '\\\\?\\C:\\Games\\lpt\u00b3',
      '\\\\?\\C:\\Games\\CONOUT$',
      // Dot and question-mark servers would become device paths.
      '\\\\?\\UNC\\.\\pipe\\game',
      '\\\\?\\UNC\\?\\C:\\game',
      '\\\\?\\C:\\Games\\trailing.',
      '\\\\?\\C:\\Games\\trailing \\game.gbc',
      '\\\\?\\C:\\Games\\..\\game.gbc',
      '\\\\?\\C:\\Games\\\\game.gbc',
      // Device and volume namespaces have no plain drive form.
      '\\\\?\\Volume{01234567-89ab-cdef-0123-456789abcdef}\\game.gbc',
      '\\\\?\\GLOBALROOT\\Device\\HarddiskVolume1\\game.gbc',
    ];
    for (const path of kept) expect(displayPath(path)).toBe(path);
  });

  it('leaves plain Windows and POSIX paths unchanged', () => {
    for (const path of [
      'C:\\Games\\game.gbc',
      '\\\\nas\\games\\game.gbc',
      '/home/player/game.gbc',
    ]) {
      expect(displayPath(path)).toBe(path);
    }
  });
});
