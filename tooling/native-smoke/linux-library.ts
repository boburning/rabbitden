import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, readFile, rename, rm, stat, symlink, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import type { TestContext } from 'node:test';

import { clickNative, createNativeFixture, input, pickerWindow } from './linux-fixture.ts';

export async function storageAndPicker(t: TestContext) {
  const { data, folderName, folder, source, bytes, readCli, start, restart } =
    await createNativeFixture(t);
  const { dataDirectory: blockedDirectory } = readCli('doctor');
  assert.equal(
    dirname(dirname(blockedDirectory)),
    data,
    'RADen resolved storage outside the fixture',
  );
  await mkdir(dirname(blockedDirectory), { recursive: true });
  await writeFile(blockedDirectory, 'Block application data directory creation');
  let activeSession = await start();

  const alert = activeSession.$('[role="alert"]');
  await alert.waitForDisplayed();
  assert((await alert.getText()).includes(blockedDirectory));
  await rm(blockedDirectory);
  await activeSession.$('button=Reload library').click();
  const addFolder = activeSession.$('button=Add folder');
  const waitForIdle = () =>
    activeSession.waitUntil(
      async () => (await addFolder.isEnabled()) && !(await alert.isExisting()),
    );
  await waitForIdle();
  const database = await stat(join(blockedDirectory, 'library.sqlite3'));
  assert(
    database.isFile() && database.size > 0,
    'Reload did not initialize the application database',
  );
  console.log('Storage failure and reload passed');
  console.log(await activeSession.execute(() => navigator.userAgent));

  const beforeCancel = readCli('library');
  assert.equal(beforeCancel.roots.length, 0);
  await addFolder.click();
  await activeSession.waitUntil(() => Boolean(pickerWindow()));
  input('windowfocus', '--sync', pickerWindow(), 'key', 'Escape');
  await activeSession.waitUntil(() => !pickerWindow());
  await waitForIdle();
  assert.deepEqual(readCli('library'), beforeCancel);
  console.log('GTK folder picker canceled without adding a root');

  await addFolder.click();
  await activeSession.waitUntil(() => Boolean(pickerWindow()));
  await clickNative(activeSession, 'Home');
  await clickNative(activeSession, folderName);
  await clickNative(activeSession, 'Open');
  const fileChoice = activeSession.$('button.file-choice');
  await fileChoice.waitForDisplayed();
  assert.match(await fileChoice.getText(), /fixture\.nes/);
  assert.equal(await activeSession.$('h1').getText(), folderName);
  const snapshot = readCli('library');
  assert.equal(snapshot.roots.length, 1);
  const [firstRoot] = snapshot.roots;
  assert(firstRoot, 'The scanned root was missing');
  assert.equal(firstRoot.path, folder);
  assert.equal(snapshot.entries.length, 1);
  const [firstEntry] = snapshot.entries;
  assert(firstEntry, 'The scanned entry was missing');
  assert.equal(firstEntry.relativePath, 'fixture.nes');
  assert.equal(firstEntry.sha256, createHash('sha256').update(bytes).digest('hex'));
  assert.deepEqual(await readFile(source), bytes);
  console.log('GTK picker scan matched RADen inventory and preserved source bytes');

  activeSession = await restart();
  const restoredFile = activeSession.$('button.file-choice');
  await restoredFile.waitForDisplayed();
  assert.match(await restoredFile.getText(), /fixture\.nes/);
  assert.deepEqual(readCli('library'), snapshot);
  assert.deepEqual(await readFile(source), bytes);
  console.log('Fresh desktop process reopened persisted inventory');
}

export async function pagingAndSearch(t: TestContext) {
  const { folder, source, bytes, runCli, readCli, start } = await createNativeFixture(t);
  runCli('scan', folder);
  const activeSession = await start();
  await activeSession.$('button.file-choice').waitForDisplayed();
  for (let index = 0; index < 52; index += 1) {
    const name = `paging-${String(index).padStart(2, '0')}.bin`;
    await writeFile(join(folder, name), 'synthetic page fixture', { flag: 'wx' });
  }
  const readyToScan = activeSession.$('button=Rescan');
  await readyToScan.waitForEnabled();
  await readyToScan.click();
  const nextPage = activeSession.$('button=Next page');
  await nextPage.waitForDisplayed();
  assert.equal(await activeSession.execute(() => document.querySelectorAll('tbody tr').length), 50);
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The next-page control was missing');
      button.focus();
    },
    await nextPage.getElement(),
  );
  await activeSession.keys(['Enter']);
  await activeSession.$('button*=paging-51.bin').waitForDisplayed();
  assert.equal(await activeSession.execute(() => document.querySelectorAll('tbody tr').length), 3);
  assert.equal(await nextPage.getAttribute('aria-disabled'), 'true');
  assert.match(
    await activeSession.execute(() => document.activeElement?.textContent ?? ''),
    /Next page/,
  );
  await activeSession.$('button=Previous page').click();
  await activeSession.$('button*=fixture.nes').waitForDisplayed();
  await activeSession.$('input[type="search"]').setValue('PAGING-51.BIN');
  await activeSession.waitUntil(
    async () => (await activeSession.$('.results-count').getText()) === '1 file',
    { timeoutMsg: 'The native search did not return the match from the second page' },
  );
  assert.equal(await activeSession.execute(() => document.querySelectorAll('tbody tr').length), 1);
  assert.equal(readCli('library').entries.length, 53);
  assert.deepEqual(await readFile(source), bytes);
  console.log(
    'Native WebView paged 53 records with keyboard focus and searched beyond the first page.',
  );
}

export async function redirectedRoot(t: TestContext) {
  const { scratch, folder, bytes, runCli, readCli, start } = await createNativeFixture(t);
  runCli('scan', folder);
  const activeSession = await start();
  await activeSession.$('table').waitForDisplayed();
  const publishedBeforeRedirect = readCli('library');
  const moved = join(scratch, 'Moved synthetic games');
  const unrelated = join(scratch, 'Unrelated games');
  await mkdir(unrelated);
  await writeFile(join(unrelated, 'unrelated.bin'), 'unrelated source');
  await rename(folder, moved);
  try {
    await symlink(unrelated, folder);
    const refreshRoot = activeSession.$('button=Rescan');
    await refreshRoot.waitForEnabled();
    await activeSession.execute(
      (button: unknown) => {
        if (!(button instanceof HTMLElement)) throw new Error('The rescan control was missing');
        button.focus();
      },
      await refreshRoot.getElement(),
    );
    await activeSession.keys(['Enter']);
    await activeSession
      .$('[role="alert"]')
      .$('p=The saved folder location changed. Review its current location before scanning again.')
      .waitForDisplayed();
    assert.equal(await activeSession.$('strong=Inventory updated').isDisplayed(), false);
    assert.equal(
      await activeSession.execute(() => document.activeElement?.textContent?.trim()),
      'Rescan',
    );
    assert.deepEqual(readCli('library'), publishedBeforeRedirect);
    assert.deepEqual(await readFile(join(moved, 'fixture.nes')), bytes);
    await activeSession.$('button[aria-label="Dismiss error"]').click();
  } finally {
    await rm(folder, { force: true });
    await rename(moved, folder);
  }
  console.log('Native Rescan refused a redirected registered folder and preserved its inventory.');
}
