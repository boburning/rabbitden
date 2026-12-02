import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";

const cwd = fileURLToPath(new URL("../", import.meta.url));
const args = process.argv.slice(2);
if (args.length !== 1 || !["prepare", "--check"].includes(args[0])) {
  console.error("Usage: node scripts/sqlx.mjs <prepare | --check>");
  process.exit(2);
}
const check = args[0] === "--check";
let temporaryDirectory;

function run(command, commandArgs, env) {
  const result = spawnSync(command, commandArgs, { cwd, env, stdio: "inherit", shell: false });
  if (result.error) throw new Error(`${command} could not run: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`${command} ${commandArgs.join(" ")} failed (${result.status ?? result.signal}).`);
}

try {
  // SQLx prepare invokes Cargo through CARGO. Select the local CLI directly:
  // Cargo's external-subcommand lookup can otherwise prefer CARGO_HOME/bin.
  const cargo = process.env.CARGO || "cargo";
  const toolEnvironment = { ...process.env, CARGO: cargo };
  const localToolRoot = join(cwd, "target", "sqlx-cli");
  const localToolBin = join(localToolRoot, "bin");
  const localExecutable = join(localToolBin, `cargo-sqlx${process.platform === "win32" ? ".exe" : ""}`);
  const expected = readFileSync(join(cwd, "tooling", "sqlx-cli", "provisioning.json"), "utf8");
  const provenance = JSON.parse(expected);
  const toolLock = readFileSync(join(cwd, "tooling", "sqlx-cli", provenance.lockfile));
  if (createHash("sha256").update(toolLock).digest("hex") !== provenance.lockfile_sha256) {
    throw new Error("Reviewed SQLx tool lock SHA-256 does not match tooling/sqlx-cli/provisioning.json. Review the lock and provenance together.");
  }
  const receiptPath = join(localToolRoot, "provisioning.json");
  if (!existsSync(localExecutable) || !existsSync(receiptPath) || readFileSync(receiptPath, "utf8") !== expected) {
    throw new Error("The repository SQLx CLI is missing or its provisioning record changed. Run npm run db:provision.");
  }
  const lockfile = readFileSync(join(cwd, "Cargo.lock"), "utf8").replaceAll("\r\n", "\n");
  const sqlxPackage = lockfile.split("[[package]]").find(entry => /^name = "sqlx"$/m.test(entry));
  const version = sqlxPackage?.match(/^version = "([^"]+)"$/m)?.[1];
  if (!version) throw new Error("Cargo.lock must contain the selected SQLx version.");
  const installed = spawnSync(localExecutable, ["sqlx", "--version"], { cwd, env: toolEnvironment, encoding: "utf8", shell: false });
  if (installed.status !== 0 || installed.stdout.trim().match(/^sqlx-cli-sqlx\s+(.+)$/)?.[1] !== version) {
    throw new Error(`SQLx CLI ${version} is required. Run npm run db:provision to install the reviewed tool lock; the upstream CLI release lock may contain older SQLite.`);
  }

  temporaryDirectory = mkdtempSync(join(tmpdir(), "rabbitden-sqlx-"));
  const databasePath = join(temporaryDirectory, "schema.sqlite3");
  // Encode path components, preserving separators on both Windows and Unix.
  const databaseUrl = `sqlite://${databasePath.split(sep).map(encodeURIComponent).join("/")}`;
  const env = { ...toolEnvironment, DATABASE_URL: databaseUrl, SQLX_OFFLINE: "false" };
  delete env.SQLX_OFFLINE_DIR;

  console.log("Creating a disposable database from the tracked migrations.");
  run(localExecutable, ["sqlx", "database", "create"], env);
  run(localExecutable, ["sqlx", "migrate", "run", "--source", "crates/rabbitden-core/migrations"], env);

  console.log(check ? "Checking committed SQLx metadata against the migrated schema." : "Preparing SQLx metadata from the migrated schema.");
  run(localExecutable, ["sqlx", "prepare", "--workspace", ...(check ? ["--check"] : []), "--", "--locked", "-p", "rabbitden-core", "--all-targets", "--all-features"], env);

  const offlineEnv = { ...env, SQLX_OFFLINE: "true" };
  delete offlineEnv.DATABASE_URL;
  console.log("Checking the core with offline query resolution enforced.");
  run(cargo, ["check", "--locked", "-p", "rabbitden-core", "--all-targets", "--all-features"], offlineEnv);
  console.log(check ? "SQLx schema and offline metadata checks passed." : "SQLx metadata prepared and offline compilation passed. Commit the .sqlx directory with query or migration changes.");
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
