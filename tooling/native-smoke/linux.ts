import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { createHash } from 'node:crypto';
import { constants } from 'node:fs';
import {
  access,
  mkdir,
  mkdtemp,
  open,
  opendir,
  readFile,
  rename,
  rm,
  stat,
  symlink,
  writeFile,
} from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

import type {
  LibraryEntry,
  LibraryRoot,
  ScanJob,
  ScanJobState,
} from '../../packages/contracts/src/index.ts';

type Session = Awaited<ReturnType<typeof remote>>;
type SmokeLibrary = {
  roots: Pick<LibraryRoot, 'path'>[];
  entries: Pick<LibraryEntry, 'id' | 'relativePath' | 'sha256'>[];
};
type SmokeJob = Pick<ScanJob, 'id' | 'state' | 'filesExamined' | 'retryOf'>;

declare global {
  interface Window {
    rabbitdenSmokeScanEvents: unknown[];
    __TAURI_INTERNALS__: {
      invoke(command: string, args: Record<string, unknown>): Promise<unknown>;
      transformCallback(callback: (event: { payload: unknown }) => void): number;
    };
  }
}

for (const key of ['NO_PROXY', 'no_proxy']) {
  process.env[key] = [process.env[key], '127.0.0.1'].filter(Boolean).join(',');
}
const { remote } = await import('webdriverio');

const desktop =
  process.env.RABBITDEN_NATIVE_BINARY ??
  fileURLToPath(new URL('../../target/debug/rabbitden-desktop', import.meta.url));
const cli = fileURLToPath(new URL('../../target/debug/raden', import.meta.url));
const gtkControl = fileURLToPath(new URL('./gtk-control.py', import.meta.url));
const port = Number(process.env.RABBITDEN_WEBDRIVER_PORT ?? 4444);
const driverUrl = `http://127.0.0.1:${port}`;
const pickerTitle = 'Add a folder to RAbbitDen';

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
const bytes = Buffer.alloc(16 + 16_384);
bytes.write('NES\x1a');
bytes[4] = 1;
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

function checkPort(portNumber: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once('error', reject);
    probe.listen(portNumber, '127.0.0.1', () => {
      probe.close((error) => (error ? reject(error) : resolve()));
    });
  });
}

function pickerWindow(title = pickerTitle) {
  const result = spawnSync('xdotool', ['search', '--onlyvisible', '--name', `^${title}$`], {
    encoding: 'utf8',
    timeout: 2000,
  });
  if (result.error) throw result.error;
  return result.stdout.trim().split('\n')[0] ?? '';
}

function input(...args: string[]) {
  execFileSync('xdotool', args, { stdio: 'inherit', timeout: 4000 });
}

