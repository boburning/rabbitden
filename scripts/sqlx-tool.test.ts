import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash, type BinaryLike } from 'node:crypto';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';

import { readSqlxTool, verifySqlxInstallation } from './sqlx-tool.ts';

const repository = fileURLToPath(new URL('../', import.meta.url));
const version = '0.9.1';
const lockfile = '# Reviewed fixture tool lock\n';
const hash = (bytes: BinaryLike) => createHash('sha256').update(bytes).digest('hex');
// These subprocess fixtures model a CLI executable using a POSIX shebang.
// They run in the portable Linux CI lane; real native execution is separate.
const subprocessOptions = { skip: process.platform === 'win32' };

function executable(path: string, body: string) {
  writeFileSync(path, `#!${process.execPath}\n${body}\n`);
  chmodSync(path, 0o755);
}

function fixture(t: TestContext) {
  const cwd = mkdtempSync(join(tmpdir(), 'rabbitden-sqlx-test-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const toolDirectory = join(cwd, 'tooling', 'sqlx-cli');
  const installRoot = join(cwd, 'target', 'sqlx-cli');
  for (const directory of [toolDirectory, join(installRoot, 'bin'), join(cwd, 'scripts')])
    mkdirSync(directory, { recursive: true });
  // The copied TypeScript keeps its explicit ESM package context, while the
  // extensionless fixture executables outside scripts/ remain CommonJS.
  writeFileSync(join(cwd, 'scripts', 'package.json'), '{"type":"module"}\n');
  for (const script of ['provision-sqlx-cli.ts', 'sqlx-tool.ts']) {
    copyFileSync(join(repository, 'scripts', script), join(cwd, 'scripts', script));
  }
  writeFileSync(join(cwd, 'Cargo.lock'), `[[package]]\nname = "sqlx"\nversion = "${version}"\n`);
  writeFileSync(join(toolDirectory, 'Cargo.lock'), lockfile);

  const sourceRoot = join(cwd, 'source');
  const packageName = `sqlx-cli-${version}`;
  const sourcePackage = join(sourceRoot, packageName);
  mkdirSync(sourcePackage, { recursive: true });
  writeFileSync(join(sourcePackage, 'source-marker'), 'unchanged published source\n');
  writeFileSync(join(sourcePackage, 'Cargo.lock'), 'upstream lock replaced by reviewed lock\n');
  const archive = join(cwd, 'source.crate');
  const tar = spawnSync('tar', ['-czf', archive, '-C', sourceRoot, packageName], {
    encoding: 'utf8',
  });
  assert.equal(tar.status, 0, tar.stderr || tar.error?.message);
  const record = {
    package: 'sqlx-cli',
    version,
    source: 'https://unused.invalid/sqlx.crate',
    sha256: hash(readFileSync(archive)),
    features: ['sqlite'],
    source_changes: false,
    default_features: false,
    lockfile: 'Cargo.lock',
    lockfile_sha256: hash(lockfile),
  };
  const provenance = JSON.stringify(record);
  writeFileSync(join(toolDirectory, 'provisioning.json'), provenance);
  writeFileSync(join(installRoot, 'provisioning.json'), provenance);
  const localExecutable = join(installRoot, 'bin', 'cargo-sqlx');
  executable(localExecutable, `console.log("sqlx-cli-sqlx ${version}");`);

  const cargo = join(cwd, 'fixture-cargo');
  const invocations = join(cwd, 'cargo-invocations');
  executable(
    cargo,
    `
const fs = require("node:fs");
const path = require("node:path");
const args = process.argv.slice(2);
fs.appendFileSync(${JSON.stringify(invocations)}, JSON.stringify(args) + "\\n");
const source = args[args.indexOf("--path") + 1];
const root = args[args.indexOf("--root") + 1];
if (args[0] !== "install" || !args.includes("--locked") || !args.includes("--no-default-features") || args[args.indexOf("--features") + 1] !== "sqlite") process.exit(20);
if (fs.readFileSync(path.join(source, "Cargo.lock"), "utf8") !== ${JSON.stringify(lockfile)}) process.exit(21);
if (fs.readFileSync(path.join(source, "source-marker"), "utf8") !== "unchanged published source\\n") process.exit(22);
fs.mkdirSync(path.join(root, "bin"), { recursive: true });
fs.writeFileSync(path.join(root, "bin", "cargo-sqlx"), ${JSON.stringify(`#!${process.execPath}\nconsole.log("sqlx-cli-sqlx ${version}");\n`)});
fs.chmodSync(path.join(root, "bin", "cargo-sqlx"), 0o755);
`,
  );
  return { cwd, archive, cargo, invocations, localExecutable, tool: readSqlxTool(cwd) };
}

type Fixture = ReturnType<typeof fixture>;

function provision(f: Fixture, args: string[] = []) {
  return spawnSync(process.execPath, [join(f.cwd, 'scripts', 'provision-sqlx-cli.ts'), ...args], {
    cwd: f.cwd,
    encoding: 'utf8',
    timeout: 15_000,
    env: { ...process.env, CARGO: f.cargo },
  });
}

void test(
  'a validated local installation is reused without downloading or invoking Cargo',
  subprocessOptions,
  (t) => {
    const f = fixture(t);
    const result = provision(f);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /Reusing verified SQLx CLI/);
    assert.equal(existsSync(f.invocations), false);
    verifySqlxInstallation(f.tool);
  },
);

void test(
  'explicit archive verification is not bypassed by a valid local installation',
  subprocessOptions,
  (t) => {
    const f = fixture(t);
    writeFileSync(f.archive, 'corrupted archive');
    const result = provision(f, ['--archive', f.archive]);
    assert.equal(result.status, 1);
    assert.match(result.stderr, /Official SQLx source archive SHA-256/);
    assert.equal(existsSync(f.invocations), false);
  },
);

void test(
  'malformed provisioning metadata is rejected before reusing or rebuilding the tool',
  subprocessOptions,
  (t) => {
    const f = fixture(t);
    const invalidRecords: unknown[] = [
      null,
      { ...f.tool.record, version: 9 },
      { ...f.tool.record, features: ['sqlite', null] },
    ];
    for (const record of invalidRecords) {
      writeFileSync(
        join(f.cwd, 'tooling', 'sqlx-cli', 'provisioning.json'),
        JSON.stringify(record),
      );
      const result = provision(f);
      assert.equal(result.status, 1);
      assert.match(result.stderr, /SQLx provisioning requires/);
      assert.equal(existsSync(f.invocations), false);
    }
  },
);

void test(
  'tracked input drift is rejected before reusing or rebuilding the tool',
  subprocessOptions,
  async (t) => {
    for (const input of ['reviewed lock', 'application version']) {
      await t.test(input, (t) => {
        const f = fixture(t);
        if (input === 'reviewed lock')
          writeFileSync(join(f.cwd, 'tooling', 'sqlx-cli', 'Cargo.lock'), 'tampered lock');
        else
          writeFileSync(
            join(f.cwd, 'Cargo.lock'),
            '[[package]]\nname = "sqlx"\nversion = "0.0.0"\n',
          );
        const result = provision(f, ['--archive', f.archive]);
        assert.equal(result.status, 1);
        assert.match(
          result.stderr,
          input === 'reviewed lock' ? /Reviewed SQLx tool lock SHA-256/ : /same SQLx version/,
        );
        assert.equal(existsSync(f.invocations), false);
      });
    }
  },
);

void test(
  'missing, stale and broken installations rebuild from verified unchanged source',
  subprocessOptions,
  async (t) => {
    const failures: Record<string, (fixture: Fixture) => void> = {
      'missing receipt': (f) => rmSync(f.tool.receiptPath),
      'stale receipt': (f) => writeFileSync(f.tool.receiptPath, 'stale provenance'),
      'missing executable': (f) => rmSync(f.localExecutable),
      'wrong version': (f) => executable(f.localExecutable, 'console.log("sqlx-cli-sqlx 0.0.0");'),
      'failed version command': (f) =>
        executable(f.localExecutable, `console.log("sqlx-cli-sqlx ${version}"); process.exit(1);`),
      'unexecutable file': (f) => chmodSync(f.localExecutable, 0o644),
    };
    for (const [name, breakInstallation] of Object.entries(failures)) {
      await t.test(name, (t) => {
        const f = fixture(t);
        breakInstallation(f);
        assert.throws(() => verifySqlxInstallation(f.tool));
        const result = provision(f, ['--archive', f.archive]);
        assert.equal(result.status, 0, result.stderr);
        assert.match(result.stdout, /SQLx CLI provisioned/);
        assert.equal(readFileSync(f.invocations, 'utf8').trim().split('\n').length, 1);
        verifySqlxInstallation(f.tool);
      });
    }
  },
);

void test('a failed installation leaves no reusable receipt', subprocessOptions, async (t) => {
  const failures: Record<
    string,
    { breakInstallation: (fixture: Fixture) => void; diagnostic: RegExp }
  > = {
    'nonzero exit': {
      breakInstallation: (f) => executable(f.cargo, 'process.exit(7);'),
      diagnostic: /status: 7/,
    },
    'missing executable': {
      breakInstallation: (f) => rmSync(f.cargo),
      diagnostic: /ENOENT/,
    },
    'terminated process': {
      breakInstallation: (f) => executable(f.cargo, 'process.kill(process.pid, "SIGTERM");'),
      diagnostic: /signal: 'SIGTERM'/,
    },
  };
  for (const [name, { breakInstallation, diagnostic }] of Object.entries(failures)) {
    await t.test(name, (t) => {
      const f = fixture(t);
      executable(f.localExecutable, 'process.exit(1);');
      breakInstallation(f);
      const result = provision(f, ['--archive', f.archive]);
      assert.equal(result.status, 1);
      assert.match(result.stderr, diagnostic);
      assert.equal(existsSync(f.tool.receiptPath), false);
    });
  }
});

void test('successful Cargo exit cannot bless an incorrect CLI version', subprocessOptions, (t) => {
  const f = fixture(t);
  executable(f.localExecutable, 'console.log("sqlx-cli-sqlx 0.0.0");');
  executable(f.cargo, 'process.exit(0);');
  const result = provision(f, ['--archive', f.archive]);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /must report version/);
  assert.equal(existsSync(f.tool.receiptPath), false);
});
