import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { requiredFailures, selectChecks } from "./ci.mjs";

const all = { core: true, frontend: true, native: true };

test("inert docs skip app jobs, while code, contracts and unknown inputs select their consumers", () => {
  assert.deepEqual(selectChecks(["README.md", "docs/verification/evidence.json"]), { core: false, frontend: false, native: false });
  assert.deepEqual(selectChecks(["apps/desktop/src/App.tsx"]), { core: false, frontend: true, native: false });
  assert.deepEqual(selectChecks(["apps/desktop/src/help.md"]), { core: false, frontend: true, native: false });
  assert.deepEqual(selectChecks(["crates/raden-cli/src/main.rs"]), { core: true, frontend: false, native: false });
  for (const path of ["crates/rabbitden-core/src/model.rs", "crates/rabbitden-core/fixtures/query.md", "packages/contracts/src/native.ts", "apps/desktop/src-tauri/src/lib.rs", "apps/desktop/package.json", "Cargo.lock", "package-lock.json", ".github/workflows/ci.yml", "new-component/input.json", "docs/new-generator.mjs", "unknown.md"]) {
    assert.deepEqual(selectChecks([path]), all, path);
  }
});

test("renaming executable input to documentation cannot hide the removed code", () => {
  assert.deepEqual(selectChecks(["apps/desktop/src/App.tsx", "docs/old-App.md"]), { core: false, frontend: true, native: false });
});

function needs(selection = { core: "true", frontend: "true", native: "true" }) {
  return {
    select: { result: "success", outputs: selection },
    core: { result: selection.core === "true" ? "success" : "skipped" },
    frontend: { result: selection.frontend === "true" ? "success" : "skipped" },
    native: { result: selection.native === "true" ? "success" : "skipped" },
  };
}

test("aggregate accepts success and only intentional skips", () => {
  assert.deepEqual(requiredFailures(needs()), []);
  assert.deepEqual(requiredFailures(needs({ core: "false", frontend: "false", native: "false" })), []);
  for (const result of ["failure", "cancelled", "skipped", undefined]) {
    const input = needs();
    input.core.result = result;
    assert.equal(requiredFailures(input).length, 1, result);
  }
  for (const result of ["failure", "cancelled", "skipped", undefined]) {
    const input = needs();
    input.select.result = result;
    assert.equal(requiredFailures(input).length, 1, result);
  }
});

test("aggregate rejects missing selection/results and failed work even when unselected", () => {
  const input = needs({ core: "false", frontend: "false", native: "false" });
  input.core.result = "failure";
  delete input.select.outputs.frontend;
  delete input.native;
  assert.equal(requiredFailures(input).length, 3);
});

test("CLI fails closed for bad aggregate inputs", () => {
  const script = fileURLToPath(new URL("ci.mjs", import.meta.url));
  for (const value of ["null", "{", JSON.stringify(needs({ core: "true" }))]) {
    const result = spawnSync(process.execPath, [script, "required"], { env: { ...process.env, CI_NEEDS: value, GITHUB_STEP_SUMMARY: "" }, encoding: "utf8" });
    assert.equal(result.status, 1);
  }
});

test("real Git merge selection includes deletion/rename and fails open to full work without a merge parent", () => {
  const cwd = mkdtempSync(join(tmpdir(), "rabbitden-ci-"));
  const git = (...args) => execFileSync("git", args, { cwd, stdio: "pipe" });
  const script = fileURLToPath(new URL("ci.mjs", import.meta.url));
  const output = join(cwd, "output");
  const run = () => {
    writeFileSync(output, "");
    execFileSync(process.execPath, [script, "select"], { cwd, env: { ...process.env, GITHUB_EVENT_NAME: "pull_request", GITHUB_OUTPUT: output, GITHUB_STEP_SUMMARY: "" } });
    return readFileSync(output, "utf8");
  };
  try {
    git("init", "-b", "main");
    git("config", "user.name", "CI fixture");
    git("config", "user.email", "ci-fixture@example.invalid");
    writeFileSync(join(cwd, "script.mjs"), "console.log('fixture');\n");
    git("add", "script.mjs"); git("commit", "-m", "base");
    assert.equal(run(), "core=true\nfrontend=true\nnative=true\n");
    git("switch", "-c", "docs");
    writeFileSync(join(cwd, "README.md"), "Docs fixture\n");
    git("add", "README.md"); git("commit", "-m", "docs");
    git("switch", "main"); git("merge", "--no-ff", "docs", "-m", "test docs merge");
    assert.equal(run(), "core=false\nfrontend=false\nnative=false\n");
    git("switch", "-c", "rename");
    git("mv", "script.mjs", "script.md"); git("commit", "-m", "rename code");
    git("switch", "main"); git("merge", "--no-ff", "rename", "-m", "test rename merge");
    assert.equal(run(), "core=true\nfrontend=true\nnative=true\n");
  } finally {
    rmSync(cwd, { recursive: true, force: true });
  }
});
