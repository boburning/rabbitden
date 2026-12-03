import { spawnSync } from 'node:child_process';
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

function run(command: string, commandArgs: string[], env: NodeJS.ProcessEnv) {
  const result = spawnSync(command, commandArgs, { cwd, env, stdio: 'inherit', shell: false });
  if (result.error) throw new Error(`${command} could not run: ${result.error.message}`);
  if (result.status !== 0)
    throw new Error(
      `${command} ${commandArgs.join(' ')} failed (${result.status ?? result.signal}).`,
    );
}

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
      `${error instanceof Error ? error.message : String(error)} Run npm run db:provision.`,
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
  run(localExecutable, ['sqlx', 'database', 'create'], env);
  run(
    localExecutable,
    ['sqlx', 'migrate', 'run', '--source', 'crates/rabbitden-core/migrations'],
    env,
  );

  console.log(
    check
      ? 'Checking committed SQLx metadata against the migrated schema.'
      : 'Preparing SQLx metadata from the migrated schema.',
  );
  run(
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
    env,
  );

  const offlineEnv: NodeJS.ProcessEnv = { ...env, SQLX_OFFLINE: 'true' };
  delete offlineEnv.DATABASE_URL;
  console.log('Checking the core with offline query resolution enforced.');
  run(
    cargo,
    ['check', '--locked', '-p', 'rabbitden-core', '--all-targets', '--all-features'],
    offlineEnv,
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
