# Implementation roadmap

This document defines milestone boundaries, dependencies, and acceptance criteria for the full [feature inventory](PRODUCT-SCOPE.md) and [original foundation](PLANNING-ADHERENCE.md#original-foundation-acceptance). Live priorities and status belong to [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2). It has no date promises or arbitrary per-game rollout limit. `F` in feature references is the foundation track: **F0 is preparatory inventory; F1 is the original production foundation and remains incomplete at the public bootstrap.** [IMPLEMENTATION-STATUS.md](IMPLEMENTATION-STATUS.md) records the dated starting evidence.

## F0 — Preparatory local inventory (current slice)

Build the shared Rust core, CLI, React/Tauri shell, SQLite migrations, honest capability reports, and documentation. First useful path: add a source → scan without modifying it → inspect saved files and unknown compatibility → repeat through **RADen**/`raden` and the desktop command boundary.

Evidence: real synthetic-file scan/rescan/error/missing behavior; source preservation; generated contracts consumed through the shared application client; database survives restart; meaningful tests and frontend build; actual native-host execution recorded separately. Browser preview samples remain explicit. These contribute to F1; they are not its completion criteria. Missing initial tooling/native proofs stay visible in the adherence audit.

## F1 — Original production foundation (incomplete)

Prove the complete player/recovery path across a reusable integration family and representative collection: import → identify → prepare a compatible copy when possible → launch an external emulator → show supported session evidence → refresh progress. Use **RetroArch first**, then validate the architecture against a standalone emulator before expanding broadly. Every requested input receives a result or a specific unresolved reason.

The dynamic-loop proof needs a real system index, local scan, automatically discovered patch path, and actual emulator integration. Change an upstream fixture, refresh, and reprocess the affected population without per-game edits. Preserve user preferences and usable cached data; unknown cases remain discoverable and can later resolve automatically. Record whole-population denominators, exceptions, and recovery evidence.

The foundation also proves the selected toolchain through native and fixture-backed screens, Storybook/Vitest, generated typed command/error/event boundaries, SQLx checked/offline queries, and real native application automation. Android must demonstrate retained storage access, Rust identification, permitted output, real emulator handoff, and state recovery with actual native dependencies. Other desktop builds exercise native operations. Initial persistence alone does not establish migration/update/backup recovery. Portable Studio can advance in parallel, while its live tools retain separate qualification.

F1 crosses tracks I/E/X below. It has not been reduced to F0 because those integrations are unfinished.

## I — Authoritative identity and account data

Depends on the F0 shared contracts and persistence; I contributes to F1 rather than depending on its completion. Add the rcheevos hashing adapter and read-only RA data adapter, native credential handling, cached systems/games/hashes/set metadata, typed compatibility results, source labels/revisions, and refreshed progress. Start with a coherent verified format/system cohort and expand via runtime/source coverage rather than a manually curated per-game list.

Exit evidence: known fixtures distinguish supported identity, unknown file, alternate-compatible version, rejected/dummy file, and unsupported algorithm; expired credentials and malformed/changed upstream payloads preserve last-known-good state; offline catalog reads work; game/edition/set IDs do not merge by title. Verify expected semantics against primary sources. No award submission is needed for this track.

## E — Preparation, emulator setup, launch, and save protection

Depends on the F0 contracts and I. Implement capability-driven emulator detection/configuration/launch, operation receipts, separate prepared copies, verified patch inputs/outputs, settings backup/restoration, save provenance, and multi-disc handling. Begin with the selected RetroArch family and qualify representative formats/builds. Android and the other desktop platforms participate in early feasibility; release claims expand by actual capability.

Exit evidence: an actual supported emulator launches the selected verified copy; source games and saves remain intact; requested mode and actual tracking state remain distinct; interruption/rollback and changed-input handling work; unsupported config/login operations offer a clear handoff. Batch work exercises a representative cohort and preserves per-item failures.

## C — Creator Studio (parallel after the relevant F0 contracts)

Begin user-authored local projects, permitted imports, public metadata, plan/coverage/notes, native source preservation, and review-package export once the required shared contracts/persistence are ready, while identity/launch work proceeds. The initial Creator release must not depend on a general archive of published trigger logic; broader source reuse requires applicable permission. Then integrate real rcheevos/RATools/native tool execution on qualified platforms, fixture replay, Rich Presence, leaderboards, current evidence, and maintenance diffs. Keep the complete twelve-section prototype model plus its later Native session/attention/release/maintenance additions and bounded learning pathway in scope. Apply [WF-05/08](WORKFLOW-CONTRACTS.md) for capability and evidence separation.

Exit evidence: a real editable project round-trips through the supported format without losing original sources or unknown syntax; tests bind to the actual revision and reject unsupported semantics; exports include open findings and truthful provenance; native tool results are distinct from fixtures; official claim/review/publication remains a deliberate handoff until a supported authorized integration exists.

## O — Companion, proxy, and continuity

Depends on E for actual runtime observation and on I for identity/cache provenance. Migrate the bounded helper ideas into native adapters. Integrate RAOfflineProxy through its documented Android provider or validated CLI; verify process and config transitions, Casual mode, cache readiness, and pending outcomes. Travel packs and device handoff compose those owners instead of inventing separate readiness rules.

Exit evidence: account/game/mode/set observations are capability-qualified and expire correctly; wake/reconnect/login/restart paths preserve context; a local queued acknowledgement remains pending until correlated server evidence; interrupted proxy restoration is recoverable; no inferred offline Hardcore entitlement. Android permission/provider behavior and desktop proxy behavior each have their own evidence.

## P — Player experience, discovery, and community (incremental by dependency)

Local shelves, plans, notes, archival, blind-play preferences, and guide/collection revisioning can begin after the relevant F0 shared contracts/persistence, in parallel with I/E. Catalog discovery, typed progress, Want to Play, friends, events, history, point context, and leaderboards depend on their data/runtime adapters. Add notification/handheld/memories/recap surfaces only when their owner can supply truthful state or the feature is explicitly local authoring. Player compatibility testing retains its own request/assignment/evidence workflow; it is not an F0 prerequisite.

Exit evidence: counts use their documented scope; pins, personal edits and manual removals survive shared updates; enabling Blind closes open disclosures; spoilers stay hidden in accessible labels as well as visible text; imported content cannot import trust or spoiler acknowledgements; no local checklists or replay events award points; calendar/playtime/medians retain their actual source meaning. Private notes are not included in public exports by accident. Use the [retained workflow contracts](WORKFLOW-CONTRACTS.md) for concrete transition and recovery cases.

Optional remote-library work retains the proposed RomM browse/download/keep-local path and qualified prelaunch save comparison/post-session upload. Local backup/restore/export precedes broad synchronization; this optional integration does not block F1. See [WF-02](WORKFLOW-CONTRACTS.md#wf-02--optional-remote-library-and-save-continuity).

## X — Platform and release qualification (starts alongside F)

Run the early Android proof with retained storage handles, Rust/native identification and real native dependencies, permitted prepared output, actual emulator handoff/re-entry, and lifecycle recovery. Include native-library page-size compatibility. Establish real Windows/Linux/macOS builds and native-operation evidence early; the current Linux compile/MockRuntime tests are a partial contribution. Native application automation is incomplete early acceptance, not a last-stage decorative check. Qualify controller browsing/selection/launch, keyboard/touch/accessibility, and reduced motion on actual surfaces.

Before durable external builds: implement and qualify the approved stable `io.github.boburning.rabbitden` and preview `io.github.boburning.rabbitden.preview` identities with separate data/config/cache, explicit channel migration/export, schema compatibility, and backup/recovery. D23/[ADR 0004](architecture/decisions/0004-platform-delivery.md#identity-before-durable-external-builds) settle the owner's identity/isolation choice; signing custody/backups and actual channel behavior still require qualification. The project license is GPL-3.0-or-later. Before package distribution: retain dependency notices, review the actual bundled artifacts, select a no-added-cost release route where possible, and verify actual packages/install/update/uninstall. Direct APK and one deliberate desktop route per platform come first; preserve F-Droid compatibility as a goal. No paid store/signing/CI setup is assumed, and a compiled core or screenshot is not platform release qualification.

## Working sequence after the bootstrap

1. Run the first native shell on a provisioned desktop and verify folder picker → scan → persisted results against the compiled CLI.
2. Establish the identification adapter and a focused set of legally distributable synthetic/homebrew fixtures; add the source/cache contract and credential protection before real API use.
3. Validate the Android storage/native boundary early while expanding desktop identity.
4. Start portable Studio projects and local player plans in parallel once persistence/contracts settle.
5. Add one complete emulator/preparation/save-protection cohort, then the companion/proxy path. Expand each adapter with evidence rather than cloning per-game logic.

Use coherent batches of data/adapter work. Preserve individual failures, but judge scale by representative cohorts, throughput, resumability, and unresolved reasons. Never declare a whole platform supported because one sample worked; equally, do not require a separate PR for every data-only game addition.

## Definition of a delivered capability

Code and contracts exist; user-facing states are truthful; relevant normal/failure cases are exercised; docs state the evidence and limits; source data/authority is traceable; and the feature's platform availability is accurately reported. Deferred work remains visible in scope/status. “Looks good in the prototype” satisfies none of the native integration requirements by itself.