async function clickNative(session: Session, label: string, title = pickerTitle) {
  let point: string[] | undefined;
  await session.waitUntil(
    () => {
      const result = spawnSync('/usr/bin/python3', [gtkControl, title, label], {
        encoding: 'utf8',
        timeout: 2000,
      });
      if (result.error) throw result.error;
      if (result.status === 2) return false;
      assert.equal(result.status, 0, result.stderr);
      point = result.stdout.trim().split(' ');
      return true;
    },
    { timeoutMsg: `GTK control missing: ${label}` },
  );
  assert(point, `GTK control coordinates missing: ${label}`);
  input('mousemove', ...point, 'click', '1');
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isScanState(value: unknown): value is ScanJobState {
  return (
    value === 'running' ||
    value === 'completed' ||
    value === 'cancelled' ||
    value === 'interrupted' ||
    value === 'failed'
  );
}

function isSmokeJob(value: unknown): value is SmokeJob {
  return (
    isRecord(value) &&
    typeof value.id === 'string' &&
    isScanState(value.state) &&
    typeof value.filesExamined === 'number' &&
    (value.retryOf === null || typeof value.retryOf === 'string')
  );
}

function isSmokeLibrary(value: unknown): value is SmokeLibrary {
  return (
    isRecord(value) &&
    Array.isArray(value.roots) &&
    Array.isArray(value.entries) &&
    value.roots.every((root: unknown) => isRecord(root) && typeof root.path === 'string') &&
    value.entries.every(
      (entry: unknown) =>
        isRecord(entry) &&
        typeof entry.id === 'string' &&
        typeof entry.relativePath === 'string' &&
        typeof entry.sha256 === 'string',
    )
  );
}

function runCli(...args: string[]): unknown {
  return JSON.parse(
    execFileSync(cli, ['--channel', channel, ...args, '--json'], { env, encoding: 'utf8' }),
  );
}

function readCli(command: 'doctor'): { dataDirectory: string };
function readCli(command: 'library'): SmokeLibrary;
function readCli(command: 'scan-jobs'): SmokeJob[];
function readCli(
  command: 'doctor' | 'library' | 'scan-jobs',
): { dataDirectory: string } | SmokeLibrary | SmokeJob[] {
  const result = runCli(command);
  if (command === 'doctor') {
    assert(
      isRecord(result) && typeof result.dataDirectory === 'string',
      'Invalid RADen doctor result',
    );
    return { dataDirectory: result.dataDirectory };
  }
  if (command === 'library') {
    assert(isSmokeLibrary(result), 'Invalid RADen library result');
    // Preserve the whole decoded object for the original deep-equality checks;
    // only the fields this smoke consumes are claimed by the narrowed type.
    return result;
  }
  assert(
    isRecord(result) && Array.isArray(result.jobs) && result.jobs.every(isSmokeJob),
    'Invalid RADen scan-jobs result',
  );
  return result.jobs;
}

function listenerPids(portNumber: number): string[] {
  const listeners = execFileSync('ss', ['-Hltnp', 'sport', '=', `:${portNumber}`], {
    encoding: 'utf8',
    timeout: 2000,
  });
  return Array.from(listeners.matchAll(/pid=(\d+),/g), (match) => {
    assert(match[1], 'Listener PID was missing');
    return match[1];
  });
}

async function ownsDriverListeners(driver: ChildProcess) {
  if (!driver.pid || driver.exitCode !== null) return false;
  if (!listenerPids(port).includes(String(driver.pid))) return false;
  const children = await readFile(`/proc/${driver.pid}/task/${driver.pid}/children`, 'utf8').catch(
    (error: unknown) => {
      if (isRecord(error) && error.code === 'ENOENT') return '';
      throw error;
    },
  );
  return listenerPids(port + 1).some((pid) => children.trim().split(/\s+/).includes(pid));
}

function startSession() {
  const capabilities: WebdriverIO.Capabilities & { 'tauri:options': { application: string } } = {
    'tauri:options': { application: desktop },
  };
  return remote({
    hostname: '127.0.0.1',
    port,
    path: '/',
    logLevel: 'error',
    connectionRetryCount: 0,
    capabilities,
  });
}

async function startOwnedSession(driver: ChildProcess) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (driver.exitCode !== null) break;
    if (await ownsDriverListeners(driver)) {
      const status: unknown = await fetch(`${driverUrl}/status`, {
        signal: AbortSignal.timeout(1000),
      })
        .then((response) => response.json())
        .catch(() => null);
      if (
        isRecord(status) &&
        isRecord(status.value) &&
        status.value.ready === true &&
        (await ownsDriverListeners(driver))
      )
        return startSession();
    }
    await delay(100);
  }
  throw new Error(
    'Tauri WebDriver and its native child did not become ready on the assigned ports',
  );
}

let driver: ChildProcess | undefined;
let stopped: Promise<void> | undefined;
let session: Session | undefined;
let cleanup: Promise<void> | undefined;
let interrupted = false;

function cleanUp() {
  cleanup ??= (async () => {
    if (driver?.pid) {
      try {
        process.kill(-driver.pid, 'SIGTERM');
      } catch (error) {
        if (!isRecord(error) || error.code !== 'ESRCH') throw error;
      }
    }
    await stopped;
    await rm(scratch, { recursive: true, force: true });
  })();
  return cleanup;
}

for (const [signal, exitCode] of [
  ['SIGINT', 130],
  ['SIGTERM', 143],
] as const) {
  process.once(signal, () => {
    interrupted = true;
    void cleanUp().finally(() => process.exit(exitCode));
  });
}

