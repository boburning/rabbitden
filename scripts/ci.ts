import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const lanes = ['core', 'frontend', 'native', 'tooling'] as const;
type Selection = Record<(typeof lanes)[number], boolean>;
const rustInputs = new Set(['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'deny.toml']);
const toolingScripts = new Set(['scripts/check-docs.ts', 'scripts/ci.ts', 'scripts/ci.test.ts']);
const androidSmokeInputs = new Set([
  'AndroidManifest.xml',
  'InventoryCursorSmoke.kt',
  'StorageSmokeActivity.kt',
  'app-library.sh',
  'app-library-retry.sh',
  'boot.sh',
  'controls.sh',
  'run.sh',
  'build.gradle.kts',
  'settings.gradle.kts',
  'gradle.properties',
  'gradlew',
  'gradlew.bat',
]);
const androidSmokeDirectory = 'tooling/android-storage-smoke/';
const frontendToolingConfig = new Set([
  '.vite-hooks/pre-commit',
  '.vscode/extensions.json',
  '.vscode/settings.json',
]);
const rootDocumentation = new Set([
  'README.md',
  'AGENTS.md',
  'CONTRIBUTING.md',
  'DESIGN.md',
  'GLOSSARY.md',
  'PRODUCT.md',
  'SECURITY.md',
  'LICENSE',
]);

// These are component boundaries, not a per-test dependency graph. Unknown
// inputs run everything; native and generated contracts include their consumers.
const sharedDisplayPathCases = 'crates/rabbitden-core/src/paths/display-cases.json';

export function selectChecks(paths: readonly string[]): Selection {
  const selected: Selection = { core: false, frontend: false, native: false, tooling: false };
  for (const path of paths) {
    if (
      rootDocumentation.has(path) ||
      path === androidSmokeDirectory + 'README.md' ||
      /^docs\/.*\.md$/i.test(path) ||
      /^docs\/(?:verification\/.*|SCOPE-ISSUES)\.json$/.test(path) ||
      path === '.github/PULL_REQUEST_TEMPLATE.md' ||
      /^\.github\/ISSUE_TEMPLATE\/.*\.(?:md|ya?ml)$/.test(path)
    )
      continue;
    if (path.startsWith('packages/contracts/')) {
      // Both exporters verify these files; the frontend and native smoke consume them.
      for (const lane of lanes) selected[lane] = true;
    } else if (
      rustInputs.has(path) ||
      path.startsWith('apps/desktop/src-tauri/') ||
      path.startsWith('crates/rabbitden-core/') ||
      path.startsWith('crates/rabbitden-rcheevos/') ||
      path.startsWith('crates/rabbitden-windows-process/') ||
      path.startsWith('vendor/sevenz-rust2-0.27.0/') ||
      path.startsWith('.sqlx/')
    ) {
      // Rust consumers and both contract drift checks still run. A changed
      // generated TypeScript contract selects its JavaScript consumers above.
      selected.core = true;
      selected.native = true;
      // Repository formatting also consumes manifests, Tauri configuration and
      // fixtures. SQLx metadata and vendored source are explicitly ignored.
      if (
        !path.endsWith('.rs') &&
        path !== 'Cargo.lock' &&
        !path.startsWith('.sqlx/') &&
        !path.startsWith('vendor/')
      )
        selected.tooling = true;
      // The desktop display-path tests read the same shared cases.
      if (path === sharedDisplayPathCases) selected.frontend = true;
    } else if (
      path === 'apps/desktop/package.json' ||
      path === 'pnpm-lock.yaml' ||
      path === 'pnpm-workspace.yaml'
    ) {
      // Hosted Rust checks use Cargo directly, independently of the JS toolchain.
      selected.frontend = true;
      selected.tooling = true;
    } else if (frontendToolingConfig.has(path)) {
      selected.frontend = true;
      selected.tooling = true;
    } else if (path.startsWith('apps/desktop/')) {
      selected.frontend = true;
    } else if (path.startsWith('crates/raden-cli/')) {
      selected.core = true;
    } else if (
      path.startsWith('tooling/sqlx-cli/') ||
      /^scripts\/(?:provision-sqlx-cli|sqlx|sqlx-tool(?:\.test)?)\.ts$/.test(path)
    ) {
      selected.core = true;
      selected.tooling = true;
    } else if (
      toolingScripts.has(path) ||
      path.startsWith('tooling/native-smoke/') ||
      path === '.github/workflows/android-library.yml' ||
      path === '.github/workflows/android-storage-smoke.yml' ||
      (path.startsWith(androidSmokeDirectory) &&
        (androidSmokeInputs.has(path.slice(androidSmokeDirectory.length)) ||
          /^(?:driver|fixture|gradle)\//.test(path.slice(androidSmokeDirectory.length))))
    ) {
      // The separate Android workflows own these harness/build inputs.
      // Keep repository formatting; Android JNI Rust still takes the conservative path.
      selected.tooling = true;
    } else {
      for (const lane of lanes) selected[lane] = true;
    }
  }
  return selected;
}

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : undefined;
}

export function requiredFailures(needs: unknown): string[] {
  const jobs = record(needs);
  const selection = record(jobs?.select);
  const failures: string[] = [];
  const selectionResult = typeof selection?.result === 'string' ? selection.result : 'missing';
  if (selectionResult !== 'success') {
    return [`Selection/documentation checks did not succeed (${selectionResult}).`];
  }
  const outputs = record(selection?.outputs);
  for (const lane of lanes) {
    const expected = outputs?.[lane];
    const job = record(jobs?.[lane]);
    const result = typeof job?.result === 'string' ? job.result : undefined;
    if (expected !== 'true' && expected !== 'false') {
      failures.push(`Missing or invalid selection for ${lane}.`);
    } else if (expected === 'true' && result !== 'success') {
      failures.push(`Required ${lane} checks did not succeed (${result ?? 'missing'}).`);
    } else if (expected === 'false' && result !== 'success' && result !== 'skipped') {
      failures.push(`Unselected ${lane} checks had an unexpected result (${result ?? 'missing'}).`);
    }
  }
  return failures;
}

function summarize(text: string): void {
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n`);
}

function select(): void {
  let selected: Selection = { core: true, frontend: true, native: true, tooling: true };
  let reason = 'Full integration checks for main/manual runs.';
  if (process.env.GITHUB_EVENT_NAME === 'pull_request') {
    // checkout's default PR ref is the test merge. A depth of two includes its
    // first parent (the tested base) and captures the whole PR, without an API
    // pagination/file limit or fetching the repository's entire history.
    const parents = execFileSync('git', ['rev-list', '--parents', '-n', '1', 'HEAD'], {
      encoding: 'utf8',
    })
      .trim()
      .split(/\s+/);
    if (parents.length === 3) {
      try {
        const paths = execFileSync(
          'git',
          ['diff', '--no-renames', '--name-only', '-z', 'HEAD^1', 'HEAD', '--'],
          { encoding: 'utf8' },
        )
          .split('\0')
          .filter(Boolean);
        selected = selectChecks(paths);
        reason = `Selected checks from all ${paths.length} changed paths against the tested merge parent. Renames include both paths.`;
      } catch (error) {
        if (record(error)?.code !== 'ENOBUFS') throw error;
        reason = 'Changed paths exceeded the selector output buffer. Running all checks.';
      }
    } else {
      reason = 'PR checkout is not a two-parent test merge; running all checks conservatively.';
    }
  }
  for (const lane of lanes) {
    if (process.env.GITHUB_OUTPUT)
      appendFileSync(process.env.GITHUB_OUTPUT, `${lane}=${selected[lane]}\n`);
  }
  summarize(
    `## CI selection\n\n${reason}\n\n${lanes.map((lane) => `- ${lane}: ${selected[lane] ? 'required' : 'not affected'}`).join('\n')}`,
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    if (process.argv[2] === 'select') select();
    else if (process.argv[2] === 'required') {
      const failures = requiredFailures(JSON.parse(process.env.CI_NEEDS ?? 'null'));
      summarize(
        failures.length
          ? `## CI failed\n\n${failures.join('\n')}`
          : '## Required CI passed\n\nEvery selected job succeeded. Unaffected jobs were explicitly skipped. Native window/device and release acceptance remain separate.',
      );
      if (failures.length) process.exitCode = 1;
    } else throw new Error('Usage: node scripts/ci.ts <select | required>');
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
