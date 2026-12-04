import assert from 'node:assert/strict';
import { open, opendir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { TestContext } from 'node:test';

import { createNativeFixture, isRecord } from './linux-fixture.ts';

export async function cancellationAndHistory(t: TestContext) {
  const { folder, source, bytes, runCli, readCli, start, restart } = await createNativeFixture(t);
  runCli('scan', folder);
  const snapshot = readCli('library');
  const [firstEntry] = snapshot.entries;
  assert(firstEntry, 'The scanned entry was missing');
  let activeSession = await start();
  await activeSession.$('button*=fixture.nes').waitForDisplayed();
  const sparseSize = 256 * 1024 * 1024;
  const fixtureNames = ['synthetic-a.bin', 'synthetic-b.bin', 'synthetic-c.bin'];
  for (const name of fixtureNames) await writeFile(join(folder, name), '0', { flag: 'wx' });
  const order: string[] = [];
  for await (const entry of await opendir(folder)) order.push(entry.name);
  // Both the scanner and opendir use directory order. Keep the first file small
  // so there is an observed count before two slower reads give WebDriver time to cancel.
  const largeNames = order
    .slice(1)
    .filter((name) => fixtureNames.includes(name))
    .slice(0, 2);
  assert.equal(largeNames.length, 2);
  for (const name of largeNames) {
    const file = await open(join(folder, name), 'r+');
    try {
      await file.truncate(sparseSize);
    } finally {
      await file.close();
    }
  }
  const eventListener = await activeSession.execute(async () => {
    const updates: unknown[] = [];
    window.rabbitdenSmokeScanEvents = updates;
    const api = window.__TAURI_INTERNALS__;
    return api.invoke('plugin:event|listen', {
      event: 'scan-progress-changed',
      target: { kind: 'Any' },
      handler: api.transformCallback(({ payload }) => updates.push(payload)),
    });
  });
  assert.equal(typeof eventListener, 'number');
  const rescan = activeSession.$('button=Rescan');
  await rescan.waitForEnabled();
  await rescan.click();
  try {
    await activeSession.waitUntil(
      () =>
        activeSession.execute(() =>
          window.rabbitdenSmokeScanEvents.some(
            (event) =>
              typeof event === 'object' &&
              event !== null &&
              'state' in event &&
              event.state === 'running' &&
              'filesExamined' in event &&
              typeof event.filesExamined === 'number' &&
              event.filesExamined > 0,
          ),
        ),
      {
        interval: 40,
        timeout: 15_000,
        timeoutMsg: 'No observed running progress reached the native WebView',
      },
    );
  } catch (error) {
    const diagnostics = await Promise.allSettled([
      activeSession.execute(() => window.rabbitdenSmokeScanEvents),
      Promise.resolve().then(() => readCli('scan-jobs')),
    ]);
    const [events, jobs] = diagnostics;
    console.error(
      'Observed events and persisted jobs:',
      events.status === 'fulfilled'
        ? events.value.map((update) =>
            isRecord(update) ? [update.state, update.filesExamined] : update,
          )
        : events.reason,
      jobs.status === 'fulfilled'
        ? jobs.value.map((job) => [job.state, job.filesExamined])
        : jobs.reason,
    );
    throw error;
  }
  const progress = activeSession.$('progress[aria-label="Scanning local files"]');
  const examined = progress.$('..').$('p');
  await activeSession.waitUntil(
    async () => /[1-9]\d* files? examined/.test(await examined.getText()),
    { interval: 40, timeoutMsg: 'The native view did not show observed progress' },
  );
  const cancelScan = activeSession.$('button=Cancel scan');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The scan cancel control was missing');
      button.focus();
    },
    await cancelScan.getElement(),
  );
  await activeSession.keys(['Enter']);
  await activeSession.$('button=Retry scan').waitForDisplayed();
  assert.equal(await activeSession.execute(() => document.activeElement?.id), 'main-content');
  const [cancelled] = readCli('scan-jobs');
  assert(cancelled, 'The cancelled scan job was missing');
  assert.equal(cancelled.state, 'cancelled');
  assert.deepEqual(readCli('library'), snapshot);
  for (const name of fixtureNames) {
    const file = join(folder, name);
    assert.equal((await stat(file)).size, largeNames.includes(name) ? sparseSize : 1);
    await rm(file);
  }
  activeSession = await restart();
  const retryScan = activeSession.$('button=Retry scan');
  await retryScan.waitForDisplayed();
  await retryScan.click();
  await activeSession.waitUntil(
    () => {
      const [newest] = readCli('scan-jobs');
      return newest?.state === 'completed' && newest.retryOf === cancelled.id;
    },
    { timeoutMsg: 'Retry did not publish through the native UI' },
  );
  const afterRetry = readCli('library');
  assert.equal(afterRetry.entries.length, 1);
  const [retriedEntry] = afterRetry.entries;
  assert(retriedEntry, 'The retried scan entry was missing');
  assert.equal(retriedEntry.id, firstEntry.id);
  assert.deepEqual(await readFile(source), bytes);
  console.log(
    'Generated progress reached the native WebView. Keyboard cancellation preserved the inventory and retry worked after restart.',
  );

  for (let attempt = 0; attempt < 20; attempt += 1) {
    runCli('scan', folder);
  }
  await activeSession.$('a=Recovery').click();
  await activeSession.$('summary=Scan history').click();
  const olderAttempts = activeSession.$('button=Older attempts');
  await olderAttempts.waitForEnabled();
  const history = activeSession.$('ul[aria-label="Scan attempts on this page"]');
  assert.equal((await history.$$('li')).length, 20);
  assert.equal((await history.$$('button=Retry scan')).length, 0);
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement))
        throw new Error('The older-attempts control was missing');
      button.focus();
    },
    await olderAttempts.getElement(),
  );
  await activeSession.keys(['Enter']);
  const historyRetry = history.$('button=Retry scan');
  await historyRetry.waitForDisplayed();
  assert.equal(await olderAttempts.getAttribute('aria-disabled'), 'true');
  assert.match(
    await activeSession.execute(() => document.activeElement?.textContent ?? ''),
    /Older attempts/,
  );
  const newestAttempts = activeSession.$('button=Newest attempts');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement))
        throw new Error('The newest-attempts control was missing');
      button.focus();
    },
    await newestAttempts.getElement(),
  );
  await activeSession.keys(['Enter']);
  await olderAttempts.waitForEnabled();
  assert.match(
    await activeSession.execute(() => document.activeElement?.textContent ?? ''),
    /Newest attempts/,
  );
  await olderAttempts.click();
  await historyRetry.waitForDisplayed();
  await historyRetry.click();
  await activeSession.waitUntil(
    () => {
      const [newest] = readCli('scan-jobs');
      return newest?.state === 'completed' && newest.retryOf === cancelled.id;
    },
    { timeoutMsg: 'The older attempt was not retried through Recovery' },
  );
  assert.deepEqual(await readFile(source), bytes);
  console.log(
    'Native Recovery paged past 20 newer attempts and retried the retained cancelled scan.',
  );
}