try {
  await mkdir(folder);
  await writeFile(source, bytes);
  const { dataDirectory: blockedDirectory } = readCli('doctor');
  assert.equal(
    dirname(dirname(blockedDirectory)),
    data,
    'RADen resolved storage outside the fixture',
  );
  await mkdir(dirname(blockedDirectory), { recursive: true });
  await writeFile(blockedDirectory, 'Block application data directory creation');
  if (interrupted) throw new Error('Native smoke test interrupted');
  const startedDriver = spawn(
    'tauri-driver',
    ['--port', String(port), '--native-port', String(port + 1)],
    {
      cwd: scratch,
      detached: true,
      env,
      stdio: 'inherit',
    },
  );
  driver = startedDriver;
  stopped = new Promise((done) => startedDriver.once('close', () => done()));
  startedDriver.once('error', (error) => console.error(error.message));
  let activeSession = await startOwnedSession(startedDriver);
  session = activeSession;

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

  await fileChoice.click();
  const raDetail = activeSession.$('.compatibility-detail');
  await raDetail.$('p=No saved file check').waitForDisplayed();
  const checkFile = raDetail.$('button=Check file');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The check control was missing');
      button.focus();
    },
    await checkFile.getElement(),
  );
  await activeSession.keys(['Enter']);
  await raDetail.$('p=No match in imported public listings').waitForDisplayed();
  assert.equal(
    await activeSession.execute(() => document.activeElement?.textContent?.trim()),
    'Check file',
  );
  const identity = () => runCli('ra-identity', firstEntry.id, '--system-id', '7');
  const unknown = identity();
  assert(isRecord(unknown) && unknown.state === 'unknown' && isRecord(unknown.observation));
  const raHash = unknown.observation.raHash;
  assert.equal(raHash, 'ce338fe6899778aacfc28414f2d9498b');
  const capture = join(scratch, 'synthetic-ra-capture.json');
  await writeFile(
    capture,
    JSON.stringify({
      formatVersion: 1,
      systemId: 7,
      pageGameId: 910000001,
      sourceUrl: 'https://retroachievements.org/game/910000001/hashes',
      title: 'Synthetic cartridge listing',
      capturedAt: '2026-01-01T00:00:00Z',
      listedHashCount: 1,
      hashes: [{ md5: raHash, labels: [] }],
    }),
  );
  runCli('import-ra-capture', capture);
  const indexCapture = join(scratch, 'synthetic-ra-game-index.json');
  await writeFile(
    indexCapture,
    JSON.stringify({
      formatVersion: 1,
      systemId: 7,
      offset: 0,
      requestedCount: 1,
      receivedCount: 1,
      statusCode: 200,
      sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=1',
      capturedAt: '2026-01-02T00:00:00Z',
      response: [
        {
          ID: 910000002,
          ConsoleID: 7,
          Title: 'Synthetic index owner',
          NumAchievements: 3,
          DateModified: null,
          ImageIcon: null,
          Hashes: [raHash],
        },
      ],
    }),
  );
  runCli('import-ra-game-index', indexCapture);
  await activeSession.$('button[aria-label="Close file details"]').click();
  await fileChoice.click();
  await raDetail.$('p=Listed as compatible').waitForDisplayed();
  assert.equal(await raDetail.$('strong').getText(), 'Synthetic cartridge listing');
  await raDetail.$('p=Public listing page 910000001').waitForDisplayed();
  await raDetail.$('p=Matched Synthetic index owner in the saved game index.').waitForDisplayed();
  await raDetail.$('p=Indexed RetroAchievements game 910000002').waitForDisplayed();
  await raDetail.$('dt=Index source').waitForDisplayed();
  await raDetail.$('dd*=Offline capture').waitForDisplayed();
  const profileSetupLink = 'a=Choose a profile for Library progress';
  const profileSetup = raDetail.$('section.ra-saved-progress').$(profileSetupLink);
  await profileSetup.waitForDisplayed();
  assert.equal(
    await activeSession.execute(
      (link) => link.getAttribute('href'),
      await profileSetup.getElement(),
    ),
    '/#/retroachievements',
  );
  await profileSetup.click();
  const profileForm = activeSession.$(
    '//form[.//h2[normalize-space(.) = "Library progress profile"]]',
  );
  await profileForm.waitForDisplayed();
  await profileForm.$('input[name="profile"]').waitForDisplayed();
  await profileForm.$('button=Find profile').waitForDisplayed();

  await activeSession.$('.desktop-sidebar nav.primary-navigation a[href="/#/library"]').click();
  const fixtureDetails = activeSession.$('button[aria-label="View details for fixture.nes"]');
  await fixtureDetails.waitForDisplayed();
  await fixtureDetails.click();
  const savedProgress = activeSession.$('.compatibility-detail section.ra-saved-progress');
  await savedProgress.$(profileSetupLink).waitForDisplayed();
  const accountUlid = '00000000000000000000000ABC';
  execFileSync('/usr/bin/python3', [
    '-c',
    `import sqlite3, sys
database, account = sys.argv[1:]
with sqlite3.connect(database) as connection:
    connection.execute(
        "INSERT INTO ra_account_profiles VALUES (?, 'Synthetic player', 90, 25, 0, ?, '2026-01-02T00:00:00Z', ?)",
        (account, f'https://retroachievements.org/API/API_GetUserProfile.php?u={account}', 'c' * 64))
    connection.execute(
        "INSERT INTO ra_account_game_progress VALUES (?, 910000002, 7, 'Synthetic index owner', 3, 3, 2, 'beaten-softcore', '2026-01-01T00:00:00Z', ?, '2026-01-02T00:00:00Z', ?)",
        (account, f'https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=910000002&u={account}&a=1', 'd' * 64))`,
    join(blockedDirectory, 'library.sqlite3'),
    accountUlid,
  ]);
  runCli('ra-account', 'select', accountUlid);
  const progress = runCli('ra-game-progress', '910000002');
  assert(isRecord(progress) && isRecord(progress.highestAward));
  assert.equal(progress.accountUlid, accountUlid);
  assert.equal(progress.highestAward.kind, 'beaten_casual');
  await savedProgress.$('button[aria-label="Reload saved progress"]').click();
  await savedProgress.$('p=Synthetic player').waitForDisplayed();
  await savedProgress.$('dd=Beaten (Casual)').waitForDisplayed();
  await savedProgress.$('dd=2 of 3').waitForDisplayed();
  const ownership = runCli('ra-game-ownership', firstEntry.id, '--system-id', '7');
  assert(isRecord(ownership) && isRecord(ownership.ownership));
  assert.equal(ownership.ownership.state, 'matched');
  assert(isRecord(ownership.ownership.game));
  assert.equal(ownership.ownership.game.gameId, 910000002);
  const listed = identity();
  assert(isRecord(listed) && listed.state === 'listed_compatible');
  assert.deepEqual(listed.observation, unknown.observation);
  assert.deepEqual(await readFile(source), bytes);
  const raCaptures = process.env.RABBITDEN_NATIVE_RA_CAPTURES;
  if (raCaptures) {
    await mkdir(raCaptures, { recursive: true });
    for (const [label, width, height] of [
      ['desktop', 1360, 900],
      ['compact', 620, 540],
    ] as const) {
      await activeSession.setWindowSize(width, height);
      await activeSession.execute(
        (section: unknown) => {
          if (!(section instanceof HTMLElement)) throw new Error('File details were missing');
          section.scrollIntoView({ block: 'center' });
        },
        await savedProgress.getElement(),
      );
      assert(
        await activeSession.execute(
          () => document.documentElement.scrollWidth <= window.innerWidth,
        ),
        'The RA check overflowed the native window',
      );
      await activeSession.saveScreenshot(join(raCaptures, `ra-check-${label}.png`));
    }
    await activeSession.setWindowSize(1360, 900);
  }
  console.log(
    'Native File details displayed separate listing and game index results, plus saved account progress.',
  );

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
  const chooseFixtureArchive = async (control: string, title: string, filename: string) => {
    await activeSession.$(`button=${control}`).click();
    await activeSession.waitUntil(() => Boolean(pickerWindow(title)));
    await clickNative(activeSession, 'Home', title);
    await clickNative(activeSession, filename, title);
    await clickNative(activeSession, 'Open', title);
  };
  await chooseFixtureArchive('Choose backup', archiveTitle, name);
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
    execFileSync(cli, ['--data-dir', recoveredPath, 'library', '--json'], {
      env,
      encoding: 'utf8',
    });
  const recovered: unknown = JSON.parse(recoveredInventory());
  assert(isSmokeLibrary(recovered), 'RADen could not reopen the workspace restored by the desktop');
  assert.deepEqual(recovered, snapshot);
  assert.deepEqual(readCli('library'), snapshot);
  assert.deepEqual(await readFile(source), bytes);
  console.log('GTK backup and restore preserved the inventory opened by RADen and source bytes');

  const destinationOnly = join(scratch, 'Destination only');
  await mkdir(destinationOnly);
  await writeFile(join(destinationOnly, 'extra.bin'), 'destination fixture');
  execFileSync(cli, ['--data-dir', recoveredPath, 'scan', destinationOnly, '--json'], { env });
  const occupiedInventory = recoveredInventory();
  await activeSession.$('button=Review restore').click();
  const comparison = activeSession.$('table.recovery-comparison');
  await comparison.waitForDisplayed();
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
    execFileSync(cli, ['inspect-backup', destinationBackupPath, '--json'], {
      env,
      encoding: 'utf8',
    }),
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
  await activeSession.refresh();
  await activeSession.$('a=Recovery').click();
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  await activeSession.$('button=Undo a replacement').click();
  await chooseFixtureArchive(
    'Choose previous backup',
    'Choose previous backup',
    'rabbitden-destination-backup.sqlite3',
  );
  await activeSession.$('button=Choose folder').click();
  await activeSession.waitUntil(() => Boolean(pickerWindow(directoryTitle)));
  await clickNative(activeSession, 'Home', directoryTitle);
  await clickNative(activeSession, recoveredName, directoryTitle);
  await clickNative(activeSession, 'Open', directoryTitle);
  await chooseFixtureArchive('Choose installed backup', 'Choose installed backup', name);
  await activeSession.$('button=Review undo').click();
  await activeSession.$('p=Ready to undo.').waitForDisplayed();
  assert.deepEqual(JSON.parse(recoveredInventory()), snapshot);
  if (captureDirectory) {
    await captureComparison('undo-review-desktop.png');
    await activeSession.setWindowSize(620, 540);
    await captureComparison('undo-review-compact.png');
  }
  await activeSession.$('button=Undo replacement').click();
  await activeSession.$('p=Replacement undone.').waitForDisplayed();
  assert.equal(recoveredInventory(), occupiedInventory);
  assert.deepEqual(await readFile(source), bytes);
  assert.deepEqual(await readFile(archive), incomingArchiveBytes);
  assert.deepEqual(await readFile(destinationBackupPath), preservedArchiveBytes);
  assert.equal(await readFile(join(destinationOnly, 'extra.bin'), 'utf8'), 'destination fixture');
  console.log('Native replacement and undo preserved both archives and the original files');

  await activeSession.$('button=Back to restore').click();
  await chooseFixtureArchive('Choose backup', archiveTitle, name);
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

  await activeSession.deleteSession();
  session = undefined;
  activeSession = await startOwnedSession(startedDriver);
  session = activeSession;
  const restoredFile = activeSession.$('button.file-choice');
  await restoredFile.waitForDisplayed();
  assert.match(await restoredFile.getText(), /fixture\.nes/);
  console.log('Fresh desktop process reopened persisted inventory');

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
    const updates = await activeSession.execute(() => window.rabbitdenSmokeScanEvents);
    const jobs = readCli('scan-jobs');
    console.error(
      'Observed events and persisted jobs:',
      updates.map((update) => (isRecord(update) ? [update.state, update.filesExamined] : update)),
      jobs.map((job) => [job.state, job.filesExamined]),
    );
    throw error;
  }
  await activeSession.waitUntil(
    async () => /[1-9]\d* files? examined/.test(await activeSession.$('.scan-message').getText()),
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
  await activeSession.deleteSession();
  activeSession = await startOwnedSession(startedDriver);
  session = activeSession;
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

  for (let attempt = 0; attempt < 20; attempt += 1) {
    execFileSync(cli, ['--channel', channel, 'scan', folder, '--json'], { env });
  }
  await activeSession.$('a=Recovery').click();
  await activeSession.$('summary=Scan history').click();
  const olderAttempts = activeSession.$('button=Older attempts');
  await olderAttempts.waitForEnabled();
  const history = activeSession.$('.scan-history-list');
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

  await activeSession.setWindowSize(620, 540);
  const menu = activeSession.$('button[aria-label="Open navigation"]');
  await menu.waitForDisplayed();
  const compactFits = () =>
    activeSession.execute(
      () =>
        window.innerWidth < 700 &&
        window.innerHeight < 600 &&
        document.documentElement.scrollWidth <= window.innerWidth,
    );
  assert(await compactFits(), 'The compact Library window exceeded its viewport');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The navigation control was missing');
      button.focus();
    },
    await menu.getElement(),
  );
  await activeSession.keys(['Enter']);
  const drawer = activeSession.$('.mobile-sidebar');
  const drawerHasFocus = () =>
    activeSession.execute(() => document.activeElement?.classList.contains('mobile-nav-close'));
  await drawer.waitForDisplayed();
  await activeSession.waitUntil(drawerHasFocus);
  await activeSession.keys(['Escape']);
  await drawer.waitForDisplayed({ reverse: true });
  assert(
    await activeSession.execute(() => document.activeElement?.classList.contains('mobile-menu')),
  );
  await activeSession.keys(['Enter']);
  await activeSession.waitUntil(drawerHasFocus);
  const drawerElement = await drawer.getElement();
  const recoveryLink = await drawerElement
    .$('nav.primary-navigation a[href="/#/recovery"]')
    .getElement();
  assert(recoveryLink.elementId, 'The compact drawer is missing its Recovery link');
  const drawerFocusId = async () => {
    const focused = await activeSession.$(await activeSession.getActiveElement()).getElement();
    const inside = await activeSession.execute(
      (panel, element) => panel.contains(element) && document.activeElement === element,
      drawerElement,
      focused,
    );
    assert(inside, 'Keyboard focus left the compact drawer before reaching Recovery');
    return focused.elementId;
  };
  let focusedId = await drawerFocusId();
  const visited = new Set([focusedId]);
  const deadline = performance.now() + (activeSession.options.waitforTimeout ?? 5000);
  while (focusedId !== recoveryLink.elementId) {
    await activeSession.keys(['Tab']);
    focusedId = await drawerFocusId();
    assert(!visited.has(focusedId), 'Keyboard focus cycled in the compact drawer before Recovery');
    assert(performance.now() < deadline, 'Keyboard focus did not reach Recovery in time');
    visited.add(focusedId);
  }
  await activeSession.keys(['Enter']);
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  await drawer.waitForDisplayed({ reverse: true });
  await activeSession.waitUntil(() =>
    activeSession.execute(() => {
      const heading = document.querySelector('main h1');
      if (!heading || document.activeElement !== heading) return false;
      const bounds = heading.getBoundingClientRect();
      return bounds.top >= 0 && bounds.bottom <= window.innerHeight;
    }),
  );
  assert(await compactFits(), 'The compact Recovery window exceeded its viewport');

  await menu.click();
  await activeSession.waitUntil(drawerHasFocus);
  await activeSession.execute(() => window.history.back());
  await drawer.waitForDisplayed({ reverse: true });
  await activeSession.waitUntil(() =>
    activeSession.execute(
      () => document.activeElement?.matches('main h1') && document.title === 'Library | RAbbitDen',
    ),
  );
  await activeSession.execute(() => window.history.forward());
  await activeSession.waitUntil(() =>
    activeSession.execute(
      () =>
        document.activeElement?.matches('main h1') &&
        document.title === 'Workspace recovery | RAbbitDen',
    ),
  );
  console.log('The compact native window reached Library and Recovery with keyboard drawer focus.');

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
} finally {
  try {
    await session?.deleteSession();
  } finally {
    await cleanUp();
  }
}
