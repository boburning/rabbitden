import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { TestContext } from 'node:test';

import {
  chooseFixtureArchive,
  clickNative,
  createNativeFixture,
  isRecord,
  pickerWindow,
} from './linux-fixture.ts';

export async function portableTransfer(t: TestContext) {
  const { scratch, folder, env, cli, runCli, readCli, start } = await createNativeFixture(t);
  runCli('scan', folder);
  const activeSession = await start();
  await activeSession.$('button.file-choice').waitForDisplayed();
  await activeSession.$('a=Recovery').click();
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  const captureDirectory = process.env.RABBITDEN_NATIVE_RESTORE_CAPTURES;
  const transferSource = join(scratch, 'Transfer source');
  const transferWorkspace = join(scratch, 'Transfer source workspace');
  const localFolderName = 'Local transfer folder';
  const localFolder = join(scratch, localFolderName);
  const sourceBytes = 'portable source fixture';
  const localBytes = 'locally observed bytes';
  await mkdir(join(transferSource, 'nested'), { recursive: true });
  await mkdir(join(localFolder, 'nested'), { recursive: true });
  await writeFile(join(transferSource, 'nested', 'portable.bin'), sourceBytes);
  await writeFile(join(localFolder, 'nested', 'portable.bin'), localBytes);
  const portableCommand = (args: string[]): unknown =>
    JSON.parse(execFileSync(cli, [...args, '--json'], { env, encoding: 'utf8' }));
  const sourceScan = portableCommand(['--data-dir', transferWorkspace, 'scan', transferSource]);
  assert(isRecord(sourceScan) && typeof sourceScan.rootId === 'string');
  const portableRoot = sourceScan.rootId;
  const incomingPortableName = 'transfer-source.sqlite3';
  const incomingPortable = join(scratch, incomingPortableName);
  portableCommand(['--data-dir', transferWorkspace, 'export-library', incomingPortable]);
  const inspectedCopies = portableCommand([
    'inspect-library-export',
    incomingPortable,
    '--root',
    portableRoot,
  ]);
  assert(isRecord(inspectedCopies) && Array.isArray(inspectedCopies.copies));
  const portableCopy = (inspectedCopies.copies as unknown[])[0];
  assert(isRecord(portableCopy) && typeof portableCopy.id === 'string');
  const incomingBytes = await readFile(incomingPortable);

  await activeSession.$('summary=Transfer folder records').click();
  await activeSession.$('button=Export folder records').click();
  const exportTitle = 'Save library export';
  await activeSession.waitUntil(() => Boolean(pickerWindow(exportTitle)));
  await clickNative(activeSession, 'Home', exportTitle);
  await clickNative(activeSession, 'Save', exportTitle);
  await activeSession.$('p*=Exported').waitForDisplayed();
  const exported = portableCommand([
    'inspect-library-export',
    join(scratch, 'rabbitden-library-export.sqlite3'),
  ]);
  assert(isRecord(exported) && typeof exported.rootCount === 'number' && exported.rootCount > 0);
  await chooseFixtureArchive(
    activeSession,
    'Choose library export',
    'Open portable library export',
    incomingPortableName,
  );
  const folderSelect = activeSession.$('.portable-binding select');
  await folderSelect.waitForDisplayed();
  await folderSelect.selectByAttribute('value', portableRoot);
  await activeSession.$('summary=Review saved paths').click();
  const savedPath = activeSession.$('.portable-paths li code');
  await savedPath.waitForDisplayed();
  assert.equal(await savedPath.getText(), 'nested/portable.bin');
  const bindTitle = 'Choose local library folder';
  await activeSession.$('button=Choose local folder').click();
  await activeSession.waitUntil(() => Boolean(pickerWindow(bindTitle)));
  await clickNative(activeSession, 'Home', bindTitle);
  await clickNative(activeSession, localFolderName, bindTitle);
  await clickNative(activeSession, 'Open', bindTitle);
  if (captureDirectory) {
    await mkdir(captureDirectory, { recursive: true });
    await activeSession.setWindowSize(620, 540);
    const captureTransfer = async (label: string) => {
      await activeSession.execute(() =>
        document.querySelector('.portable-binding')?.scrollIntoView({ block: 'center' }),
      );
      await activeSession.saveScreenshot(join(captureDirectory, `portable-transfer-${label}.png`));
    };
    await captureTransfer('compact');
    await activeSession.setWindowSize(1360, 900);
    await captureTransfer('desktop');
  }
  const bind = activeSession.$('button=Bind folder');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The binding control was missing');
      button.focus();
    },
    await bind.getElement(),
  );
  await activeSession.keys(['Enter']);
  await activeSession.$('a=Open bound folder').waitForDisplayed();
  assert.equal(await bind.getAttribute('aria-disabled'), 'true');
  const unobserved = readCli('library');
  assert(unobserved.roots.some((candidate) => candidate.path === localFolder));
  assert(!unobserved.entries.some((entry) => entry.id === portableCopy.id));

  await activeSession.$('a=Open bound folder').click();
  await activeSession.waitUntil(async () => (await activeSession.getUrl()).includes(portableRoot));
  const rescanBound = activeSession.$(
    `//div[@class="folder-activity"][div/strong="${localFolderName}"]//button[normalize-space(.)="Rescan"]`,
  );
  await rescanBound.waitForEnabled();
  await rescanBound.click();
  await activeSession.waitUntil(() =>
    readCli('library').entries.some(
      (entry) =>
        entry.id === portableCopy.id &&
        entry.sha256 === createHash('sha256').update(localBytes).digest('hex'),
    ),
  );
  assert.deepEqual(await readFile(incomingPortable), incomingBytes);
  assert.equal(await readFile(join(transferSource, 'nested', 'portable.bin'), 'utf8'), sourceBytes);
  assert.equal(await readFile(join(localFolder, 'nested', 'portable.bin'), 'utf8'), localBytes);
  console.log(
    'Native portable export, local binding, and Rescan preserved the copy ID and verified local bytes.',
  );
}
