import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { access, mkdir, mkdtemp, open, opendir, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { constants } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

for (const key of ['NO_PROXY', 'no_proxy']) {
  process.env[key] = [process.env[key], '127.0.0.1'].filter(Boolean).join(',');
}
const { remote } = await import('webdriverio');

const desktop = fileURLToPath(new URL('../../target/debug/rabbitden-desktop', import.meta.url));
const cli = fileURLToPath(new URL('../../target/debug/raden', import.meta.url));
const gtkControl = fileURLToPath(new URL('./gtk-control.py', import.meta.url));
const port = Number(process.env.RABBITDEN_WEBDRIVER_PORT ?? 4444);
const driverUrl = `http://127.0.0.1:${port}`;
const pickerTitle = '^Add a folder to RAbbitDen$';

assert(Number.isInteger(port) && port >= 1024 && port < 65535, 'Invalid WebDriver port');
await Promise.all([
  access(desktop, constants.X_OK),
  access(cli, constants.X_OK),
  checkPort(port),
  checkPort(port + 1),
]);

const scratch = await mkdtemp(join(tmpdir(), 'rabbitden-native-'));
const data = join(scratch, 'data');
const folderName = 'Synthetic games';
const folder = join(scratch, folderName);
const source = join(folder, 'fixture.nes');
const bytes = Buffer.from('Synthetic inventory bytes\n');
const channel = process.env.RABBITDEN_NATIVE_CHANNEL ?? 'stable';
const env = {
  ...process.env,
  HOME: scratch,
  XDG_DATA_HOME: data,
  XDG_CONFIG_HOME: join(scratch, 'config'),
  XDG_CACHE_HOME: join(scratch, 'cache'),
  XDG_STATE_HOME: join(scratch, 'state'),
  GDK_BACKEND: 'x11',
  LIBGL_ALWAYS_SOFTWARE: '1',
  LC_ALL: 'C.UTF-8',
};

function checkPort(portNumber) {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once('error', reject);
    probe.listen(portNumber, '127.0.0.1', () => probe.close(resolve));
  });
}

function pickerWindow() {
  const result = spawnSync('xdotool', ['search', '--onlyvisible', '--name', pickerTitle], {
    encoding: 'utf8',
    timeout: 2000,
  });
  if (result.error) throw result.error;
  return result.stdout.trim().split('\n')[0];
}

function input(...args) {
  execFileSync('xdotool', args, { stdio: 'inherit', timeout: 4000 });
}

async function clickNative(session, label) {
  let point;
  await session.waitUntil(() => {
    const result = spawnSync('/usr/bin/python3', [gtkControl, label], {
      encoding: 'utf8',
      timeout: 2000,
    });
    if (result.error) throw result.error;
    if (result.status === 2) return false;
    assert.equal(result.status, 0, result.stderr);
    point = result.stdout.trim().split(' ');
    return true;
  }, { timeoutMsg: `GTK control missing: ${label}` });
  input('mousemove', ...point, 'click', '1');
}

function readCli(command) {
  const args = ['--channel', channel, command, '--json'];
  return JSON.parse(execFileSync(cli, args, { env, encoding: 'utf8' }));
}

function listenerPids(portNumber) {
  const listeners = execFileSync('ss', ['-Hltnp', 'sport', '=', `:${portNumber}`], {
    encoding: 'utf8',
    timeout: 2000,
  });
  return Array.from(listeners.matchAll(/pid=(\d+),/g), ([, pid]) => pid);
}

async function ownsDriverListeners(driver) {
  if (!driver.pid || driver.exitCode !== null) return false;
  if (!listenerPids(port).includes(String(driver.pid))) return false;
  const children = await readFile(`/proc/${driver.pid}/task/${driver.pid}/children`, 'utf8')
    .catch((error) => {
      if (error.code === 'ENOENT') return '';
      throw error;
    });
  return listenerPids(port + 1).some((pid) => children.trim().split(/\s+/).includes(pid));
}

function startSession() {
  return remote({
    hostname: '127.0.0.1',
    port,
    path: '/',
    logLevel: 'error',
    connectionRetryCount: 0,
    capabilities: { 'tauri:options': { application: desktop } },
  });
}

