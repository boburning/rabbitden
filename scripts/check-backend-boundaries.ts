import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const portablePackages = ['rabbitden-core', 'raden-cli'] as const;

export function checkBackendBoundaries(cwd: string): void {
  // This checks ordinary portable builds. Dev dependencies and opt-in bindings
  // belong to separate tests/exporters, while every platform's build graph is
  // inspected even when this command runs on only one host.
  const tree = execFileSync(
    'cargo',
    [
      'tree',
      '--locked',
      '--edges',
      'normal,build',
      '--target',
      'all',
      ...portablePackages.flatMap((name) => ['--package', name]),
      '--prefix',
      'none',
      '--format',
      '{p}',
      '--color',
      'never',
    ],
    { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] },
  );
  const packages = new Set<string>();
  for (const line of tree.split(/\r?\n/).filter(Boolean)) {
    const name = /^([A-Za-z0-9_-]+) v\S+(?: .*)?$/.exec(line)?.[1];
    if (!name) throw new Error(`Unexpected cargo tree package line: ${line}`);
    packages.add(name);
  }
  for (const name of portablePackages) {
    if (!packages.has(name)) throw new Error(`Cargo tree did not include ${name}.`);
  }
  const prohibited = [...packages].filter((name) => /^(?:tauri|specta)(?:-|$)/.test(name)).sort();
  if (prohibited.length) {
    throw new Error(
      `Core/CLI normal or build dependencies include Tauri/Specta packages: ${prohibited.join(', ')}. Keep native and binding generation dependencies outside ordinary portable builds.`,
    );
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    checkBackendBoundaries(fileURLToPath(new URL('../', import.meta.url)));
    console.log(
      'Core/CLI default-feature normal/build dependencies exclude Tauri and Specta on all targets.',
    );
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
