# RAbbitDen conversation continuity audit

Implementation statements in the original audit sections are dated evidence. For the December 3 source comparison and current prototype requirements, use [implementation evidence](IMPLEMENTATION-STATUS.md#source-review-for-prototype-alignment--2026-12-03) and [version 24 alignment](PROTOTYPE-ALIGNMENT.md). Linked GitHub issues own subsequent delivery status. The original requirements and recorded results remain intact.

**Audit date: 2026-12-02. Baseline: `489eab628dfc32532ce7a76a280b18f1e4f1d10d`.**

**Public export note:** this report describes the earlier planning audit, not a fresh application qualification. The raw conversations and planning attachment remain private; [source provenance](SOURCE-PROVENANCE.md) preserves their hashes and the public requirement owners. The public repository and GitHub backlog were subsequently authorized, and the owner approved GPL-3.0-or-later on 2026-12-02; [ADR 0006](architecture/decisions/0006-project-license.md) resolves the license question below. Original implementation limits and historical test results remain unchanged.

## Result

The major product and architecture decisions survived the earlier reconciliation. This broader pass found **one distinct player workflow absent from the maintained inventory**, several important behavior details available only in historical material, and **two concrete contributor/roadmap defects**. The documentation corrections in this change restore those requirements without claiming to implement them.

The missing workflow is **player compatibility testing**: proposing a candidate patch/hash, receiving an actual maintainer assignment, tracking tests against the assigned copy/environment, and handing results back without claiming official support. Generic compatibility diagnosis and support tickets do not cover that lifecycle.

The other findings mainly concern the difference between retaining a feature name and retaining its behavior. “Travel packs,” for example, was present, but its import trust reset, immutable departure snapshot and self-contained offline reading export were compressed out of the maintained summary. The archived reference was not lost; the next coding agent should not have to rediscover these details there.

The current application remains **F0 preparatory local inventory**. The original F1 production foundation, including RA identification, automatic patch discovery, actual emulator integration, changed-upstream reprocessing, native platform proofs and recovery, is still incomplete. This audit changes documentation and traceability, not application behavior, dependencies, services or the published prototype.

## What was audited—and the evidence limit

| Source | Coverage in this pass | What it does not establish |
| --- | --- | --- |
| Visible project user requests | **44 requests**, each summarized and mapped in the [request ledger](verification/conversation-traceability-2026-12-02.json). Later corrections and superseded names are explicit. | The visible sequence does not contain every intervening assistant response or every list referred to by “all of these.” |
| User-provided architecture/planning attachment | All **1,352 lines / 92,091 bytes**, re-reviewed independently against maintained docs and relevant code/config. [Source and provenance](SOURCE-PROVENANCE.md#private-planning-sources). | Acceptance of a plan does not mean all its implementation or early qualification has occurred. |
| Newly recovered conversation excerpts | **Three files / 34,135 bytes**, read in full and retained privately with hashes: initial launcher proposal, early prototype/proxy work, naming and implementation handoff. [Public provenance](SOURCE-PROVENANCE.md#private-planning-sources). | These are selected excerpts, not a reconstructed complete transcript. Initial recommendations are not automatically separately accepted requirements. |
| Preserved prototype research | The **27-file text archive**, including Creator/proxy research, player/continuity findings, iterations, product/design records and final polish review. [Archive guide](research/prototype/ARCHIVE.md). | Old screenshots, tests, simulated progress and helper results are not new native qualification. The entire prototype source was not re-reviewed line by line. |
| Historical official-RA review | All **132 ledger entries** checked for continuity and mapped to scope or an explicit reference-only disposition. [Continuity map](verification/ra-document-continuity-2026-12-02.json). | This was not a fresh crawl or revalidation of 132 present-day official full-text pages. Old `remaining_gaps` describe the pre-iteration-6 prototype, not automatically current defects. |
| Maintained implementation | Decisions, scope, roadmap, dependency/adherence records, workflow/development guidance, all six ADRs, status and relevant actual core/CLI/IPC/frontend/configuration ownership. | This is a conversation/requirements audit with targeted source checks, not a new comprehensive security, performance, accessibility or device certification. |

Three independent reviews covered player/UX, Creator/companion/continuity, and architecture/dependencies. Their findings were reconciled against the source hierarchy, then the resulting contract changes were independently reviewed again. Unrelated project memories and a separate RAOfflineProxy handheld discussion were excluded.

Two historical research answers have incomplete verbatim evidence: the intervening “does a frontend already exist?” response and the full GitHub naming-search sequence. Related initial landscape and later naming comparison survive. Their exact earlier conclusions are not invented, and no new competitor or name-clearance claim is made. The later explicit decision to build RAbbitDen with `raden` is clear. This evidence limit prevents an honest guarantee that every sentence of every unseen assistant turn has been recovered.

## Findings and corrections

“Promoted contract” below means behavior survived in the archive but was too compressed in the maintained handoff. It does **not** mean a working native feature regressed. All implementation described in these rows remains planned unless [implementation status](IMPLEMENTATION-STATUS.md) explicitly says otherwise.

| ID | Finding | Classification | Correction and maintained owner |
| --- | --- | --- | --- |
| CF-01 | Player compatibility testing had no dedicated maintained workflow. | Scope omission | Added **RUN-10 / WF-01**: candidate patch/category/rationale, commitment, external assignment, requirements, copy/environment-bound test/retest evidence and official handoff. |
| CF-02 | RomM was retained as a generic source, but its original selected-download/keep-local and pre/post-session save journey was no longer concrete. | Conditional proposal clarified | Added **LIB-11 / WF-02** and qualified SAVE-03. RomM stays an optional first-provider recommendation; local backup/restore/export precedes broad sync and it does not become an immediate F1 gate. |
| CF-03 | Creator learning and role-aware entry were implicit in generic authoring/role rows. | Promoted contract | Added **STU-19 / WF-08**, preserving bounded learning concepts, practice-versus-real-set work, source-linked next steps and honest native handoff. No local graduation or hardcoded old eligibility thresholds. |
| CF-04 | Portable editing, player observations, overlay display and live developer controls needed a clearer cross-feature boundary. | Promoted integration contract | **WF-05** separates capabilities. Opening Studio cannot enable memory/debug controls or alter mode; hiding notifications cannot disable required runtime services. |
| CF-05 | Companion recovery summary omitted event-channel and invalidation details. | Promoted contract | **WF-05** separates transport/reachability/runtime/sync, preserves mismatch/restart blockers across re-pair/reload, and prevents wrong-game observations from writing into another plan. |
| CF-06 | Travel import/departure/reference behavior was compressed. | Promoted contract | **WF-06 / OFF-07–08** require a separate imported identity, local re-preparation/review, preserved departure snapshot, spoiler-controlled self-contained reference and honest draft state. Pending acknowledgement cannot discard or confirm awards. |
| CF-07 | Guide and collection updates lacked explicit merge/recovery acceptance details. | Promoted contract | **WF-07 / COM-04** preserve journal/status/finish goal, notes, focus, personal order/additions and deliberate removals; shared removals require reconciliation; deleting a shelf preserves participation and supports recreation. |
| CF-08 | Blind mode did not explicitly invalidate already-open disclosures; import and local guide update could be conflated. | Promoted state-transition contract | **WF-04 / UX-03** close existing disclosures when Blind is enabled; imported plans clear reveals/briefing acknowledgements while retaining the earlier local plan; normal guide adoption preserves local choices. |
| CF-09 | Set-revision watch was reduced to a generic Inbox entry. | Promoted contract | **WF-04 / DIS-07** retain proposed-versus-released changes, affected-goal explanations, deliberate title disclosure, local follows and preserved-plan review. A proposal cannot change the active run. |
| CF-10 | Count scopes, preference inheritance and attributed player context were underspecified. | Wording/acceptance correction | **WF-03** names category-before-filter versus whole-library totals; preserves account/default subset overrides, game/device notification scopes and contributor roles. Conditional official-data follow-ons stay visible without a new delivery promise. |
| CF-11 | Required BIOS/support files and save conflicts were missing from the concise readiness row. | Promoted prerequisite detail | **RUN-01 / WF-03** make these adapter-observed checks explicit. No BIOS distribution or inferred readiness is introduced. |
| CF-12 | Creator preflight could be read as one aggregate success state. | Promoted evidence contract | **WF-08** keeps deterministic checks, heuristics, runtime evidence, human review and official authority distinct; preserves relevant negative cases plus legitimate earning, dependency-specific staleness and incomplete exports. No mandatory five-column UI. |
| CF-13 | I depended on “F,” while F1 itself required I; “after F” could also delay portable Studio/player work. | Concrete roadmap defect | [Roadmap](ROADMAP.md) now names the relevant **F0 shared contracts/persistence**. I/E/X contribute to F1; portable Studio/local player work can proceed in parallel without weakening early native requirements. |
| CF-14 | Battery-aware work, missed-event reconciliation, source precedence and usage-based freshness were buried in the attachment. | Promoted dynamic/scaling contract | [Integrations](INTEGRATIONS.md#refresh-and-scale-rules), [dependency gates](DEPENDENCIES.md#dynamic-and-scaling-adherence-audit) and [ADR 0003](architecture/decisions/0003-dynamic-integrations.md) retain those rules. One source timestamp cannot certify all hashes/art/guides/achievement data unchanged. |
| CF-15 | Conditional release/feed details were too broad. | Conditional implementation/release clarification | Preserve explicit stable/preview selection, optional cacheable public-feed scope and offline fallback; [ADR 0004](architecture/decisions/0004-platform-delivery.md) retains the historical direct-APK verification question as a fresh release-time check. No present-day fee/legal conclusion, service or purchase. |
| CF-16 | Core binding-generation examples omitted the required feature. | Concrete executable documentation defect | [Core README](../crates/rabbitden-core/README.md) now uses `--locked --features bindings` for generation and drift checking. Ordinary core/CLI builds still exclude generation tooling. |
| CF-17 | The original Impeccable request and accepted creator-workspace name were not explicit in maintained onboarding. | Design/naming traceability | [Frontend guidance](FRONTEND-GUIDANCE.md), [AGENTS.md](../AGENTS.md) and D01/D02 retain **Impeccable alongside Modern Web Guidance**, and **RAbbitDen Studio** alongside the functional “Creator Studio” label. No new skill execution or final mascot choice is claimed. |

The detailed clauses live in [WORKFLOW-CONTRACTS.md](WORKFLOW-CONTRACTS.md). The inventory increased from **90 to 93 rows** by adding player testing, the conditional remote-library journey and explicit Creator learning. Most corrections refine existing rows rather than invent more product areas. The report's 17 finding groups are not “17 newly required features.”

### Why these distinctions matter

For player testing, a local completion checklist is useful evidence but cannot make an experimental hash official. That distinction is central to an application whose purpose is to explain compatibility accurately. [WF-01](WORKFLOW-CONTRACTS.md#wf-01--player-compatibility-testing) preserves the whole handoff rather than treating testing as an ordinary repair success.

For continuity, imported choices are useful, but source-device trust is not portable. A travel pack can carry game selections and an offline guide without establishing that the destination has a valid cache, compatible save, matching account or supported runtime. Shared collections likewise need to preserve the participant's deliberate edits rather than overwrite them whenever a public theme changes. [WF-06/07](WORKFLOW-CONTRACTS.md) make those ownership rules implementation acceptance.

For Creator work, a parser result, a warning, a captured runtime trace, a reviewer's decision and an official publication are different facts. Their evidence can become stale for different reasons. A logic edit may invalidate test/code-review evidence while leaving an unchanged set-plan scope intact. [WF-08](WORKFLOW-CONTRACTS.md#wf-08--creator-entry-learning-and-evidence) keeps these distinctions without turning a historical visual arrangement into an architectural constraint.

## Decisions confirmed without reopening them

| Area | Retained decision |
| --- | --- |
| Identity | **RAbbitDen** application, **RADen** CLI brand, **`raden`** short command, **`rabbitden`** full command/package base, **RAbbitDen Studio** achievement-authoring area. Earlier candidates and `rden` are superseded. Rabbit theme is accepted; “Fluffle” as mascot name was only a suggestion. |
| Agentic work | Coding agents help build and review the application. There is **no in-app agent, chat feature or model-service dependency**. |
| Cost and data | No additional spending now. Local-first, no required RAbbitDen account/backend, no telemetry. Optional providers and diagnostics remain explicit. |
| Core architecture | Framework-independent Rust domain/storage/operation ownership; thin Tauri 2 shell; shared GUI/CLI behavior; React/strict TypeScript frontend. |
| Frontend/tooling | Vite+, file-based TanStack Router, Query with local offline behavior, repository-owned shadcn/Base UI, generated Specta contracts, SQLx checked/offline queries, meaningful quality gates. Current versions and exact adoption limits remain in the dependency/status records. |
| Data maintenance | Source facts, device observations, user choices and versioned rules remain separate. Capability-derived support, preserved provenance, grouped exceptions and reprocessing replace per-game code edits. New adapter semantics still need engineering judgment. |
| Integration boundary | External emulators, RetroArch first and then a qualified standalone family. No universal credential injection, filename-based RA certification, invented proxy API or automatic official publication. |
| Play and offline | Requested/viewed/observed modes differ. Proxy play is explicitly Casual, including its online proxy route; reconnection cannot upgrade its awards. Pending outcomes remain separate from confirmed progress. |
| Creator rights | User-authored projects, permitted imports and public metadata first; broad published-trigger reuse requires applicable permission. Original source and unknown syntax survive supported import/export. |
| Platform timing | macOS, Linux, Windows and Android are targets with early native proofs. Android storage, retained permissions, real native dependencies, emulator handoff and recovery are not postponed merely because the web layout is responsive. |
| Quality versus prototype work | Earlier visual-only iteration guidance does not remove meaningful tests for real file operations and native contracts. This documentation pass adds no application tests. |

These confirmations are supported by the [decision register](DECISIONS.md), [planning adherence](PLANNING-ADHERENCE.md), [dependency register](DEPENDENCIES.md), and [current implementation status](IMPLEMENTATION-STATUS.md), with original sources linked from each.

## Work still unfinished, rather than newly forgotten

The audit does not remove these existing implementation gates:

1. **A real native/event/platform path.** Linux native compilation and MockRuntime IPC are useful prior evidence. Actual native-window/WebView/dialog automation, a meaningful generated event, Android retained-storage/Rust/output/emulator/re-entry proof, and Windows/macOS native operations remain open.
2. **The first complete RA player loop.** Real system/hash index → local identification → compatible-copy/patch discovery and verification → external emulator → observed session → progress refresh. Change an upstream fixture and reprocess affected records without per-game edits; account for unresolved inputs as well as successes.
3. **Scale before broad import claims.** Paged indexed queries/IPC, bounded metadata, core-owned durable jobs, cancellation/checkpoints/retry, short publication transactions with generation ordering, deduplicated downloads and measured representative workloads. Current full snapshots/full rehash/long writer transaction remain explicit F0 limits.
4. **Actual recovery and distribution proof.** The initial migration and persistence tests do not prove application upgrade/downgrade, backup/restore, signing ownership, packaging or channel migration. Local save protection comes before broad sync.
5. **Portable Studio and the later product work.** Local authoring can advance in parallel once its contracts are ready. Live native authoring, proxy, travel, guides, community and other planned surfaces retain their integration gates.
6. **Existing verification limits.** Storybook static build is not executed browser stories; the previous browser-story attempt ran zero stories because Chromium was unavailable. Fallow health findings and dependency-maintenance/duplicate warnings remain disclosed. No clean-health or universal-platform claim follows from this audit.

The sensible next work remains the foundation sequence in [IMPLEMENTATION-STATUS.md](IMPLEMENTATION-STATUS.md#next-implementation-slice) and [ROADMAP.md](ROADMAP.md), with portable Studio in parallel. There is no reason to start every recovered workflow at once or ask the user to choose the architecture again.

## Owner input identified by the original audit

The original audit identified the following owner choices. Public setup later resolved the repository identity and project license; the remaining release and asset decisions stay explicit:

- **Project license — subsequently resolved:** GPL-3.0-or-later was only a recommendation at audit time. The owner explicitly approved it during public setup on 2026-12-02; the repository now carries that grant under [ADR 0006](architecture/decisions/0006-project-license.md).
- **Release/signing identity:** the public repository is authorized under boburning/rabbitden. The owner's later approval on 2026-12-02 settles stable `io.github.boburning.rabbitden`, preview `io.github.boburning.rabbitden.preview`, and isolated channel data/config/cache in D23/[ADR 0004](architecture/decisions/0004-platform-delivery.md#identity-before-durable-external-builds). Applying those identities, migration/isolation proof, and signing custody remain required before durable external builds; the current code still uses the provisional identity and shared bootstrap data path. This historical audit did not create hosted CI or release packages.
- **Any actual spending:** current authorization is zero additional spending. Release constraints can be researched and prepared without making a purchase.
- **Final mascot artwork/name:** rabbit branding is settled; the personal mascot name is not. It does not block the core application.

These are already recorded in [DECISIONS.md](DECISIONS.md#owner-decisions-and-remaining-qualification). Ordinary dependency versions, parser choices, fixtures, adapter mechanics, module boundaries and reversible implementation remain engineering work.

## Verification and keeping the record useful

The [audit verification record](verification/conversation-audit-2026-12-02.json) records document links, request/scope/source-map consistency, original-byte provenance, diff hygiene and the corrected nonmutating contract check. Earlier native/application tests remain attributed to their prior run; this pass does not relabel them as newly executed.

Future changes should name the affected scope IDs and workflow clause, update the GitHub issue with actual evidence, and preserve historical source evidence. Private originals stay outside public Git history; public research retains its recorded hashes. The request ledger records explicit versus conditional versus superseded work; the RA continuity map records feature versus historical/reference-only material. Neither is a runtime policy engine, and a historical proposed gap cannot silently become an accepted feature merely by being listed.

Within the available evidence, this pass leaves no identified major feature family unaccounted for. The remaining risk is completion and qualification of the known implementation, plus the explicitly unavailable transcript portions—not a newly discovered need to redesign the product.
