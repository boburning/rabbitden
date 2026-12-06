import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { requiredFailures, selectChecks } from './ci.ts';

const all = { core: true, frontend: true, native: true, tooling: true };
const none = { core: false, frontend: false, native: false, tooling: false };

await test('inert docs skip app jobs, while code, contracts and unknown inputs select their consumers', () => {
  assert.deepEqual(selectChecks(['README.md', 'docs/verification/evidence.json']), none);
  assert.deepEqual(selectChecks(['GLOSSARY.md']), none);
  assert.deepEqual(selectChecks(['GLOSSARY.md', 'crates/rabbitden-core/src/model.rs']), {
    ...none,
    core: true,
    native: true,
  });
  assert.deepEqual(selectChecks(['apps/desktop/src/App.tsx']), { ...none, frontend: true });
  assert.deepEqual(selectChecks(['apps/desktop/src/help.md']), { ...none, frontend: true });
  assert.deepEqual(selectChecks(['crates/raden-cli/src/main.rs']), { ...none, core: true });
  for (const path of [
    'packages/contracts/src/native.ts',
    'packages/contracts/src/index.ts',
    'tsconfig.json',
    '.github/workflows/ci.yml',
    'new-component/input.json',
    'scripts/new-shared-sqlx-helper.ts',
    '.vite-hooks/post-checkout',
    '.vscode/tasks.json',
    'docs/new-generator.ts',
    'unknown.md',
  ]) {
    assert.deepEqual(selectChecks([path]), all, path);
  }
});

await test('Rust changes retain native consumers and contract drift without JavaScript builds', () => {
  for (const path of [
    'crates/rabbitden-core/src/model.rs',
    'crates/rabbitden-rcheevos/src/lib.rs',
    'crates/rabbitden-windows-process/src/lib.rs',
    'apps/desktop/src-tauri/src/lib.rs',
    '.sqlx/query-example.json',
    'vendor/sevenz-rust2-0.27.0/src/reader.rs',
    'Cargo.lock',
  ]) {
    assert.deepEqual(selectChecks([path]), { ...none, core: true, native: true }, path);
  }
  assert.deepEqual(
    selectChecks(['crates/rabbitden-core/src/model.rs', 'packages/contracts/src/index.ts']),
    all,
  );
  for (const path of [
    'Cargo.toml',
    'rust-toolchain.toml',
    'deny.toml',
    'crates/rabbitden-core/Cargo.toml',
    'crates/rabbitden-core/fixtures/query.md',
    'apps/desktop/src-tauri/tauri.conf.json',
    'apps/desktop/src-tauri/capabilities/default.json',
  ]) {
    assert.deepEqual(
      selectChecks([path]),
      { ...none, core: true, native: true, tooling: true },
      path,
    );
  }
});

await test('shared display-path cases select both Rust and desktop checks', () => {
  assert.deepEqual(selectChecks(['crates/rabbitden-core/src/paths/display-cases.json']), {
    ...none,
    core: true,
    frontend: true,
    native: true,
    tooling: true,
  });
});

await test('JavaScript dependency changes select JavaScript consumers', () => {
  for (const path of ['apps/desktop/package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml']) {
    assert.deepEqual(selectChecks([path]), { ...none, frontend: true, tooling: true }, path);
  }
  assert.deepEqual(selectChecks(['pnpm-lock.yaml', 'Cargo.lock']), all);
});

await test('tooling changes receive types and tests without unrelated app suites', () => {
  for (const path of [
    'scripts/check-docs.ts',
    'scripts/ci.ts',
    'scripts/ci.test.ts',
    'tooling/native-smoke/linux.ts',
    'tooling/native-smoke/tsconfig.json',
    'tooling/native-smoke/pnpm-lock.yaml',
    'tooling/native-smoke/pnpm-workspace.yaml',
  ]) {
    assert.deepEqual(selectChecks([path]), { ...none, tooling: true }, path);
  }
  for (const path of [
    '.vite-hooks/pre-commit',
    '.vscode/settings.json',
    '.vscode/extensions.json',
  ]) {
    assert.deepEqual(selectChecks([path]), { ...none, frontend: true, tooling: true }, path);
  }
  for (const path of [
    'scripts/provision-sqlx-cli.ts',
    'scripts/sqlx.ts',
    'scripts/sqlx-tool.ts',
    'scripts/sqlx-tool.test.ts',
    'tooling/sqlx-cli/provisioning.json',
  ]) {
    assert.deepEqual(selectChecks([path]), { ...none, core: true, tooling: true }, path);
  }
  assert.deepEqual(selectChecks(['scripts/check-docs.ts', 'apps/desktop/src/App.tsx']), {
    ...none,
    frontend: true,
    tooling: true,
  });
});

await test('Android harness inputs preserve formatting and leave device checks to their workflows', () => {
  const harness = 'tooling/android-storage-smoke/';
  assert.deepEqual(selectChecks([harness + 'README.md']), none);
  assert.deepEqual(
    selectChecks(
      ['boot.sh', 'controls.sh', 'driver/build.gradle.kts'].map((name) => harness + name),
    ),
    { ...none, tooling: true },
  );
  assert.deepEqual(selectChecks([harness + 'new-shared-config.json']), all);
  assert.deepEqual(selectChecks([harness + 'boot.sh', 'Cargo.lock']), {
    ...none,
    core: true,
    native: true,
    tooling: true,
  });
});

