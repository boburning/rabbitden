import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";

const cwd = fileURLToPath(new URL("../", import.meta.url));
const args = process.argv.slice(2);
if (args.length > 1 || (args.length === 1 && !["prepare", "check", "--check"].includes(args[0]))) {
  console.error("Usage: node scripts/sqlx.mjs [prepare | --check]");
  process.exit(2);
}
const check = args[0] === "check" || args[0] === "--check";
let temporaryDirectory;

function run(commandArgs, env) {
  const result = spawnSync("cargo", commandArgs, { cwd, env, stdio: "inherit", shell: false });
  if (result.error) throw new Error(`Cargo could not run: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`cargo ${commandArgs.join(" ")} failed (${result.status ?? result.signal}).`);
}

try {
  const lockfile = readFileSync(join(cwd, "Cargo.lock"), "utf8").replaceAll("\r\n", "\n");
  const sqlxPackage = lockfile.split("[[package]]").find(entry => /^name = "sqlx"$/m.test(entry));
  const version = sqlxPackage?.match(/^version = "([^"]+)"$/m)?.[1];
  if (!version) throw new Error("Cargo.lock must contain the selected SQLx version.");
  const installed = spawnSync("cargo", ["sqlx", "--version"], { cwd, encoding: "utf8", shell: false });
  if (installed.status !== 0 || installed.stdout.trim().match(/^sqlx-cli(?:-sqlx)?\s+(.+)$/)?.[1] !== version) {
    throw new Error(`SQLx CLI ${version} is required. Use the validated tool lock and provisioning instructions in docs/DEVELOPMENT.md; the upstream CLI release lock may contain older SQLite.`);
  }

  temporaryDirectory = mkdtempSync(join(tmpdir(), "rabbitden-sqlx-"));
  const databasePath = join(temporaryDirectory, "schema.sqlite3");
  // Encode path components, preserving separators on both Windows and Unix.
  const databaseUrl = `sqlite://${databasePath.split(sep).map(encodeURIComponent).join("/")}`;
  const env = { ...process.env, DATABASE_URL: databaseUrl, SQLX_OFFLINE: "false" };
  delete env.SQLX_OFFLINE_DIR;

  console.log("Creating a disposable database from the tracked migrations.");
  run(["sqlx", "database", "create"], env);
  run(["sqlx", "migrate", "run", "--source", "crates/rabbitden-core/migrations"], env);

  console.log(check ? "Checking committed SQLx metadata against the migrated schema." : "Preparing SQLx metadata from the migrated schema.");
  run(["sqlx", "prepare", "--workspace", ...(check ? ["--check"] : []), "--", "--locked", "-p", "rabbitden-core", "--all-targets", "--all-features"], env);

  const offlineEnv = { ...env, SQLX_OFFLINE: "true" };
  delete offlineEnv.DATABASE_URL;
  console.log("Checking the core with offline query resolution enforced.");
  run(["check", "--locked", "-p", "rabbitden-core", "--all-targets", "--all-features"], offlineEnv);
  console.log(check ? "SQLx schema and offline metadata checks passed." : "SQLx metadata prepared and offline compilation passed. Commit the .sqlx directory with query or migration changes.");
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
} finally {
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
