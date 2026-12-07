# Working on RAbbitDen

RAbbitDen is an independent RetroAchievements launcher and creator toolkit. The CLI is named RADen and the command is `raden`; this is not Portcove.

## Work tracking

The public repository is [boburning/rabbitden](https://github.com/boburning/rabbitden). [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) own the live backlog, priorities, dependencies, and delivery status. Read the relevant issue before starting work, keep it updated with evidence and remaining blockers, and link the implementing PR. Use Backlog → Ready → In progress → Review → Verification → Done; a merge alone does not prove the issue's acceptance criteria.

Keep durable product scope, architecture, contracts, and development commands in the repository. Preserve the 93 scope IDs and relevant WF clauses when grouping work into cohesive delivery issues. Do not create a second active backlog in Markdown or silently drop conditional requirements. Historical verification records remain dated evidence, not current workflow status.

## Start here

Read [GLOSSARY.md](GLOSSARY.md) for shared domain terms. Prefer current official RetroAchievements names for RA concepts. Preserve exact upstream identifiers at integration boundaries. Use RAbbitDen-specific terms only for concepts RA does not define. When a term changes, check its official source and update the glossary with the affected work.

Keep definitions short and consistent. Preserve qualifications when simplifying prose. Decisions, behavior contracts, and delivery status belong in their existing documents.

At the start of a new session, read `docs/README.md`, `docs/DECISIONS.md`, `docs/DEPENDENCIES.md`, `docs/PLANNING-ADHERENCE.md`, and `docs/IMPLEMENTATION-STATUS.md`. For prototype-derived work, also read `docs/PROTOTYPE-ALIGNMENT.md` and its current reference before using the older research archive. The broader continuity check is in `docs/CONVERSATION-AUDIT.md`; read the relevant clauses of `docs/WORKFLOW-CONTRACTS.md` when implementing a mapped feature. For frontend work, also read `docs/FRONTEND-GUIDANCE.md`. Read the relevant feature document rather than the entire research archive. Keep behavior and its documentation in the same change. Record unverified work honestly.

Between tasks in a continuing session, refresh the current issue, source, instructions and affected contracts. Reuse orientation that remains current. Re-read broader guidance when relevant decisions change or prior context is missing.

## Boundaries

- Rust owns domain behavior, persistence, scanning, integration policy, and operations. Tauri is a thin native shell; the CLI calls the same core. React/TypeScript presents contracts and user interactions.
- Keep the core independent of Tauri, React, and operating-system UI APIs. Android uses explicit capability adapters and native storage/background primitives; do not assume desktop process or path access exists there.
- Preserve the selected dependency owners: Vite+ owns frontend tooling; Specta/Tauri Specta generate typed result/error contracts; TanStack Query owns frontend asynchronous state; file-based TanStack Router owns navigation; repository-owned shadcn/Base UI controls own shared interactions. Keep local queries available offline and translate expected command errors in the central client. Normal core/CLI builds must not depend on Tauri or Specta generation tooling.
- Follow the [React and TypeScript correctness conventions](docs/FRONTEND-GUIDANCE.md#react-and-typescript-correctness). Keep browser and Node tooling type scopes distinct, derive view state from its existing owner, clean up external subscriptions, and distinguish failed reads from verified empty data. Use the existing lint/type/boundary checks and focused recovery scenarios; do not add a parallel state owner or an exhaustive verification matrix.
- Follow the [backend correctness conventions](docs/DEVELOPMENT.md#backend-correctness-conventions). Keep one core owner for each operation, typed boundary failures, bounded reads/work queues, and atomic publication. Preserve the original failure if recording or cleanup also fails. Native and CLI adapters must reuse the core. Update generated contracts and SQLx metadata with their owners; verify a meaningful failure/recovery boundary when it changes. Keep lint exceptions narrow and explained, and run the existing dependency-boundary gate.
- Before adding a dependency or custom reusable infrastructure, follow the capability-ownership map in `docs/DEPENDENCIES.md`: inspect the existing owner's installed-version API and relevant release notes, reuse its supported capability, and record a concrete gap when custom code is necessary. Keep copied shadcn source, native adapters and specially provisioned tools in their actual update/verification boundaries.
- Apply Modern Web Guidance through the pinned local search/retrieval commands. Prefer Baseline Widely available features and qualify actual WebKit/WebView2/Android WebView targets. Keep one modal interaction owner; do not add a second focus trap around Base UI. No global skills, automatic skill updater, experimental opt-in, or in-app AI is implied.
- Preserve the user's Impeccable design/review workflow for frontend work, alongside `PRODUCT.md`/`DESIGN.md` and Modern Web Guidance. It is a development aid, not a shipped runtime dependency or authority to replace the accepted component owners. Do not claim a skill review ran unless it did.
- Apply [the writing guidance](docs/WRITING-GUIDANCE.md) to app-authored UI text, RADen help, and maintained documentation. Use the pinned STE80 Humanizer reference in Humanize mode. Keep actions concrete, terms consistent, and status claims within their evidence. Preserve commands, machine-readable values, raw diagnostics, credited text, legal notices, and historical archives. Use editorial judgment; do not add mechanical word limits, runtime AI, or a new style gate.
- Preserve original tool/adoption timing. Missing early Storybook, native automation, Android, event, or workflow evidence remains incomplete acceptance; do not relabel it as an originally deferred feature. Feature-time tools retain their actual documented gates.
- Before Storybook/component work, read the installed-version guidance with `vp -C apps/desktop exec storybook skills component-docs` or `write-stories`/`test-stories`/`setup` as relevant. Reuse existing components and the typed application fixture client; retain this repository's Vite+ test commands and focused-test policy. No global skill or MCP installation is required.
- Complete the relevant dynamic-data and scale gates in `docs/DEPENDENCIES.md` before broad imports or large-library claims. Separate upstream facts, local observations, user choices, and versioned rules; derive support from evidence. Normal browsing uses overview and indexed pages; full snapshots are explicit exports. New derived-state writers must publish a changed inventory revision and invalidate affected reads when implemented. Resumable traversal and measured scale qualification remain separate gates.
- No in-app AI, mandatory hosted backend, telemetry, analytics, or paid services. Agentic development means coding agents working on the repository.
- Never claim that a generic file digest proves RetroAchievements compatibility. Official identification requires the relevant rcheevos algorithm and authoritative matching data. Unknown is a first-class result.
- Separate requested and observed play mode, local and server-confirmed progress, and sample and real data. Casual is the player-facing name for softcore.
- Preserve original games and saves. Patching creates a separate reviewed output with input/output verification; never overwrite originals.
- No passwords or tokens in logs, fixtures, frontend bundles, or documentation. No awards or leaderboard submission without a deliberately implemented protocol integration. [ADR 0007](docs/architecture/decisions/0007-tracked-retroarch-sessions.md) permits only one RetroAchievements `login2` request per setup, which obtains a token. In an explicitly tracked session, the qualified RetroArch build's own RetroAchievements client may submit for the player. Each further emulator needs its own decision. RAbbitDen itself submits nothing.
- Do not embed copyrighted games, BIOS files, downloaded game art, or private user data in fixtures.
- User changes and authorization take precedence. Do not require repeated approvals for routine reversible implementation.

## Execution

Use small cohesive modules and explicit public contracts. Parallelize independent work by file ownership. Follow the [testing standard](docs/DEVELOPMENT.md#testing-standard): each test should add meaningful evidence about behavior or failure beyond existing coverage. Keep strict safety assertions, consolidate duplicate scenarios, and remove incidental coupling instead of mirroring implementation or expanding matrices. Pin dependency resolutions and document supported commands. Public repository creation under `boburning/rabbitden` and the GPL-3.0-or-later project license are authorized. Preserve third-party notices. The owner approved stable identity `io.github.boburning.rabbitden`, preview identity `io.github.boburning.rabbitden.preview`, and isolated channel data/config/cache on 2026-12-02; D23 and ADR 0004 record the contract. Do not ask again for that choice or claim its implementation is complete. Signing custody and distribution qualification remain explicit release work; no additional spending, paid CI, or new recurring service is authorized.

Maintain Node scripts in TypeScript with strict tooling coverage; JavaScript exceptions need a concrete loader/runtime or generated/third-party reason. Use direct Node execution with erasable syntax, explicit relative extensions and type-only imports. Follow [the tooling commands](docs/DEVELOPMENT.md#typescript-for-repository-tooling), preserve runtime input validation, and keep Node tooling types separate from application types. A successful script execution is not a type check.

Before merging a substantive PR authored or materially modified by an agent, obtain review from a fresh, independent, non-writing subagent at **high reasoning effort**. The reviewer must not have helped design or implement the candidate. Follow the [independent agent review contract](docs/DEVELOPMENT.md#independent-agent-review): provide the exact candidate and acceptance criteria, repair confirmed defects, reassess affected changes, and record the reviewer/model, requested effort, reviewed commit and outcome in the PR. Only clearly inert prose corrections and mechanical formatting qualify for the documented exception; normative policy changes require independent review. If the client cannot provide the required delegation/effort, record the blocker and keep the PR unmerged. One continuous implementation owner retains integration and delivery; the reviewer returns its findings and ends.

Follow the [CI and merge contract](docs/DEVELOPMENT.md#github-actions-checks): relevant hosted checks and independent consequential review establish merge readiness; feature/native acceptance and publication have their own evidence. Keep the reviewed head steady during final checks, refresh for conflicts or relevant interactions, and use the exact head when merging. Focused local checks are useful feedback; a duplicate full local suite is not mandatory. Test domain behavior with fixtures and invariants instead of hardcoded live inventory counts or per-game compiled-source changes. The stable `Required` check must reject failed, canceled, missing or unexpectedly skipped work. Do not replace it with a skipped workflow or import a general receipt/approval framework.

Follow the [continuous runner lifecycle](docs/DEVELOPMENT.md#continuous-runner-lifecycle) when starting, completing or resuming a task. Use its [coordination guidance](docs/DEVELOPMENT.md#coordinate-delegated-work) for worker scope, context, waiting and shared validation. Confirm the remote merge before disposing of its branch or worktree. Stop only task-owned processes, preserve valuable ignored/untracked files, and retain reusable tool caches. Report unfinished cleanup separately from merge and feature acceptance. Start the next task from refreshed source and current instructions without disturbing another contributor's checkout.

The owner explicitly requires the cleanest practical starting point and no backward-compatibility burden during this pre-release foundation (2026-12-02). Remove obsolete internal APIs, unused exports, superseded paths and temporary workarounds instead of preserving them for hypothetical consumers. Copied component code remains ours to simplify while retaining upstream licenses/provenance. Do not introduce legacy adapters or migration scaffolding for an unreleased contract. Preserve accepted product requirements and original games/saves; establish supported data/API upgrade contracts when durable external builds actually begin. A lower analysis score alone is not evidence of a better design.

Public source excludes raw private conversation/attachment archives and internal account identifiers. Their accepted requirements and source hashes are retained in `docs/SOURCE-PROVENANCE.md` and the maintained contracts. Do not restore private archives from an earlier local bundle into public Git history.

## Evidence and current scope

F0 names the original local-inventory baseline. Later shared core, RADen and desktop slices have their own evidence and availability. Use the dated source review in `docs/IMPLEMENTATION-STATUS.md`, current code and linked issues before calling a capability implemented or absent. F1 remains an integrated acceptance gate. `docs/PROTOTYPE-ALIGNMENT.md` points to published version 30 and reconciles its player, launch/session, recovery, Creator and documentation refinements with the existing 93 scope IDs and issue owners. Its current reference records the seven remaining comparison gaps and narrow Creator layout defect; publication does not complete those requirements. Prototype samples, screenshots and review verdicts do not establish native or live-service capability.

<!--VITE PLUS START-->

# Using Vite+, the Unified Toolchain for the Web

This project is using Vite+, a unified toolchain built on top of Vite, Rolldown, Vitest, tsdown, Oxlint, Oxfmt, and Vite Task. Vite+ wraps runtime management, package management, and frontend tooling in a single global CLI called `vp`. Vite+ is distinct from Vite, and it invokes Vite through `vp dev` and `vp build`. Run `vp help` to print a list of commands and `vp <command> --help` for information about a specific command.

Docs are local at `node_modules/vite-plus/docs` or online at https://viteplus.dev/guide/.

## Built-in Commands vs Scripts

`vp <name>` runs a built-in command. `vp run <name>` runs a `package.json` script or a `vite.config.ts` task. Scripts cannot overwrite built-ins, so `vp dev` and `vp run dev` may do different things. Check `package.json` and `vite.config.ts` first, and run `vp run <name>` when the project defines a script or task with that name.

## Running Scripts

Run TypeScript and JavaScript files with `vpx <file>`, for example `vpx ./scripts/seed.ts --dry-run`. It handles enums, decorators, JSX, and tsconfig `paths`, so do not add `tsx` or `ts-node` to run scripts. `vpx --watch <file>` reruns the file when a file it uses changes, in place of `tsx watch`. `vp node <file>` runs plain Node.js.

## Tool Versions

Run `vp toolchain` to show versions and relationships in the active Vite+
release. Add a tool name to select part of the graph. For example, run
`vp toolchain vite`. Use `--global` to ignore the local `vite-plus` package. Use
`vp why <package>` to show the package-manager dependency graph.

## Review Checklist

- [ ] Run `vp install` after pulling remote changes and before getting started.
- [ ] Run `vp check` and `vp test` to format, lint, type check and test changes.
- [ ] Check if there are `vite.config.ts` tasks or `package.json` scripts necessary for validation, run via `vp run <script>`.
- [ ] If setup, runtime, or package-manager behavior looks wrong, run `vp env doctor` and include its output when asking for help.

<!--VITE PLUS END-->

## RAbbitDen workflow within Vite+

Use the named repository tasks described above: `vp run check` is the portable aggregate; `vp run check:frontend`, `vp run test:frontend`, and `vp run test:stories` select the existing frontend checks. Bare `vp check` and `vp test` are built-ins, not replacements for the repository graph or its focused verification policy. Install with the frozen lockfile and install the isolated native-smoke dependencies only when their tooling checks or native execution are needed.

Keep bootstrap and repository scripts on direct Node with erasable TypeScript as specified above. The generic `vpx` guidance does not authorize non-erasable syntax, another loader, or dependency installation for the lightweight CI selector. For auxiliary binaries that must resolve from installed dependencies, use an unversioned `vpx <binary>` in a `package.json` script. That project-local `vpx` searches only local `node_modules/.bin` directories and fails when the binary is missing. `vp exec` also searches `PATH`, while global `vpx` can download a missing package.