await test('renaming executable input to documentation cannot hide the removed code', () => {
  assert.deepEqual(selectChecks(['apps/desktop/src/App.tsx', 'docs/old-App.md']), {
    ...none,
    frontend: true,
  });
  assert.deepEqual(selectChecks(['scripts/check-docs.ts', 'docs/old-check.md']), {
    ...none,
    tooling: true,
  });
});

function needs(
  selection: Partial<Record<keyof typeof all, string>> = {
    core: 'true',
    frontend: 'true',
    native: 'true',
    tooling: 'true',
  },
) {
  return {
    select: { result: 'success', outputs: selection },
    core: { result: selection.core === 'true' ? 'success' : 'skipped' },
    frontend: { result: selection.frontend === 'true' ? 'success' : 'skipped' },
    native: { result: selection.native === 'true' ? 'success' : 'skipped' },
    tooling: { result: selection.tooling === 'true' ? 'success' : 'skipped' },
  };
}

await test('aggregate accepts success and only intentional skips', () => {
  assert.deepEqual(requiredFailures(needs()), []);
  assert.deepEqual(
    requiredFailures(
      needs({ core: 'false', frontend: 'false', native: 'false', tooling: 'false' }),
    ),
    [],
  );
  for (const lane of ['core', 'frontend', 'native', 'tooling']) {
    for (const result of ['failure', 'cancelled', 'skipped', undefined]) {
      assert.equal(
        requiredFailures({ ...needs(), [lane]: { result } }).length,
        1,
        `${lane}: ${result}`,
      );
    }
  }
  for (const result of ['failure', 'cancelled', 'skipped', undefined]) {
    assert.equal(requiredFailures({ ...needs(), select: { result } }).length, 1, result);
  }
});

await test('aggregate rejects missing selection/results and failed work even when unselected', () => {
  const input = {
    ...needs({ core: 'false', native: 'false', tooling: 'false' }),
    core: { result: 'failure' },
    native: undefined,
  };
  assert.equal(requiredFailures(input).length, 3);
  for (const input of [null, [], 1, { select: { result: 'success', outputs: [] } }]) {
    assert(requiredFailures(input).length > 0);
  }
});

await test('CLI fails closed for bad aggregate inputs', () => {
  const script = fileURLToPath(new URL('ci.ts', import.meta.url));
  for (const value of ['null', '{', JSON.stringify(needs({ core: 'true' }))]) {
    const result = spawnSync(process.execPath, [script, 'required'], {
      env: { ...process.env, CI_NEEDS: value, GITHUB_STEP_SUMMARY: '' },
      encoding: 'utf8',
    });
    assert.equal(result.status, 1);
  }
});

await test('real Git merge selection covers renames and runs all checks when selection is incomplete', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'rabbitden-ci-'));
  const git = (...args: string[]) => execFileSync('git', args, { cwd, stdio: 'pipe' });
  const script = fileURLToPath(new URL('ci.ts', import.meta.url));
  const output = join(cwd, 'output');
  const expectSelection = (expected: typeof all) => {
    writeFileSync(output, '');
    execFileSync(process.execPath, [script, 'select'], {
      cwd,
      env: {
        ...process.env,
        GITHUB_EVENT_NAME: 'pull_request',
        GITHUB_OUTPUT: output,
        GITHUB_STEP_SUMMARY: '',
      },
    });
    assert.deepEqual(
      readFileSync(output, 'utf8')
        .replace(/\r?\n$/, '')
        .split(/\r?\n/)
        .sort(),
      Object.entries(expected)
        .map(([key, selected]) => `${key}=${selected}`)
        .sort(),
    );
  };
  try {
    git('init', '-b', 'main');
    git('config', 'user.name', 'CI fixture');
    git('config', 'user.email', 'ci-fixture@example.invalid');
    writeFileSync(join(cwd, 'script.ts'), "console.log('fixture');\n");
    git('add', 'script.ts');
    git('commit', '-m', 'base');
    expectSelection(all);
    git('switch', '-c', 'docs');
    writeFileSync(join(cwd, 'README.md'), 'Docs fixture\n');
    git('add', 'README.md');
    git('commit', '-m', 'docs');
    git('switch', 'main');
    git('merge', '--no-ff', 'docs', '-m', 'test docs merge');
    expectSelection(none);
    git('switch', '-c', 'rename');
    git('mv', 'script.ts', 'script.md');
    git('commit', '-m', 'rename code');
    git('switch', 'main');
    git('merge', '--no-ff', 'rename', '-m', 'test rename merge');
    expectSelection(all);

    // Build a large docs-only diff without checking thousands of files out.
    const blob = git('hash-object', '-w', 'README.md').toString().trim();
    const entries = Array.from(
      { length: 6_600 },
      (_, index) => `100644 blob ${blob}\t${index}-${'a'.repeat(158)}.md\0`,
    ).join('');
    const docs = execFileSync('git', ['mktree', '-z'], { cwd, input: entries }).toString().trim();
    git('read-tree', '--prefix=docs/', docs);
    const tree = git('write-tree').toString().trim();
    const base = git('rev-parse', 'HEAD').toString().trim();
    const feature = git('commit-tree', tree, '-p', base, '-m', 'large docs change')
      .toString()
      .trim();
    const merge = git('commit-tree', tree, '-p', base, '-p', feature, '-m', 'large docs merge')
      .toString()
      .trim();
    git('update-ref', 'HEAD', merge);
    expectSelection(all);
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
});
