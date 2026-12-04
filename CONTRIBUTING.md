# Contributing to RAbbitDen

RAbbitDen is a local-first RetroAchievements launcher and creator toolkit. Its CLI is RADen, invoked as `raden`. The project currently contains a preparatory local inventory foundation; it does not yet provide a complete RA identification, emulator, patching, or achievement-sync workflow.

## Find and define work

Use [Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) for the live backlog. Check for an existing issue before filing another one. Keep reusable adapter or capability work together; the [93-entry scope inventory](docs/PRODUCT-SCOPE.md) provides traceability without requiring a ticket for every game or scope row.

An implementation issue should state the user outcome, affected scope IDs and workflow clauses, dependencies, acceptance criteria, and the evidence needed to close it. Preserve conditional requirements as conditional. Raise a material architecture change in its issue and update the relevant decision record; ordinary reversible implementation choices do not require repeated approval.

## Work through delivery

The shared workflow is **Backlog → Ready → In progress → Review → Verification → Done**.

1. Take a Ready issue whose dependencies are satisfied, and mark it In progress when work starts.
2. Read [AGENTS.md](AGENTS.md), the [domain glossary](GLOSSARY.md), the [documentation index](docs/README.md), and the contracts relevant to that issue. Use official RetroAchievements terms where they apply. Agents and human contributors use the same requirements and commands.
3. Work on a focused branch. Keep domain behavior in the Rust core, the native shell thin, and the GUI/CLI on shared contracts.
4. Open a PR linked to the issue. Describe the problem, changed behavior, verification, and remaining limits. Consequential changes need independent review of the affected state, failure, and recovery boundaries. For substantive PRs authored or materially modified by an agent, use a fresh, non-writing reviewer subagent at **high reasoning effort** under the [independent agent review contract](docs/DEVELOPMENT.md#independent-agent-review). Record the reviewer/model, requested effort, reviewed commit and outcome in the PR. Repair confirmed defects and reassess affected changes, then keep the final head unchanged while CI finishes. Only clearly inert prose corrections and mechanical formatting qualify for the documented exception; routine repairs do not need another owner approval stage.
5. Merge through the normal protected PR route after review and the `Required` CI result pass for that head. Refresh against `main` for conflicts or relevant interactions, not merely because an unrelated change merged. Move to Verification while any issue acceptance remains outstanding; attach the actual evidence and retain unresolved platform or recovery gaps. A merge alone is not completion.
6. Close the issue and mark Done only when its acceptance criteria are met. Use `Refs #…` while follow-up verification remains; use an automatic closing keyword only when closure is justified by the same change.

Before moving to another task, follow the [continuous runner lifecycle](docs/DEVELOPMENT.md#continuous-runner-lifecycle). Confirm the merged candidate, preserve evidence and valuable local files, stop owned processes, and remove only disposable task resources. A cleanup failure remains a separate follow-up and does not change the PR's merge result or satisfy unfinished feature acceptance. The same procedure covers startup after an interrupted run.

Do not maintain a second active backlog in Markdown. Keep durable product decisions, architectural contracts, and contributor commands in the repository, with dated verification where useful. Preserve historical reports instead of editing them to imply that a later check ran.

## Set up and verify

Install the [Vite+ CLI](https://viteplus.dev/guide#install-vp-globally) and Rust through [rustup](https://rustup.rs/). Use the versions pinned in `.node-version`, `rust-toolchain.toml`, and the root `packageManager` declaration. Vite+ selects the pinned Node and pnpm versions. [Development setup](docs/DEVELOPMENT.md) covers the SQLx tool, native prerequisites, and each supported command.

```sh
vp install --frozen-lockfile
vp run db:provision
vp run dev
```

Use focused local checks for feedback. `vp run check` is the complete portable task graph and needs the [separate native-smoke installation](docs/DEVELOPMENT.md#typescript-for-repository-tooling) for strict tooling types. Running it locally is not a prerequisite for obtaining the same evidence from hosted CI. Bare `vp check` runs Vite+'s format/lint/type checks. The [CI selection and verification contract](docs/DEVELOPMENT.md#github-actions-checks) defines which checks a change requires. Known inert documentation changes can use `vp run check:docs` without rerunning application suites; shared, executable or unknown inputs retain broader checks.

Run relevant [native, Storybook browser, and dependency checks](docs/DEVELOPMENT.md) for the behavior being changed. A static Storybook build does not execute its browser stories; MockRuntime IPC does not exercise a real WebView or folder picker. The explicit native matrix provides compilation, binding and MockRuntime coverage on its named desktop targets. Real windows, devices, emulator handoff, installation and recovery remain feature/release acceptance, with evidence attached to their existing issues. Keep that unfinished acceptance visible without blocking unrelated merges.

Follow the [testing standard](docs/DEVELOPMENT.md#testing-standard). Add tests for meaningful behavior and failure boundaries at the smallest scope that can establish them. Preserve exact safety contracts, independent expected results, and useful native evidence. Consolidate overlapping scenarios and remove incidental assumptions or tests of upstream defaults. A new test, coverage target, or platform combination needs a concrete purpose beyond increasing the test count.

When reviewing a test, identify the contract and one unrelated change the test should tolerate. Scope a control, row, or count to its named target. Use real key input for keyboard reachability. For asynchronous work, use one deadline to observe the required state and fail immediately on terminal errors. Keep exact values, ordering, and quiet periods wherever the contract requires them.

Frontend work follows [Modern Web Guidance and Impeccable](docs/FRONTEND-GUIDANCE.md), the accepted component owners, and the actual native-engine qualification rules. Consult version-matched primary documentation when behavior or dependencies change.

Use [Writing for RAbbitDen](docs/WRITING-GUIDANCE.md) for interface text, CLI help, and maintained documentation. Apply the pinned STE80 Humanizer reference with the surrounding workflow in view. Preserve product terms, factual limits, commands, machine-readable contracts, and historical evidence. Update existing text assertions when needed; a wording change alone does not need a new test harness.

## Data and integration boundaries

Preserve source games and saves. Use first-party synthetic or appropriately licensed fixtures; do not commit ROMs, BIOS files, downloaded game art, credentials, personal libraries, or private conversation exports. Redact diagnostic attachments before posting them. A generic fingerprint does not prove RetroAchievements compatibility, and local progress does not prove server-confirmed credit.

No telemetry, in-app AI, mandatory hosted backend, or additional service spending is authorized. Repository setup does not activate a bot or authorize a paid runner. See [SECURITY.md](SECURITY.md) for sensitive reports.

## License and contributions

RAbbitDen uses **GPL-3.0-or-later**, as explicitly approved by the owner on 2026-12-02. By submitting a contribution for inclusion, you agree to provide it under the same project license and confirm that you have the necessary rights to contribute it. See [LICENSE](LICENSE) and the [license decision](docs/architecture/decisions/0006-project-license.md). Keep existing third-party license notices and provenance, and identify any additional third-party material in the PR. This does not waive the separate packaging, dependency, signing, or platform qualifications required for release.
