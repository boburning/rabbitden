import { spawnSync } from 'node:child_process';
import { createHash, type BinaryLike } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

type SqlxRecord = {
  package: 'sqlx-cli';
  version: string;
  source: string;
  sha256: string;
  features: string[];
  source_changes: false;
  default_features: false;
  lockfile: string;
  lockfile_sha256: string;
};

type SqlxTool = ReturnType<typeof readSqlxTool>;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item: unknown) => typeof item === 'string');
}

function readRecord(provenance: Buffer): SqlxRecord {
  const record: unknown = JSON.parse(provenance.toString('utf8'));
  if (
    !isRecord(record) ||
    record.package !== 'sqlx-cli' ||
    record.source_changes !== false ||
    record.default_features !== false
  ) {
    throw new Error(
      'SQLx provisioning requires unchanged sqlx-cli source with default features disabled.',
    );
  }
  if (
    typeof record.version !== 'string' ||
    typeof record.source !== 'string' ||
    typeof record.sha256 !== 'string' ||
    !isStringArray(record.features) ||
    typeof record.lockfile !== 'string' ||
    typeof record.lockfile_sha256 !== 'string'
  ) {
    throw new Error(
      'SQLx provisioning requires string version/source/digests/lockfile and an array of feature names.',
    );
  }
  return {
    package: record.package,
    version: record.version,
    source: record.source,
    sha256: record.sha256,
    features: record.features,
    source_changes: record.source_changes,
    default_features: record.default_features,
    lockfile: record.lockfile,
    lockfile_sha256: record.lockfile_sha256,
  };
}

export function verifySqlxDigest(bytes: BinaryLike, expected: string, label: string) {
  if (
    !/^[a-f0-9]{64}$/.test(expected ?? '') ||
    createHash('sha256').update(bytes).digest('hex') !== expected
  ) {
    throw new Error(
      `${label} SHA-256 does not match tooling/sqlx-cli/provisioning.json. Installation stopped.`,
    );
  }
}

export function readSqlxTool(cwd: string) {
  const toolDirectory = join(cwd, 'tooling', 'sqlx-cli');
  const provenance = readFileSync(join(toolDirectory, 'provisioning.json'));
  const record = readRecord(provenance);
  const lockfile = readFileSync(join(toolDirectory, record.lockfile));
  verifySqlxDigest(lockfile, record.lockfile_sha256, 'Reviewed SQLx tool lock');

  const applicationLock = readFileSync(join(cwd, 'Cargo.lock'), 'utf8').replaceAll('\r\n', '\n');
  const sqlxPackage = applicationLock
    .split('[[package]]')
    .find((entry) => /^name = "sqlx"$/m.test(entry));
  const version = sqlxPackage?.match(/^version = "([^"]+)"$/m)?.[1];
  if (!version || version !== record.version) {
    throw new Error(
      'Cargo.lock and the reviewed SQLx CLI provisioning record must select the same SQLx version.',
    );
  }

  const installRoot = join(cwd, 'target', 'sqlx-cli');
  return {
    cwd,
    record,
    provenance,
    lockfile,
    installRoot,
    executable: join(installRoot, 'bin', `cargo-sqlx${process.platform === 'win32' ? '.exe' : ''}`),
    receiptPath: join(installRoot, 'provisioning.json'),
  };
}

export function verifySqlxExecutable(tool: SqlxTool, env: NodeJS.ProcessEnv = process.env) {
  const installed = spawnSync(tool.executable, ['sqlx', '--version'], {
    cwd: tool.cwd,
    env,
    encoding: 'utf8',
    shell: false,
    timeout: 10_000,
  });
  if (installed.error)
    throw new Error(`The repository SQLx CLI could not run: ${installed.error.message}`);
  if (
    installed.status !== 0 ||
    installed.stdout.trim().match(/^sqlx-cli-sqlx\s+(.+)$/)?.[1] !== tool.record.version
  ) {
    throw new Error(
      `The repository SQLx CLI must report version ${tool.record.version} successfully.`,
    );
  }
}

export function verifySqlxInstallation(tool: SqlxTool, env: NodeJS.ProcessEnv = process.env) {
  let receipt: Buffer;
  try {
    receipt = readFileSync(tool.receiptPath);
  } catch (error) {
    if (!(error instanceof Error) || !('code' in error) || error.code !== 'ENOENT') throw error;
    throw new Error('The repository SQLx CLI provisioning receipt is missing.');
  }
  if (!receipt.equals(tool.provenance)) {
    throw new Error(
      'The repository SQLx CLI provisioning receipt does not match the reviewed tool inputs.',
    );
  }
  // Never use Cargo's external-subcommand lookup or a same-version global tool.
  verifySqlxExecutable(tool, env);
}
