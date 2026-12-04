import { describe, test } from 'node:test';

import { pagingAndSearch, redirectedRoot, storageAndPicker } from './linux-library.ts';
import { compactNavigation } from './linux-navigation.ts';
import { workspaceRecovery } from './linux-recovery.ts';
import { retroAchievements } from './linux-retroachievements.ts';
import { cancellationAndHistory } from './linux-scan.ts';
import { portableTransfer } from './linux-transfer.ts';

// GTK focus and the configured WebDriver ports are shared; each test creates a
// fresh application profile and driver, and Node continues after an independent failure.
void describe('Linux native smoke', { concurrency: false }, () => {
  void test(
    'storage recovery, GTK picker cancellation, scan parity and reopening',
    storageAndPicker,
  );
  void test(
    'native identification, imported listings, game index and saved progress',
    retroAchievements,
  );
  void test('GTK backup, restore, replacement and undo preserve each workspace', workspaceRecovery);
  void test(
    'native progress, cancellation, restart and history retry preserve inventory',
    cancellationAndHistory,
  );
  void test('native paging and search retain keyboard focus across bounded reads', pagingAndSearch);
  void test('native Rescan refuses a redirected registered folder', redirectedRoot);
  void test('compact WebKit navigation contains and restores keyboard focus', compactNavigation);
  void test('native portable transfer preserves identity and original bytes', portableTransfer);
});
