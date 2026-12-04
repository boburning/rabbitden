import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import { readSqlxTool, verifySqlxInstallation } from './sqlx-tool.ts';

const cwd = fileURLToPath(new URL('../', import.meta.url));
const args = process.argv.slice(2);
if (args.length !== 1 || (args[0] !== 'prepare' && args[0] !== '--check')) {
  console.error('Usage: node scripts/sqlx.ts <prepare | --check>');
  process.exit(2);
}
const check = args[0] === '--check';
let temporaryDirectory: string | undefined;

try {
  // SQLx prepare invokes Cargo through CARGO. Select the local CLI directly:
  // Cargo's external-subcommand lookup can otherwise prefer CARGO_HOME/bin.
  const cargo = process.env.CARGO || 'cargo';
  const toolEnvironment = { ...process.env, CARGO: cargo };
  const tool = readSqlxTool(cwd);
  try {
    verifySqlxInstallation(tool, toolEnvironment);
  } catch (error) {
    throw new Error(
      `${error instanceof Error ? error.message : String(error)} Run vp run db:provision.`,
    );
  }
  const localExecutable = tool.executable;

  temporaryDirectory = mkdtempSync(join(tmpdir(), 'rabbitden-sqlx-'));
  const databasePath = join(temporaryDirectory, 'schema.sqlite3');
  // Encode path components, preserving separators on both Windows and Unix.
  const databaseUrl = `sqlite://${databasePath.split(sep).map(encodeURIComponent).join('/')}`;
  const env: NodeJS.ProcessEnv = {
    ...toolEnvironment,
    DATABASE_URL: databaseUrl,
    SQLX_OFFLINE: 'false',
  };
  delete env.SQLX_OFFLINE_DIR;

  console.log('Creating a disposable database from the tracked migrations.');
  execFileSync(
    localExecutable,
    ['sqlx', 'database', 'setup', '--source', 'crates/rabbitden-core/migrations'],
    { cwd, env, stdio: 'inherit' },
  );

  console.log(
    check
      ? 'Checking committed SQLx metadata against the migrated schema.'
      : 'Preparing SQLx metadata from the migrated schema.',
  );
  execFileSync(
    localExecutable,
    [
      'sqlx',
      'prepare',
      '--workspace',
      ...(check ? ['--check'] : []),
      '--',
      '--locked',
      '-p',
      'rabbitden-core',
      '--all-targets',
      '--all-features',
    ],
    { cwd, env, stdio: 'inherit' },
  );

  const offlineEnv: NodeJS.ProcessEnv = { ...env, SQLX_OFFLINE: 'true' };
  delete offlineEnv.DATABASE_URL;
  console.log('Checking the core with offline query resolution enforced.');
  execFileSync(
    cargo,
    ['check', '--locked', '-p', 'rabbitden-core', '--all-targets', '--all-features'],
    { cwd, env: offlineEnv, stdio: 'inherit' },
  );
  console.log(
    check
      ? 'SQLx schema and offline metadata checks passed.'
      : 'SQLx metadata prepared and offline compilation passed. Commit the .sqlx directory with query or migration changes.',
  );
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
