import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import {
  readSqlxTool,
  verifySqlxDigest,
  verifySqlxExecutable,
  verifySqlxInstallation,
} from './sqlx-tool.ts';

const cwd = fileURLToPath(new URL('../', import.meta.url));
let temporaryDirectory: string | undefined;

function run(command: string, args: string[]) {
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', shell: false });
  if (result.error) throw new Error(`${command} could not run: ${result.error.message}`);
  if (result.status !== 0)
    throw new Error(`${command} failed (${result.status ?? result.signal}).`);
}

async function provision() {
  const { values } = parseArgs({ options: { archive: { type: 'string' } } });
  // Validate tracked provenance, lock and application version even on a cache hit.
  const tool = readSqlxTool(cwd);
  const { record, lockfile, installRoot } = tool;

  let archive: Uint8Array | undefined;
  if (values.archive) {
    archive = readFileSync(values.archive);
    // An explicit archive must be verified even when the installed tool is reusable.
    verifySqlxDigest(archive, record.sha256, 'Official SQLx source archive');
  }
  try {
    verifySqlxInstallation(tool);
    console.log(`Reusing verified SQLx CLI ${record.version} from ${installRoot}.`);
    return;
  } catch (error) {
    console.log(
      `${error instanceof Error ? error.message : String(error)} Reprovisioning the reviewed tool.`,
    );
  }

  if (!archive) {
    console.log(`Downloading the official ${record.package} ${record.version} crate.`);
    const response = await fetch(record.source, { signal: AbortSignal.timeout(60_000) });
    if (!response.ok) throw new Error(`SQLx source download failed (HTTP ${response.status}).`);
    archive = new Uint8Array(await response.arrayBuffer());
  }
  verifySqlxDigest(archive, record.sha256, 'Official SQLx source archive');

  temporaryDirectory = mkdtempSync(join(tmpdir(), 'rabbitden-sqlx-cli-'));
  const archivePath = join(temporaryDirectory, 'source.crate');
  writeFileSync(archivePath, archive);
  run('tar', ['-xzf', archivePath, '-C', temporaryDirectory]);
  const sourceDirectory = join(temporaryDirectory, `${record.package}-${record.version}`);
  writeFileSync(join(sourceDirectory, 'Cargo.lock'), lockfile);

  console.log(
    `Installing SQLx CLI ${record.version} with the reviewed tool lock into ${installRoot}.`,
  );
  // A failed/interrupted install must not leave an accepted old receipt behind.
  rmSync(tool.receiptPath, { force: true });
  run(process.env.CARGO || 'cargo', [
    'install',
    '--path',
    sourceDirectory,
    '--root',
    installRoot,
    '--locked',
    '--no-default-features',
    '--features',
    record.features.join(','),
    '--force',
  ]);
  verifySqlxExecutable(tool);
  writeFileSync(tool.receiptPath, tool.provenance);
  console.log('SQLx CLI provisioned. Run vp run db:check; no PATH changes are needed.');
}

try {
  await provision();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
