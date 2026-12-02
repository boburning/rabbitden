# Working on RAbbitDen

RAbbitDen is an independent RetroAchievements launcher and creator toolkit. The CLI is named RADen and the command is `raden`; this is not Portcove.

## Work tracking

The public repository is [boburning/rabbitden](https://github.com/boburning/rabbitden). [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) own the live backlog, priorities, dependencies, and delivery status. Read the relevant issue before starting work, keep it updated with evidence and remaining blockers, and link the implementing PR. Use Backlog → Ready → In progress → Review → Verification → Done; a merge alone does not prove the issue's acceptance criteria.

Keep durable product scope, architecture, contracts, and development commands in the repository. Preserve the 93 scope IDs and relevant WF clauses when grouping work into cohesive delivery issues. Do not create a second active backlog in Markdown or silently drop conditional requirements. Historical verification records remain dated evidence, not current workflow status.

## Start here
Read `docs/README.md`, `docs/DECISIONS.md`, `docs/DEPENDENCIES.md`, `docs/PLANNING-ADHERENCE.md`, and `docs/IMPLEMENTATION-STATUS.md`. The broader continuity check is in `docs/CONVERSATION-AUDIT.md`; read the relevant clauses of `docs/WORKFLOW-CONTRACTS.md` when implementing a mapped feature. For frontend work, also read `docs/FRONTEND-GUIDANCE.md`. Read the relevant feature document rather than the entire research archive. Keep behavior and its documentation in the same change. Record unverified work honestly.

## Boundaries
- Rust owns domain behavior, persistence, scanning, integration policy, and operations. Tauri is a thin native shell; the CLI calls the same core. React/TypeScript presents contracts and user interactions.
- Keep the core independent of Tauri, React, and operating-system UI APIs. Android uses explicit capability adapters and native storage/background primitives; do not assume desktop process or path access exists there.
- Preserve the selected dependency owners: Vite+ owns frontend tooling; Specta/Tauri Specta generate typed result/error contracts; TanStack Query owns frontend asynchronous state; file-based TanStack Router owns navigation; repository-owned shadcn/Base UI controls own shared interactions. Keep local queries available offline and translate expected command errors in the central client. Normal core/CLI builds must not depend on Tauri or Specta generation tooling.
- Before adding a dependency or custom reusable infrastructure, follow the capability-ownership map in `docs/DEPENDENCIES.md`: inspect the existing owner's installed-version API and relevant release notes, reuse its supported capability, and record a concrete gap when custom code is necessary. Keep copied shadcn source, native adapters and specially provisioned tools in their actual update/verification boundaries.
- Apply Modern Web Guidance through the pinned local search/retrieval commands. Prefer Baseline Widely available features and qualify actual WebKit/WebView2/Android WebView targets. Keep one modal interaction owner; do not add a second focus trap around Base UI. No global skills, automatic skill updater, experimental opt-in, or in-app AI is implied.
- Preserve the user's Impeccable design/review workflow for frontend work, alongside `PRODUCT.md`/`DESIGN.md` and Modern Web Guidance. It is a development aid, not a shipped runtime dependency or authority to replace the accepted component owners. Do not claim a skill review ran unless it did.
- Preserve original tool/adoption timing. Missing early Storybook, native automation, Android, event, or workflow evidence remains incomplete acceptance; do not relabel it as an originally deferred feature. Feature-time tools retain their actual documented gates.
- Before Storybook/component work, read the installed-version guidance with `npm exec --offline --no --workspace @rabbitden/desktop -- storybook skills component-docs` or `write-stories`/`test-stories`/`setup` as relevant. Reuse existing components and the typed application fixture client; retain this repository's Vite+ test commands and focused-test policy. No global skill or MCP installation is required.
- Complete the relevant dynamic-data and scale gates in `docs/DEPENDENCIES.md` before broad imports or large-library claims. Separate upstream facts, local observations, user choices, and versioned rules; derive support from evidence. Full snapshots and synchronous scans are temporary bootstrap limits, not permission to expand bulk workloads around them.
- No in-app AI, mandatory hosted backend, telemetry, analytics, or paid services. Agentic development means coding agents working on the repository.
- Never claim that a generic file digest proves RetroAchievements compatibility. Official identification requires the relevant rcheevos algorithm and authoritative matching data. Unknown is a first-class result.
- Separate requested and observed play mode, local and server-confirmed progress, and sample and real data. Casual is the player-facing name for softcore.
- Preserve original games and saves. Patching creates a separate reviewed output with input/output verification; never overwrite originals.
- No passwords or tokens in logs, fixtures, frontend bundles, or documentation. No awards or leaderboard submission without a deliberately implemented protocol integration.
- Do not embed copyrighted games, BIOS files, downloaded game art, or private user data in fixtures.
- User changes and authorization take precedence. Do not require repeated approvals for routine reversible implementation.

## Execution
Use small cohesive modules and explicit public contracts. Parallelize independent work by file ownership. Review consequential changes independently. Tests should exercise meaningful behavior or failure boundaries; do not write tests that merely mirror implementation or expand checks without a concrete risk. Pin dependency resolutions and document supported commands. Public repository creation under `boburning/rabbitden` and the GPL-3.0-or-later project license are authorized. Preserve third-party notices. The owner approved stable identity `io.github.boburning.rabbitden`, preview identity `io.github.boburning.rabbitden.preview`, and isolated channel data/config/cache on 2026-12-02; D23 and ADR 0004 record the contract. Do not ask again for that choice or claim its implementation is complete. Signing custody and distribution qualification remain explicit release work; no additional spending, paid CI, or new recurring service is authorized.

Public source excludes raw private conversation/attachment archives and internal account identifiers. Their accepted requirements and source hashes are retained in `docs/SOURCE-PROVENANCE.md` and the maintained contracts. Do not restore private archives from an earlier local bundle into public Git history.

## Current bootstrap
F0 is read-only local file inventory persisted in SQLite, shared with the desktop UI and CLI. It does not complete the original F1 production foundation or its dynamic reprocessing milestone. Compatibility, account sync, emulator setup, patches, native observations, offline synchronization, and Studio integration remain explicitly pending until implemented and verified. Keep the polished prototype as design/reference material, not evidence of native capability.
