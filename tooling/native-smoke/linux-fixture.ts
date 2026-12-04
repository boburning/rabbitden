import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { constants } from 'node:fs';
import { access, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { TestContext } from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

import type {
  LibraryEntry,
  LibraryRoot,
  ScanJob,
  ScanJobState,
} from '../../packages/contracts/src/index.ts';
import { hasDirectChildListener } from './linux-listener.ts';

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

function checkPort(portNumber: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const probe = createServer();
    probe.once('error', reject);
    probe.listen(portNumber, '127.0.0.1', () => {
      probe.close((error) => (error ? reject(error) : resolve()));
    });
  });
}

export function pickerWindow(title = pickerTitle) {
  const result = spawnSync('xdotool', ['search', '--onlyvisible', '--name', `^${title}$`], {
    encoding: 'utf8',
    timeout: 2000,
  });
  if (result.error) throw result.error;
  return result.stdout.trim().split('\n')[0] ?? '';
}

export function input(...args: string[]) {
  execFileSync('xdotool', args, { stdio: 'inherit', timeout: 4000 });
}

export async function clickNative(session: Session, label: string, title = pickerTitle) {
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

export function runRaden(
  executable: string,
  args: string[],
  env: NodeJS.ProcessEnv,
  timeout = 45_000,
): string {
  // execFileSync waits for the child to exit after sending the configured signal.
  return execFileSync(executable, args, { env, encoding: 'utf8', timeout, killSignal: 'SIGKILL' });
}

export function isRecord(value: unknown): value is Record<string, unknown> {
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

export function isSmokeLibrary(value: unknown): value is SmokeLibrary {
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
  const pid = driver.pid;
  if (!pid || driver.exitCode !== null || driver.signalCode !== null) return false;
  if (!listenerPids(port).includes(String(pid))) return false;
  return (
    (await hasDirectChildListener(listenerPids(port + 1), pid)) &&
    driver.exitCode === null &&
    driver.signalCode === null
  );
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
    if (driver.exitCode !== null || driver.signalCode !== null) break;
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

export async function chooseFixtureArchive(
  session: Session,
  control: string,
  title: string,
  filename: string,
) {
  await session.$(`button=${control}`).click();
  await session.waitUntil(() => Boolean(pickerWindow(title)));
  await clickNative(session, 'Home', title);
  await clickNative(session, filename, title);
  await clickNative(session, 'Open', title);
}

// Each Node test owns its application profile, driver group and WebView session.
// Tests run sequentially because GTK and the assigned WebDriver ports are shared.
export async function createNativeFixture(t: TestContext) {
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
  let driver: ChildProcess | undefined;
  let driverClosed = true;
  let session: Session | undefined;
  let cleanup: Promise<void> | undefined;
  let interrupted = false;
  const cleanupWaitMs = 5000;
  const cleanupFailures: unknown[] = [];

  function signalDriverGroup(signal: 'SIGTERM' | 'SIGKILL') {
    if (!driver?.pid) return;
    try {
      process.kill(-driver.pid, signal);
    } catch (error) {
      if (!isRecord(error) || error.code !== 'ESRCH') cleanupFailures.push(error);
    }
  }

  async function waitForDriverGroup(signal: 'SIGTERM' | 'SIGKILL') {
    const deadline = performance.now() + cleanupWaitMs;
    for (;;) {
      let groupExists = false;
      if (driver?.pid) {
        try {
          process.kill(-driver.pid, 0);
          groupExists = true;
        } catch (error) {
          if (!isRecord(error) || error.code !== 'ESRCH') throw error;
        }
      }
      if (driverClosed && !groupExists) return;
      if (performance.now() >= deadline) {
        throw new Error(
          `Native smoke driver group did not stop within ${cleanupWaitMs}ms of ${signal}`,
        );
      }
      await delay(50);
    }
  }

  async function closeSession() {
    if (!session) return;
    const timeout = new AbortController();
    try {
      await Promise.race([
        session.deleteSession(),
        delay(cleanupWaitMs, undefined, { signal: timeout.signal }).then(() => {
          throw new Error(`Native smoke WebDriver session did not close within ${cleanupWaitMs}ms`);
        }),
      ]);
    } finally {
      timeout.abort();
    }
  }

  function cleanUp() {
    cleanup ??= (async () => {
      try {
        if (!interrupted) await closeSession();
      } catch (error) {
        cleanupFailures.push(error);
      }
      try {
        signalDriverGroup('SIGTERM');
        try {
          await waitForDriverGroup('SIGTERM');
        } catch (error) {
          cleanupFailures.push(error);
          signalDriverGroup('SIGKILL');
          await waitForDriverGroup('SIGKILL');
        }
        await rm(scratch, { recursive: true, force: true });
      } catch (error) {
        cleanupFailures.push(error);
        cleanupFailures.push(new Error(`Native smoke profile retained at ${scratch}`));
      } finally {
        process.off('SIGINT', interrupt);
        process.off('SIGTERM', terminate);
      }
      if (cleanupFailures.length > 0) {
        throw new AggregateError(cleanupFailures, 'Native smoke cleanup failed');
      }
    })();
    return cleanup;
  }
  function stopForSignal(exitCode: number) {
    interrupted = true;
    // Signal the owned group before any WebDriver request, including an in-flight cleanup.
    signalDriverGroup('SIGTERM');
    void cleanUp().then(
      () => process.exit(exitCode),
      (error: unknown) => {
        console.error(error);
        process.exit(exitCode);
      },
    );
  }
  const interrupt = () => stopForSignal(130);
  const terminate = () => stopForSignal(143);
  t.after(cleanUp);
  process.once('SIGINT', interrupt);
  process.once('SIGTERM', terminate);

  async function start() {
    assert(
      !driver,
      'This fixture already owns a driver; use restart for a new application process',
    );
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
    driverClosed = false;
    startedDriver.once('close', () => {
      driverClosed = true;
    });
    startedDriver.once('error', (error) => console.error(error.message));
    session = await startOwnedSession(startedDriver);
    await session.setWindowSize(1360, 900);
    return session;
  }

  async function restart() {
    assert(driver, 'The fixture driver has not started');
    const previous = session;
    session = undefined;
    await previous?.deleteSession();
    session = await startOwnedSession(driver);
    await session.setWindowSize(1360, 900);
    return session;
  }

  function runCli(...args: string[]): unknown {
    return JSON.parse(runRaden(cli, ['--channel', channel, ...args, '--json'], env));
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

  await mkdir(folder);
  await writeFile(source, bytes);
  return {
    scratch,
    data,
    folderName,
    folder,
    source,
    bytes,
    channel,
    env,
    cli,
    runCli,
    readCli,
    start,
    restart,
  };
}
