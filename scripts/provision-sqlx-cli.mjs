import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const cwd = fileURLToPath(new URL("../", import.meta.url));
const toolDirectory = join(cwd, "tooling", "sqlx-cli");
const installRoot = join(cwd, "target", "sqlx-cli");
let temporaryDirectory;

function verifyDigest(bytes, expected, label) {
  if (!/^[a-f0-9]{64}$/.test(expected ?? "") || createHash("sha256").update(bytes).digest("hex") !== expected) {
    throw new Error(`${label} SHA-256 does not match tooling/sqlx-cli/provisioning.json. Installation stopped.`);
  }
}

function run(command, args) {
  const result = spawnSync(command, args, { cwd, stdio: "inherit", shell: false });
  if (result.error) throw new Error(`${command} could not run: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`${command} failed (${result.status ?? result.signal}).`);
}

try {
  const { values } = parseArgs({ options: { archive: { type: "string" } } });
  const provenance = readFileSync(join(toolDirectory, "provisioning.json"));
  const record = JSON.parse(provenance);
  if (record.package !== "sqlx-cli" || record.source_changes !== false || record.default_features !== false) {
    throw new Error("SQLx provisioning requires unchanged sqlx-cli source with default features disabled.");
  }

  // Verify the reviewed lock before downloading or executing the upstream source.
  const lockfile = readFileSync(join(toolDirectory, record.lockfile));
  verifyDigest(lockfile, record.lockfile_sha256, "Reviewed SQLx tool lock");

  let archive;
  if (values.archive) {
    archive = readFileSync(values.archive);
  } else {
    console.log(`Downloading the official ${record.package} ${record.version} crate.`);
    const response = await fetch(record.source, { signal: AbortSignal.timeout(60_000) });
    if (!response.ok) throw new Error(`SQLx source download failed (HTTP ${response.status}).`);
    archive = new Uint8Array(await response.arrayBuffer());
  }
  verifyDigest(archive, record.sha256, "Official SQLx source archive");

  temporaryDirectory = mkdtempSync(join(tmpdir(), "rabbitden-sqlx-cli-"));
  const archivePath = join(temporaryDirectory, "source.crate");
  writeFileSync(archivePath, archive);
  run("tar", ["-xzf", archivePath, "-C", temporaryDirectory]);
  const sourceDirectory = join(temporaryDirectory, `${record.package}-${record.version}`);
  writeFileSync(join(sourceDirectory, "Cargo.lock"), lockfile);

  console.log(`Installing SQLx CLI ${record.version} with the reviewed tool lock into ${installRoot}.`);
  run("cargo", [
    "install", "--path", sourceDirectory, "--root", installRoot,
    "--locked", "--no-default-features", "--features", record.features.join(","), "--force",
  ]);
  run(join(installRoot, "bin", `cargo-sqlx${process.platform === "win32" ? ".exe" : ""}`), ["sqlx", "--version"]);
  writeFileSync(join(installRoot, "provisioning.json"), provenance);
  console.log("SQLx CLI provisioned. Run npm run db:check; no PATH changes are needed.");
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
