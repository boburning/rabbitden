import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const cwd = fileURLToPath(new URL('../', import.meta.url));
const npmCli = process.env.npm_execpath;
if (!npmCli) {
  console.error('Run this entry point with npm run check.');
  process.exit(1);
}
const checks: readonly (readonly [
  label: string,
  command: string,
  args: readonly string[],
  environment?: Readonly<Record<string, string>>,
])[] = [
  [
    'Repository tooling formatting, typed lint, and types',
    process.execPath,
    [npmCli, 'run', 'check:tooling'],
  ],
  ['Repository tooling behavior', process.execPath, [npmCli, 'run', 'test:tooling']],
  ['Rust formatting', 'cargo', ['fmt', '--all', '--', '--check']],
  ['Core and CLI dependency boundaries', process.execPath, ['scripts/check-backend-boundaries.ts']],
  ['SQLx schema and offline metadata', process.execPath, ['scripts/sqlx.ts', '--check']],
  ['Core and CLI behavior', 'cargo', ['test', '--locked']],
  [
    'Core and CLI lint',
    'cargo',
    ['clippy', '--locked', '--all-targets'],
    { CARGO_BUILD_WARNINGS: 'deny' },
  ],
  [
    'Generated domain contracts',
    'cargo',
    [
      'run',
      '--locked',
      '--quiet',
      '-p',
      'rabbitden-core',
      '--features',
      'bindings',
      '--example',
      'export_contracts',
      '--',
      '--check',
    ],
  ],
  [
    'Frontend formatting, typed lint, and types',
    process.execPath,
    [npmCli, 'run', 'check:frontend'],
  ],
  ['Frontend application contracts', process.execPath, [npmCli, 'run', 'test:frontend']],
  [
    'Unused frontend code and dependency hygiene',
    process.execPath,
    [npmCli, 'run', 'check:unused'],
  ],
  ['Frontend architecture boundaries', process.execPath, [npmCli, 'run', 'check:architecture']],
  ['Frontend production build', process.execPath, [npmCli, 'run', 'build']],
  ['Maintained documentation links', process.execPath, ['scripts/check-docs.ts']],
];
for (const [label, command, args, environment] of checks) {
  process.stdout.write(`\n${label}\n`);
  const result = spawnSync(command, args, {
    cwd,
    stdio: 'inherit',
    shell: false,
    env: { ...process.env, ...environment },
  });
  if (result.error) {
    console.error(`${command} could not run: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
}
console.log('\nAll portable checks passed. Native GUI builds and device runs are separate gates.');
