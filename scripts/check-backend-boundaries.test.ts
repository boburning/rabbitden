import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

import { checkBackendBoundaries } from './check-backend-boundaries.ts';

await test('portable boundaries distinguish default, build, platform, dev and optional dependencies', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'rabbitden-backend-boundaries-'));
  const names = [
    'rabbitden-core',
    'raden-cli',
    'tauri',
    'tauri-build',
    'specta',
    'specta-typescript',
  ];
  const coreManifest = `[package]
name = "rabbitden-core"
version = "0.1.0"
edition = "2024"

[features]
default = []
bindings = ["dep:tauri", "dep:specta-typescript"]

[dependencies]
tauri = { path = "../tauri", optional = true }

[build-dependencies]
specta-typescript = { path = "../specta-typescript", optional = true }

[target.'cfg(windows)'.dependencies]
tauri-build = { path = "../tauri-build", optional = true }

[dev-dependencies]
specta = { path = "../specta" }
`;
  try {
    copyFileSync(
      new URL('../rust-toolchain.toml', import.meta.url),
      join(cwd, 'rust-toolchain.toml'),
    );
    // An unrelated workspace default also proves the check selects core/CLI
    // explicitly instead of inheriting the workspace's default members.
    writeFileSync(
      join(cwd, 'Cargo.toml'),
      `[workspace]\nmembers = ${JSON.stringify(names)}\ndefault-members = ["tauri"]\nresolver = "3"\n`,
    );
    for (const name of names) {
      mkdirSync(join(cwd, name, 'src'), { recursive: true });
      writeFileSync(join(cwd, name, 'src/lib.rs'), 'pub fn fixture() {}\n');
      writeFileSync(
        join(cwd, name, 'Cargo.toml'),
        `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2024"\n`,
      );
    }
    const manifestPath = join(cwd, 'rabbitden-core/Cargo.toml');
    writeFileSync(manifestPath, coreManifest);
    writeFileSync(
      join(cwd, 'raden-cli/Cargo.toml'),
      '[package]\nname = "raden-cli"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\nrabbitden-core = { path = "../rabbitden-core" }\n',
    );
    execFileSync('cargo', ['generate-lockfile', '--offline'], { cwd, stdio: 'pipe' });

    // Dev-only Specta and opt-in normal/build bindings must remain permitted.
    assert.doesNotThrow(() => checkBackendBoundaries(cwd));
    for (const name of ['tauri', 'specta-typescript', 'tauri-build']) {
      writeFileSync(
        manifestPath,
        coreManifest.replace('default = []', `default = ["dep:${name}"]`),
      );
      assert.throws(
        () => checkBackendBoundaries(cwd),
        new RegExp(`Tauri/Specta packages: ${name}\\.`),
      );
    }
    writeFileSync(manifestPath, coreManifest);
    assert.doesNotThrow(() => checkBackendBoundaries(cwd));
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
});
