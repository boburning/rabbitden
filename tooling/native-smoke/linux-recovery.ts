import assert from 'node:assert/strict';
import { mkdir, readFile, stat, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { TestContext } from 'node:test';

import {
  chooseFixtureArchive,
  clickNative,
  createNativeFixture,
  isRecord,
  isSmokeLibrary,
  pickerWindow,
  runRaden,
} from './linux-fixture.ts';

export async function workspaceRecovery(t: TestContext) {
  const { scratch, folder, source, bytes, channel, env, cli, runCli, readCli, start } =
    await createNativeFixture(t);
  runCli('scan', folder);
  const snapshot = readCli('library');
  const [copy] = snapshot.entries;
  assert(copy);
  const activeSession = await start();
  await activeSession.$('button*=fixture.nes').waitForDisplayed();
  await activeSession.$('a=Recovery').click();
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  await activeSession.waitUntil(() =>
    activeSession.execute(
      () =>
        document.activeElement?.matches('main h1') &&
        document.title === 'Workspace recovery | RAbbitDen',
    ),
  );
  const name = 'rabbitden-backup.sqlite3';
  const archive = join(scratch, name);
  const saveTitle = 'Save workspace backup';
  await activeSession.$('button=Save backup').click();
  await activeSession.waitUntil(() => Boolean(pickerWindow(saveTitle)));
  await clickNative(activeSession, 'Home', saveTitle);
  await clickNative(activeSession, 'Save', saveTitle);
  await activeSession.waitUntil(
    async () => (await activeSession.$('.recovery-feedback code').getText()) === archive,
  );
  assert((await stat(archive)).isFile());

  const archiveTitle = 'Choose workspace backup';
  await chooseFixtureArchive(activeSession, 'Choose backup', archiveTitle, name);
  const recoveredName = 'Recovered workspace';
  const recoveredPath = join(scratch, recoveredName);
  await mkdir(recoveredPath);
  const directoryTitle = 'Choose a restore folder';
  await activeSession.$('button=Choose folder').click();
  await activeSession.waitUntil(() => Boolean(pickerWindow(directoryTitle)));
  await clickNative(activeSession, 'Home', directoryTitle);
  await clickNative(activeSession, recoveredName, directoryTitle);
  await clickNative(activeSession, 'Open', directoryTitle);
  await activeSession.$('button=Review restore').click();
  await activeSession.$('p=Ready to restore.').waitForDisplayed();
  await activeSession.$('button=Restore workspace').click();
  await activeSession.$('p=Workspace restored.').waitForDisplayed();
  const recoveredInventory = () =>
    runRaden(cli, ['--data-dir', recoveredPath, 'library', '--json'], env);
  const recovered: unknown = JSON.parse(recoveredInventory());
  assert(isSmokeLibrary(recovered), 'RADen could not reopen the workspace restored by the desktop');
  assert.deepEqual(recovered, snapshot);
  assert.deepEqual(readCli('library'), snapshot);
  assert.deepEqual(await readFile(source), bytes);
  console.log('GTK backup and restore preserved the inventory opened by RADen and source bytes');

  const destinationOnly = join(scratch, 'Destination only');
  await mkdir(destinationOnly);
  await writeFile(join(destinationOnly, 'extra.bin'), 'destination fixture');
  runRaden(cli, ['--data-dir', recoveredPath, 'scan', destinationOnly, '--json'], env);
  const originalSave = join(scratch, 'fixture.srm');
  await writeFile(originalSave, 'destination save fixture');
  runRaden(
    cli,
    ['--data-dir', recoveredPath, 'save-snapshot', copy.id, originalSave, '--json'],
    env,
  );
  const recoveredSaves = () =>
    runRaden(cli, ['--data-dir', recoveredPath, 'save-snapshots', copy.id, '--json'], env);
  const occupiedSaves = recoveredSaves();
  const occupiedInventory = recoveredInventory();
  await activeSession.$('button=Review restore').click();
  const comparison = activeSession.$('//table[caption="Inventory differences"]');
  await comparison.waitForDisplayed();
  const saveComparison = activeSession.$('//table[caption="Save snapshot differences"]');
  await saveComparison.waitForDisplayed();
  assert.equal(
    await saveComparison.$('.//tr[th[normalize-space(.) = "Only in destination"]]/td').getText(),
    '1',
  );
  const comparedCells = await comparison.$$(
    './/tbody/tr[th[normalize-space(.) = "Only in destination"]]/*',
  );
  assert.deepEqual(await comparedCells.map((cell) => cell.getText()), [
    'Only in destination',
    '1',
    '1',
  ]);
  assert.equal(
    await activeSession.$('button=Restore workspace').getAttribute('aria-disabled'),
    'true',
  );
  assert.equal(recoveredInventory(), occupiedInventory);
  assert.equal(recoveredSaves(), occupiedSaves);
  const backUpDestination = activeSession.$('button=Back up destination');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement))
        throw new Error('The destination backup control was missing');
      button.focus();
    },
    await backUpDestination.getElement(),
  );
  await activeSession.keys(['Enter']);
  const destinationBackupTitle = 'Save destination backup';
  const destinationBackupPath = join(scratch, 'rabbitden-destination-backup.sqlite3');
  await activeSession.waitUntil(() => Boolean(pickerWindow(destinationBackupTitle)));
  await clickNative(activeSession, 'Home', destinationBackupTitle);
  await clickNative(activeSession, 'Save', destinationBackupTitle);
  const destinationBackupStatus = activeSession.$('p*=Destination backup saved to');
  await destinationBackupStatus.waitForDisplayed();
  assert.equal(await destinationBackupStatus.$('code').getText(), destinationBackupPath);
  const destinationBackup: unknown = JSON.parse(
    runRaden(cli, ['inspect-backup', destinationBackupPath, '--json'], env),
  );
  assert(isRecord(destinationBackup));
  assert.equal(destinationBackup.roots, 2);
  assert.equal(destinationBackup.files, 2);
  assert.equal(recoveredInventory(), occupiedInventory);
  const incomingArchiveBytes = await readFile(archive);
  const preservedArchiveBytes = await readFile(destinationBackupPath);
  const captureDirectory = process.env.RABBITDEN_NATIVE_RESTORE_CAPTURES;
  const captureComparison = async (name: string) => {
    if (!captureDirectory) return;
    await mkdir(captureDirectory, { recursive: true });
    await activeSession.execute(() => {
      document.querySelector('table.recovery-comparison')?.scrollIntoView({ block: 'center' });
    });
    await activeSession.waitUntil(() =>
      activeSession.execute(() => {
        const bounds = document.querySelector('table.recovery-comparison')?.getBoundingClientRect();
        return Boolean(bounds && bounds.top >= 0 && bounds.bottom <= window.innerHeight);
      }),
    );
    await activeSession.saveScreenshot(join(captureDirectory, name));
  };
  if (captureDirectory) {
    await captureComparison('occupied-restore-desktop.png');
    await activeSession.setWindowSize(620, 540);
    await captureComparison('occupied-restore-compact.png');
  }
  console.log('Occupied restore showed inventory differences and left the destination unchanged');
  console.log('Recovery saved the occupied destination and RADen reopened its two-folder backup');

  await activeSession.$('button=Review replacement').click();
  await activeSession.$('p=Ready to replace.').waitForDisplayed();
  assert.equal(recoveredInventory(), occupiedInventory);
  assert.equal(recoveredSaves(), occupiedSaves);
  assert.equal(
    await saveComparison.$('.//tr[th[normalize-space(.) = "Only in destination"]]/td').getText(),
    '1',
  );
  assert.equal(await comparison.$('th=Pending copies').getText(), 'Pending copies');
  if (captureDirectory) {
    await captureComparison('replace-review-compact.png');
    await activeSession.setWindowSize(1360, 900);
    await captureComparison('replace-review-desktop.png');
  }
  const replaceWorkspace = activeSession.$('button=Replace workspace');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The replacement control was missing');
      button.focus();
    },
    await replaceWorkspace.getElement(),
  );
  await activeSession.keys(['Enter']);
  await activeSession.$('p=Workspace replaced.').waitForDisplayed();
  assert.equal(await replaceWorkspace.getAttribute('aria-disabled'), 'true');
  assert.equal(
    await activeSession.execute(
      (button: unknown) => document.activeElement === button,
      await replaceWorkspace.getElement(),
    ),
    true,
  );
  assert.deepEqual(JSON.parse(recoveredInventory()), snapshot);
  const installedSaves: unknown = JSON.parse(recoveredSaves());
  assert(isRecord(installedSaves));
  assert.deepEqual(installedSaves.snapshots, []);
  await activeSession.refresh();
  await activeSession.$('a=Recovery').click();
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  await activeSession.$('button=Undo a replacement').click();
  await chooseFixtureArchive(
    activeSession,
    'Choose previous backup',
    'Choose previous backup',
    'rabbitden-destination-backup.sqlite3',
  );
  await activeSession.$('button=Choose folder').click();
  await activeSession.waitUntil(() => Boolean(pickerWindow(directoryTitle)));
  await clickNative(activeSession, 'Home', directoryTitle);
  await clickNative(activeSession, recoveredName, directoryTitle);
  await clickNative(activeSession, 'Open', directoryTitle);
  await chooseFixtureArchive(
    activeSession,
    'Choose installed backup',
    'Choose installed backup',
    name,
  );
  await activeSession.$('button=Review undo').click();
  await activeSession.$('p=Ready to undo.').waitForDisplayed();
  assert.deepEqual(JSON.parse(recoveredInventory()), snapshot);
  assert.equal(
    await saveComparison.$('.//tr[th[normalize-space(.) = "Only in backup"]]/td').getText(),
    '1',
  );
  if (captureDirectory) {
    await captureComparison('undo-review-desktop.png');
    await activeSession.setWindowSize(620, 540);
    await captureComparison('undo-review-compact.png');
  }
  await activeSession.$('button=Undo replacement').click();
  await activeSession.$('p=Replacement undone.').waitForDisplayed();
  assert.equal(recoveredInventory(), occupiedInventory);
  assert.equal(recoveredSaves(), occupiedSaves);
  assert.deepEqual(await readFile(source), bytes);
  assert.equal(await readFile(originalSave, 'utf8'), 'destination save fixture');
  assert.deepEqual(await readFile(archive), incomingArchiveBytes);
  assert.deepEqual(await readFile(destinationBackupPath), preservedArchiveBytes);
  assert.equal(await readFile(join(destinationOnly, 'extra.bin'), 'utf8'), 'destination fixture');
  console.log('Native replacement and undo preserved both archives and the original files');

  await activeSession.$('button=Back to restore').click();
  await chooseFixtureArchive(activeSession, 'Choose backup', archiveTitle, name);
  await activeSession.$('.recovery-field select').selectByAttribute('value', channel);
  await activeSession.$('button=Review restore').click();
  await comparison.waitForDisplayed();
  const liveChannelCounts = await comparison.$$('tbody td');
  assert.deepEqual(await liveChannelCounts.map((cell) => cell.getText()), [
    '0',
    '0',
    '0',
    '0',
    '0',
    '0',
  ]);
  assert.deepEqual(readCli('library'), snapshot);
  console.log('Restore review compared the currently open channel without changing its inventory');
}