async function startOwnedSession(driver) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (driver.exitCode !== null) break;
    if (await ownsDriverListeners(driver)) {
      const status = await fetch(`${driverUrl}/status`, {
        signal: AbortSignal.timeout(1000),
      }).then((response) => response.json()).catch(() => null);
      if (status?.value?.ready && await ownsDriverListeners(driver)) return startSession();
    }
    await delay(100);
  }
  throw new Error('Tauri WebDriver and its native child did not become ready on the assigned ports');
}

let driver;
let stopped;
let session;
let cleanup;
let interrupted = false;

function cleanUp() {
  cleanup ??= (async () => {
    if (driver?.pid) {
      try {
        process.kill(-driver.pid, 'SIGTERM');
      } catch (error) {
        if (error.code !== 'ESRCH') throw error;
      }
    }
    await stopped;
    await rm(scratch, { recursive: true, force: true });
  })();
  return cleanup;
}

for (const [signal, exitCode] of [['SIGINT', 130], ['SIGTERM', 143]]) {
  process.once(signal, async () => {
    interrupted = true;
    try {
      await cleanUp();
    } finally {
      process.exit(exitCode);
    }
  });
}

try {
  await mkdir(folder);
  await writeFile(source, bytes);
  const { dataDirectory: blockedDirectory } = readCli('doctor');
  assert.equal(dirname(dirname(blockedDirectory)), data, 'RADen resolved storage outside the fixture');
  await mkdir(dirname(blockedDirectory), { recursive: true });
  await writeFile(blockedDirectory, 'Block application data directory creation');
  if (interrupted) throw new Error('Native smoke test interrupted');
  driver = spawn('tauri-driver', ['--port', String(port), '--native-port', String(port + 1)], {
    cwd: scratch,
    detached: true,
    env,
    stdio: 'inherit',
  });
  stopped = new Promise((done) => driver.once('close', done));
  driver.once('error', (error) => console.error(error.message));
  session = await startOwnedSession(driver);

  const alert = session.$('[role="alert"]');
  await alert.waitForDisplayed();
  assert((await alert.getText()).includes(blockedDirectory));
  await rm(blockedDirectory);
  await session.$('button=Reload library').click();
  const addFolder = session.$('button=Add folder');
  const waitForIdle = () => session.waitUntil(async () =>
    await addFolder.isEnabled() && !(await alert.isExisting())
  );
  await waitForIdle();
  const database = await stat(join(blockedDirectory, 'library.sqlite3'));
  assert(database.isFile() && database.size > 0, 'Reload did not initialize the application database');
  console.log('Storage failure and reload passed');
  console.log(await session.execute(() => navigator.userAgent));

  const beforeCancel = readCli('library');
  assert.equal(beforeCancel.roots.length, 0);
  await addFolder.click();
  await session.waitUntil(() => Boolean(pickerWindow()));
  input('windowfocus', '--sync', pickerWindow(), 'key', 'Escape');
  await session.waitUntil(() => !pickerWindow());
  await waitForIdle();
  assert.deepEqual(readCli('library'), beforeCancel);
  console.log('GTK folder picker canceled without adding a root');

  await addFolder.click();
  await session.waitUntil(() => Boolean(pickerWindow()));
  await clickNative(session, 'Home');
  await clickNative(session, folderName);
  await clickNative(session, 'Open');
  const fileChoice = session.$('button.file-choice');
  await fileChoice.waitForDisplayed();
  assert.match(await fileChoice.getText(), /fixture\.nes/);
  assert.equal(await session.$('h1').getText(), folderName);
  const snapshot = readCli('library');
  assert.equal(snapshot.roots.length, 1);
  assert.equal(snapshot.roots[0].path, folder);
  assert.equal(snapshot.entries.length, 1);
  assert.equal(snapshot.entries[0].relativePath, 'fixture.nes');
  assert.equal(snapshot.entries[0].sha256, createHash('sha256').update(bytes).digest('hex'));
  assert.deepEqual(await readFile(source), bytes);
  console.log('GTK picker scan matched RADen inventory and preserved source bytes');

  await session.deleteSession();
  session = undefined;
  session = await startOwnedSession(driver);
  const restoredFile = session.$('button.file-choice');
  await restoredFile.waitForDisplayed();
  assert.match(await restoredFile.getText(), /fixture\.nes/);
  console.log('Fresh desktop process reopened persisted inventory');

  const sparseSize = 256 * 1024 * 1024;
  const fixtureNames = ['synthetic-a.bin', 'synthetic-b.bin', 'synthetic-c.bin'];
  for (const name of fixtureNames) await writeFile(join(folder, name), '0', { flag: 'wx' });
  const order = [];
  for await (const entry of await opendir(folder)) order.push(entry.name);
  // Both the scanner and opendir use directory order. Keep the first file small
  // so there is an observed count before two slower reads give WebDriver time to cancel.
  const largeNames = order.slice(1).filter((name) => fixtureNames.includes(name)).slice(0, 2);
  assert.equal(largeNames.length, 2);
  for (const name of largeNames) {
    const file = await open(join(folder, name), 'r+');
    try {
      await file.truncate(sparseSize);
    } finally {
      await file.close();
    }
  }
  const eventListener = await session.execute(async () => {
    const updates = [];
    window.rabbitdenSmokeScanEvents = updates;
    const api = window.__TAURI_INTERNALS__;
    return api.invoke('plugin:event|listen', {
      event: 'scan-progress-changed',
      target: { kind: 'Any' },
      handler: api.transformCallback(({ payload }) => updates.push(payload)),
    });
  });
  assert.equal(typeof eventListener, 'number');
  const rescan = session.$('button=Rescan');
  await rescan.waitForEnabled();
  await rescan.click();
  try {
    await session.waitUntil(() => session.execute(() =>
      window.rabbitdenSmokeScanEvents.some((event) => event?.state === 'running' && event.filesExamined > 0)
    ), { interval: 40, timeout: 15_000, timeoutMsg: 'No observed running progress reached the native WebView' });
  } catch (error) {
    const updates = await session.execute(() => window.rabbitdenSmokeScanEvents);
    const jobs = readCli('scan-jobs');
    console.error('Observed events and persisted jobs:', updates.map((update) =>
      update && [update.state, update.filesExamined]), jobs.map((job) => [job.state, job.filesExamined]));
    throw error;
  }
  await session.waitUntil(async () => /[1-9]\d* files? examined/.test(
    await session.$('.scan-message').getText()
  ), { interval: 40, timeoutMsg: 'The native view did not show observed progress' });
  const cancelScan = session.$('button=Cancel scan');
  await session.execute((button) => button.focus(), await cancelScan.getElement());
  await session.keys(['Enter']);
  await session.$('button=Retry scan').waitForDisplayed();
  assert.equal(await session.execute(() => document.activeElement?.id), 'main-content');
  const [cancelled] = readCli('scan-jobs');
  assert.equal(cancelled.state, 'cancelled');
  assert.deepEqual(readCli('library'), snapshot);
  for (const name of fixtureNames) {
    const file = join(folder, name);
    assert.equal((await stat(file)).size, largeNames.includes(name) ? sparseSize : 1);
    await rm(file);
  }
  await session.deleteSession();
  session = await startOwnedSession(driver);
  const retryScan = session.$('button=Retry scan');
  await retryScan.waitForDisplayed();
  await retryScan.click();
  await session.waitUntil(() => {
    const [newest] = readCli('scan-jobs');
    return newest.state === 'completed' && newest.retryOf === cancelled.id;
  }, { timeoutMsg: 'Retry did not publish through the native UI' });
  const afterRetry = readCli('library');
  assert.equal(afterRetry.entries.length, 1);
  assert.equal(afterRetry.entries[0].id, snapshot.entries[0].id);
  assert.deepEqual(await readFile(source), bytes);
  console.log('Generated progress reached the native WebView. Keyboard cancellation preserved the inventory and retry worked after restart.');
} finally {
  try {
    await session?.deleteSession();
  } finally {
    await cleanUp();
  }
}
