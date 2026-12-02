import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const cwd = fileURLToPath(new URL("../", import.meta.url));
const npmCli = process.env.npm_execpath;
if (!npmCli) {
  console.error("Run this entry point with npm run check:architecture.");
  process.exit(1);
}

// Use the locked local development dependency. This command never installs it
// or enables Fallow telemetry, hooks, production coverage, or cloud analysis.
const result = spawnSync(process.execPath, [
  npmCli, "exec", "--offline", "--no", "--", "fallow", "dead-code",
  "--boundary-violations", "--circular-deps", "--format", "json", "--quiet", "--explain",
], { cwd, encoding: "utf8", shell: false, maxBuffer: 10 * 1024 * 1024 });

if (result.error || result.status === null || result.status > 1) {
  console.error(result.error?.message ?? result.stderr ?? "Fallow could not run.");
  process.exit(1);
}

let report;
try {
  report = JSON.parse(result.stdout);
} catch {
  console.error("Fallow did not return its expected JSON report.");
  console.error(result.stderr);
  process.exit(1);
}
if (report.error || report.kind !== "dead-code") {
  console.error("Fallow analysis was incomplete or returned an unexpected report.");
  console.error(report.message ?? report.kind);
  process.exit(1);
}

const findings = {
  imports: report.boundary_violations ?? [],
  uncoveredFiles: report.boundary_coverage_violations ?? [],
  forbiddenCalls: report.boundary_call_violations ?? [],
  cycles: report.circular_dependencies ?? [],
};
if (Object.values(findings).some(items => items.length) || result.status !== 0) {
  console.error(JSON.stringify({ ...findings, outcome: report.gate_outcomes }, null, 2));
  process.exit(1);
}
console.log("Fallow architecture boundaries and circular-import checks passed.");
