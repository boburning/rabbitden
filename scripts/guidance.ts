import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const manifestUrl = new URL(import.meta.resolve('modern-web-guidance/package.json'));
const manifest: unknown = JSON.parse(readFileSync(manifestUrl, 'utf8'));
if (
  typeof manifest !== 'object' ||
  manifest === null ||
  !('bin' in manifest) ||
  typeof manifest.bin !== 'object' ||
  manifest.bin === null ||
  !('modern-web-guidance' in manifest.bin) ||
  typeof manifest.bin['modern-web-guidance'] !== 'string'
) {
  throw new Error('The installed Modern Web Guidance package must declare its CLI executable.');
}
const executable = fileURLToPath(new URL(manifest.bin['modern-web-guidance'], manifestUrl));

// Resolve the installed package's declared CLI; never download or use a global copy.
// The repository's privacy policy takes precedence over inherited tool settings.
const result = spawnSync(process.execPath, [executable, ...process.argv.slice(2)], {
  env: { ...process.env, DISABLE_TELEMETRY: '1' },
  stdio: 'inherit',
  shell: false,
});

if (result.error) {
  console.error(`Modern Web Guidance could not run: ${result.error.message}`);
  process.exitCode = 1;
} else if (result.signal) {
  process.kill(process.pid, result.signal);
} else {
  process.exitCode = result.status ?? 1;
}
