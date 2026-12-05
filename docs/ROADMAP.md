# Implementation roadmap

This document defines milestone boundaries, dependencies, and acceptance criteria for the full [feature inventory](PRODUCT-SCOPE.md) and [original foundation](PLANNING-ADHERENCE.md#original-foundation-acceptance). Live priorities and status belong to [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2). It has no date promises or arbitrary per-game rollout limit. `F` in feature references is the foundation track: **F0 is preparatory inventory; F1 is the original production foundation and remains incomplete at the public bootstrap.** [IMPLEMENTATION-STATUS.md](IMPLEMENTATION-STATUS.md) records the dated starting evidence.

## Current prototype reference and implementation entry point

Use the [published prototype](https://retroachievements-hub-concept.boburning.chatgpt.site), **Site version 26**, source `7a74dc544243c88a0f0dbc8d125f7b00b40a1726`. Publication was verified on **December 4, 2026 (America/New_York)**. [Prototype alignment](PROTOTYPE-ALIGNMENT.md) maps its accepted behavior to the existing issues and all 93 scope IDs. The [version 26 text reference](research/prototype/v26/ARCHIVE.md) preserves the game-type, set, preparation and play-flow reports alongside the unchanged version 14 and 24 archives. This stable URL is the project entry point. For a later publication, reconcile its affected behavior and update this reference before treating it as accepted implementation guidance. Preserve source/save protection and current official RetroAchievements semantics.

The repository has advanced beyond the original inventory-only bootstrap. [The dated source review](IMPLEMENTATION-STATUS.md#source-review-for-prototype-alignment--2026-12-03) distinguishes desktop features, shared core/RADen capabilities and unfinished integration. GitHub retains current status. The original F1 gate remains [#37](https://github.com/boburning/rabbitden/issues/37).

### Achievement presentation and continuation

Deliver the achievement experience alongside its real data and operation owners. Account points and distinct Beaten, Completed and Mastered states belong across the shell, Home, Library, game page and Achievements. Preserve exact game/set/mode scope, overlapping milestone filters, historical awards, current requirements and honest unavailable states. Do not derive account totals from visible games or local activity. [WF-09](WORKFLOW-CONTRACTS.md#wf-09--achievement-identity-goals-and-session-recaps) defines the shared behavior for [#12](https://github.com/boburning/rabbitden/issues/12), [#28](https://github.com/boburning/rabbitden/issues/28), [#29](https://github.com/boburning/rabbitden/issues/29), [#24](https://github.com/boburning/rabbitden/issues/24), [#34](https://github.com/boburning/rabbitden/issues/34) and [#35](https://github.com/boburning/rabbitden/issues/35).

Home and Play use one checked Play / Continue playing / Return to session action. Ready starts proceed through the existing checks, while mode changes, offline Casual choices and material blockers keep their specific reviews. Continue requires actual initialized play and a matching verified checkpoint. [WF-10](WORKFLOW-CONTRACTS.md#wf-10--state-aware-home-continuation) binds the presentation to [#15](https://github.com/boburning/rabbitden/issues/15), [#16](https://github.com/boburning/rabbitden/issues/16), [#24](https://github.com/boburning/rabbitden/issues/24), [#28](https://github.com/boburning/rabbitden/issues/28) and [#29](https://github.com/boburning/rabbitden/issues/29).

The compact navigation, useful empty states, retained drafts, focus recovery, progressive disclosure, palette and writing rules apply as each screen is delivered. [Shared presentation acceptance](PROTOTYPE-ALIGNMENT.md#shared-interaction-requirements) and [#21](https://github.com/boburning/rabbitden/issues/21) own these refinements. They do not create a second all-screen verification gate.

### Game types, sets, patching and repair

Versions 25 and 26 demonstrate the approved UX for these flows. Real file operations, emulator observations, save handling and account progress retain their existing native acceptance. Extend the capabilities already delivered in each issue rather than restarting them from the prototype's sample model.

| Delivery boundary | Required outcome | Existing owners |
| --- | --- | --- |
| Game and set identity | Retail, Hack, Homebrew, Prototype, Unlicensed and Demo can overlap on one game. Keep game identity, set identity/relationship, copy/version, recipe and save profile separate. Preserve unknown classifications and shared set identity. | [#11](https://github.com/boburning/rabbitden/issues/11), [#12](https://github.com/boburning/rabbitden/issues/12) |
| Library and set choice | Keep one game entry, an independent set-scope filter, removable filter choices and separate viewed/selected sets. Show the next session's sets, copy, effective mode and useful action before file details. | [#28](https://github.com/boburning/rabbitden/issues/28), [#29](https://github.com/boburning/rabbitden/issues/29) |
| Preparation | Resolve the selected experience's requirements. Reuse a compatible copy or change configuration first. Patch only when required, using the exact supported source and recipe chain, a separate output and distinct output-integrity/RA-identity checks. | [#14](https://github.com/boburning/rabbitden/issues/14), with #11 |
| Repair and updates | Relink a moved copy, rebuild a recorded version or request a matching replacement for unknown lineage. Prepare updates alongside the working version and switch only by explicit choice. Healthy copies offer management. | #14, [#16](https://github.com/boburning/rabbitden/issues/16) |
| Saves | Preserve save context during verified same-version recovery. New versions default to separate save profiles. Review any in-game-save copy with a backup and compatibility evidence. Never transfer save states automatically. | #16 |
| Launch and Continue | Share readiness across entry points. Keep requested, eligible and actually loaded sets distinct. Continue requires initialized play and the matching copy/version, sets, mode, emulator/profile and verified checkpoint. | [#15](https://github.com/boburning/rabbitden/issues/15), #16, [#24](https://github.com/boburning/rabbitden/issues/24) |
| Progress and offline play | Additional-set credit cannot inflate Base awards. Shared sets have one progress identity. Keep effective offline Casual separate from the direct-play preference. The prototype's Base-only offline route does not certify native multiset support. | #12, #24, [#27](https://github.com/boburning/rabbitden/issues/27) |

[WF-11](WORKFLOW-CONTRACTS.md#wf-11--game-types-set-targets-and-copy-recovery) defines the preparation and recovery contract alongside WF-03/04/05/09/10. Representative acceptance covers wrong source revisions, missing/moved copies, unknown lineage, failed output or identity checks, reuse, cancellation, explicit update switching, save isolation, unavailable sets and stale continuation. Reuse existing fixtures and evidence where they exercise the changed boundary. Prototype reviews do not close these issues or [F1](https://github.com/boburning/rabbitden/issues/37).

## F0 — Preparatory local inventory (original baseline)

Build the shared Rust core, CLI, React/Tauri shell, SQLite migrations, honest capability reports, and documentation. First useful path: add a source → scan without modifying it → inspect saved files and unknown compatibility → repeat through **RADen**/`raden` and the desktop command boundary.

Evidence: real synthetic-file scan/rescan/error/missing behavior; source preservation; generated contracts consumed through the shared application client; database survives restart; meaningful tests and frontend build; actual native-host execution recorded separately. Browser preview samples remain explicit. These contribute to F1; they are not its completion criteria. Missing initial tooling/native proofs stay visible in the adherence audit.

## F1 — Original production foundation (incomplete)

Prove the complete player/recovery path across a reusable integration family and representative collection: import → identify → prepare a compatible copy when possible → launch an external emulator → show supported session evidence → refresh progress. Use **RetroArch first**, then validate the architecture against a standalone emulator before expanding broadly. Every requested input receives a result or a specific unresolved reason.

The dynamic-loop proof needs a real system index, local scan, automatically discovered patch path, and actual emulator integration. Change an upstream fixture, refresh, and reprocess the affected population without per-game edits. Preserve user preferences and usable cached data; unknown cases remain discoverable and can later resolve automatically. Record whole-population denominators, exceptions, and recovery evidence.

The foundation also proves the selected toolchain through native and fixture-backed screens, Storybook/Vitest, generated typed command/error/event boundaries, SQLx checked/offline queries, and real native application automation. Android must demonstrate retained storage access, Rust identification, permitted output, real emulator handoff, and state recovery with actual native dependencies. Other desktop builds exercise native operations. Initial persistence alone does not establish migration/update/backup recovery. Portable Studio can advance in parallel, while its live tools retain separate qualification.

F1 crosses tracks I/E/X below. It has not been reduced to F0 because those integrations are unfinished.

## I — Authoritative identity and account data

Depends on the F0 shared contracts and persistence; I contributes to F1 rather than depending on its completion. Add the rcheevos hashing adapter and read-only RA data adapter, native credential handling, cached systems/games/hashes/set metadata, typed compatibility results, source labels/revisions, and refreshed progress. Start with a coherent verified format/system cohort and expand via runtime/source coverage rather than a manually curated per-game list.

Preserve the system-specific compressed-media and hashing acceptance already tracked in [#11](https://github.com/boburning/rabbitden/issues/11), with preparation in [#14](https://github.com/boburning/rabbitden/issues/14), playlists/saves in [#16](https://github.com/boburning/rabbitden/issues/16), and Android access in [#20](https://github.com/boburning/rabbitden/issues/20). Reading a container, computing the system’s RA hash, identifying a game, preparing a copy and launching it remain distinct capabilities. Existing research is a coverage plan, not a support claim.

Exit evidence: known fixtures distinguish supported identity, unknown file, alternate-compatible version, rejected/dummy file, and unsupported algorithm; expired credentials and malformed/changed upstream payloads preserve last-known-good state; offline catalog reads work; game/edition/set IDs do not merge by title. Verify expected semantics against primary sources. No award submission is needed for this track.

## E — Preparation, emulator setup, launch, and save protection

Depends on the F0 contracts and I. Implement capability-driven emulator detection/configuration/launch, operation receipts, separate prepared copies, verified patch inputs/outputs, settings backup/restoration, save provenance, and multi-disc handling. Begin with the selected RetroArch family and qualify representative formats/builds. Android and the other desktop platforms participate in early feasibility; release claims expand by actual capability.

Exit evidence: an actual supported emulator launches the selected verified copy; source games and saves remain intact; requested mode and actual tracking state remain distinct; interruption/rollback and changed-input handling work; unsupported config/login operations offer a clear handoff. Batch work exercises a representative cohort and preserves per-item failures. [#17](https://github.com/boburning/rabbitden/issues/17) owns PPSSPP as the first standalone reuse. The 31-family platform research in [#54](https://github.com/boburning/rabbitden/issues/54) remains later cohort expansion, not an added F1 prerequisite.

## C — Creator Studio (parallel after the relevant F0 contracts)

Begin user-authored local projects, permitted imports, public metadata, plan/coverage/notes, native source preservation, and review-package export once the required shared contracts/persistence are ready, while identity/launch work proceeds. The initial Creator release must not depend on a general archive of published trigger logic; broader source reuse requires applicable permission. Then integrate real rcheevos/RATools/native tool execution on qualified platforms, fixture replay, Rich Presence, leaderboards, current evidence, and maintenance diffs. Retain the current 13-section Studio coverage and bounded learning pathway mapped in [prototype alignment](PROTOTYPE-ALIGNMENT.md). The section names describe feature coverage, not a requirement to preserve the prototype’s exact panel layout. Apply [WF-05/08](WORKFLOW-CONTRACTS.md) for capability and evidence separation.

Exit evidence: a real editable project round-trips through the supported format without losing original sources or unknown syntax; tests bind to the actual revision and reject unsupported semantics; exports include open findings and truthful provenance; native tool results are distinct from fixtures; official claim/review/publication remains a deliberate handoff until a supported authorized integration exists.

## O — Companion, proxy, and continuity

Depends on E for actual runtime observation and on I for identity/cache provenance. Migrate the bounded helper ideas into native adapters. Integrate RAOfflineProxy through its documented Android provider or validated CLI; verify process and config transitions, Casual mode, cache readiness, and pending outcomes. Travel packs and device handoff compose those owners instead of inventing separate readiness rules.

Exit evidence: account/game/mode/set observations are capability-qualified and expire correctly; wake/reconnect/login/restart paths preserve context; a local queued acknowledgement remains pending until correlated server evidence; interrupted proxy restoration is recoverable; no inferred offline Hardcore entitlement. Android permission/provider behavior and desktop proxy behavior each have their own evidence.

## P — Player experience, discovery, and community (incremental by dependency)

Local shelves, plans, notes, archival, blind-play preferences, and guide/collection revisioning can begin after the relevant F0 shared contracts/persistence, in parallel with I/E. Catalog discovery, typed progress, Want to Play, friends, events, history, point context, and leaderboards depend on their data/runtime adapters. Add notification/handheld/memories/recap surfaces only when their owner can supply truthful state or the feature is explicitly local authoring. Player compatibility testing retains its own request/assignment/evidence workflow; it is not an F0 prerequisite.

Exit evidence: counts use their documented scope; pins, personal edits and manual removals survive shared updates; enabling Blind closes open disclosures; spoilers stay hidden in accessible labels as well as visible text; imported content cannot import trust or spoiler acknowledgements; no local checklists or replay events award points; calendar/playtime/medians retain their actual source meaning. Private notes are not included in public exports by accident. Use the [retained workflow contracts](WORKFLOW-CONTRACTS.md) for concrete transition and recovery cases.

Optional remote-library work retains the proposed RomM browse/download/keep-local path and qualified prelaunch save comparison/post-session upload. Local backup/restore/export precedes broad synchronization; this optional integration does not block F1. See [WF-02](WORKFLOW-CONTRACTS.md#wf-02--optional-remote-library-and-save-continuity).

## X — Platform and release qualification (starts alongside F)

Run the early Android proof with retained storage handles, Rust/native identification and real native dependencies, permitted prepared output, actual emulator handoff/re-entry, and lifecycle recovery. Include native-library page-size compatibility. Establish real Windows/Linux/macOS builds and native-operation evidence early; compiled/native checks contribute only within their recorded scope. Native application automation is incomplete early acceptance, not a last-stage decorative check. Qualify controller browsing/selection/launch, keyboard/touch/accessibility, and reduced motion on actual surfaces.

Before durable external builds: implement and qualify the approved stable `io.github.boburning.rabbitden` and preview `io.github.boburning.rabbitden.preview` identities with separate data/config/cache, explicit channel migration/export, schema compatibility, and backup/recovery. D23/[ADR 0004](architecture/decisions/0004-platform-delivery.md#identity-before-durable-external-builds) settle the owner's identity/isolation choice; signing custody/backups and actual channel behavior still require qualification. The project license is GPL-3.0-or-later. Before package distribution: retain dependency notices, review the actual bundled artifacts, select a no-added-cost release route where possible, and verify actual packages/install/update/uninstall. Direct APK and one deliberate desktop route per platform come first; preserve F-Droid compatibility as a goal. No paid store/signing/CI setup is assumed, and a compiled core or screenshot is not platform release qualification.

## Working sequence from the current foundation

One continuous implementation owner coordinates delivery and the existing independent review. Work in cohesive slices that join the desktop experience to its shared core and CLI contracts. Independent local authoring or bounded delegated work may proceed when its own prerequisites exist.

1. Continue the F1 identity, preparation and emulator path through #11–17, retaining current recovery/media work and early Android evidence in #20. Establish the separate game/set/copy/recipe/save contracts in #11/#12, extend the shared preparation and recovery owners in #14/#16, then consume their results in #15/#24. Complete the integrated observed outcome and changed-upstream reprocessing proof before closing #37.
2. Build the achievement presentation and game-type/set browsing in #12/#28/#29/#35 against the saved profile and progress owners already present. Add missing data contracts when needed and render unavailable states honestly. Persist local plans, notes and Working on independently of live-account availability. Browsing and local planning can advance while native preparation is qualified.
3. Connect Home continuation through #15/#16/#24 once launch, save/checkpoint and session evidence support each action. Retain the full game, set, copy and mode context through recovery. Do not gate ordinary local planning on completion of every emulator integration.
4. Deliver the remaining Play, discovery/community, guide/collection/travel and Studio work in their existing cohesive issues. Apply the current shared design and writing rules to each delivered surface. Preserve conditional remote-source scope and the separate native qualification of live tools.

Use representative cohorts, throughput, resumability and specific unresolved reasons to assess scale. Preserve per-item failures. Avoid per-game implementation tickets and prototype-derived file, game, goal or import ceilings. Safety/resource bounds need an operational reason and a visible outcome. Reuse focused evidence, include useful Windows checks, and expand testing for a concrete changed risk or support claim rather than an exhaustive device/scenario matrix.

## Definition of a delivered capability

Code and contracts exist; user-facing states are truthful; relevant normal/failure cases are exercised; docs state the evidence and limits; source data/authority is traceable; and the feature's platform availability is accurately reported. Deferred work remains visible in scope/status. “Looks good in the prototype” satisfies none of the native integration requirements by itself.
