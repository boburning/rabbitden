# Product scope and prototype traceability

This inventory carries forward the agreed product scope. **A row is not a claim of shipped native functionality.** The public starting point is the **F0 preparatory slice**, not completion of the [original production foundation](PLANNING-ADHERENCE.md#original-foundation-acceptance). [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) own live completion status; [IMPLEMENTATION-STATUS.md](IMPLEMENTATION-STATUS.md) records the dated bootstrap evidence. Retain every scope ID when grouping implementation work into issues and check the linked code and verification before claiming delivery.

The historical details remain in the [prototype archive](research/prototype/ARCHIVE.md), including [PRODUCT.md](research/prototype/PRODUCT.md), [AUDIT-IMPLEMENTATION.md](research/prototype/AUDIT-IMPLEMENTATION.md), and the iteration 11–14 reports. The **2026-12-03** [prototype alignment audit](PROTOTYPE-ALIGNMENT.md) retains the changes through Site v24 under the same 93 scope IDs. Later native designs may improve the workflow while preserving the underlying need and source authority.

The [conversation audit](CONVERSATION-AUDIT.md) reconciles the visible requests and recovered source material. [Retained workflow contracts](WORKFLOW-CONTRACTS.md) make recovery, ownership and state-transition details explicit before the corresponding implementation. The inventory contains **93 scope rows**, including conditional follow-ons; it is not a count of implemented features.

The [scope-to-issue map](SCOPE-ISSUES.json) assigns every row to one primary GitHub delivery issue. It records ownership, not a duplicate completion status.

## Delivery tracks

**F** foundation/shared core; **I** identity/account data; **E** emulators/preparation/saves; **C** Creator Studio; **O** companion/offline/continuity; **P** player/discovery/community/history; **X** platform qualification/accessibility/distribution. Tracks are dependency-ordered in the [roadmap](ROADMAP.md), not a commitment to implement every item in one release.

## Local library and collection

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| LIB-01 | Add local sources, enumerate files, fingerprint contents, retain scan issues and missing-file history. | F: first real slice. Originals are read-only; fingerprints do not prove RA identity. |
| LIB-02 | Identify exact RA game/system/set relationships and distinguish compatible, alternative-version, unknown, and unsupported files. | I: use rcheevos/authoritative data; no filename-only compatibility. |
| LIB-03 | Search, system/readiness and overlapping milestone filters, sorting, favorites, Play next, and grid/list/focus views with consistent earned badges. | F/P: each count names its scope. Category badges share shelf/system/search before category selection. Heading/repair totals remain whole-library, and shelf choices count active members. F0 folder/result counts retain their separate scopes. Filters survive route/view changes. See WF-03/09. |
| LIB-04 | Named manual shelves, notes, membership, ordering, rename/remove, and undo. | P: stable local identities; explicit export/import rather than pretend cross-device links. |
| LIB-05 | Smart shelves with editable rules, match previews, saved queries, and undo. | P: distinct ownership from manual shelves and shared themes. |
| LIB-06 | Archive/restore games while preserving earned history, plans, notes, saves and meaningful selection/focus. | P: hiding from suggestions is an independent preference. Empty Archive and filtered results have different recovery actions. |
| LIB-07 | Copy organizer across local, RomM, and prepared/travel sources, with per-device preferred copies. | I/E: actual source availability and lineage; no speculative merging. |
| LIB-08 | Revisions, regions, languages, translations, hacks, related editions, and parallel releases. | I: preserve distinct official identities; surface ambiguous matches for review. |
| LIB-09 | Multi-disc playlists, disc identity, missing/mismatched members, and save binding. | I/E: native path resolution and actual swap observation need adapter evidence. |
| LIB-10 | Home continuation, selected game, account record, current goal, next action, and return-to-project summary. | F/P/E/O: share the state-aware Play / Continue playing / Return to session / recovery action with Play. Use actual local play and matching checkpoint evidence. Keep View play plan secondary and empty Working on compact. See WF-10. |
| LIB-11 | Optional user-owned remote source: browse, download a selected game to play, and keep selected copies locally. | I/E/P: RomM is the first-provider recommendation; preserve metadata/transfer/local-byte distinctions. Qualified save sync follows local backup/restore/export. Conditional scope, not mandatory infrastructure or an immediate F1 gate; see WF-02. |

Sources: [prototype product](research/prototype/PRODUCT.md), [library iteration](research/prototype/docs/ITERATION-13-LIBRARY.md), iteration-14 appendices in the product record.

## Discovery and choosing a session

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| DIS-01 | Catalog search, alternate titles, system/set/game-type filters, and no-set games. | I/P: versioned source cache with freshness. |
| DIS-02 | Explainable recommendations by intent, time, goal, mode, readiness, shelf, and excluded/hidden entries. | P: deterministic filtering and user controls; no in-app AI requirement. |
| DIS-03 | A small deal of choices, previous choices, tunable preferences, and Play next. | P: the prototype's five-card count is a presentation choice, not a data limit. |
| DIS-04 | Before-you-commit comparisons of preparation, beat/complete/master estimates, sample counts, and missable guidance with aligned metrics. | I/P: population medians are not remaining time. Rarity is not difficulty. Unknown estimates stay unknown. |
| DIS-05 | Hubs/series atlas with release order and personal journey scope. | I/P: edition/subset identity stays separate; personal journey completion is not an official award. |
| DIS-06 | Read-only Want to Play import and local readiness/queue mapping. | I/P: honor endpoint privacy/access; local queueing does not mutate RA's list. |
| DIS-07 | No-set/development/request/revision watches and an actionable Inbox/changes briefing, including proposed-versus-released comparisons, affected goals, proposal follows and preserved-plan review. | I/P: a proposal cannot change the active run or become released metadata. Preserve spoiler choices and distinguish query-empty from no updates. Local follows, official requests and released state differ. See WF-04/09. |

Sources: [discovery report](research/prototype/docs/ITERATION-13-DISCOVERY.md), [community iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [player research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md).

## Compatibility, preparation, and launch

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| RUN-01 | A readiness explanation spanning file identity, earning eligibility, selected sets, emulator/build, required BIOS/support files, save compatibility/conflicts, account, mode, and initialization. | I/E: keep prerequisites distinct and unknowns explicit. A ready action can proceed after final checks, while mode/offline and other consequential choices retain review. See WF-10. |
| RUN-02 | Compatible alternative-copy/patch suggestions, recipe provenance, input/output integrity, and separate prepared outputs. | I/E: repair does not acquire replacement ROMs or overwrite originals; verify actual RA identity after preparation. An explicitly selected transfer from the user's own source is the separate LIB-11 workflow. |
| RUN-03 | Manual/batch/automatic preparation through one operation engine, receipts, recovery, and conflict-aware undo. | E: launched-game preparation is automatic within established policy; selected batches use one action and grouped exceptions. Preserve the same checks and do not undo newer user work. |
| RUN-04 | Emulator discovery, supported installation/setup, version-specific capabilities, account handoff, and launch profiles. | E/X: external emulators, RetroArch first then a standalone family; no universal automatic login or guessed config manipulation. |
| RUN-05 | Base/Bonus/Challenge/Specialty/Exclusive selection, dependencies, exclusions, account defaults and explicit per-game overrides. | I/E: requested sets differ from the sets actually loaded by the runtime; local selection does not prove an upstream preference write. |
| RUN-06 | Captured launch receipt, successful local initialization history, and account/identity/mode checks that support truthful continuation. | E/O: process launch or a connection does not establish RA tracking or a verified checkpoint. Bind successful play to game/copy/mode/session identity. See WF-10. |
| RUN-07 | Direct-session reconnect, login-expired and restart-required recovery, pending outcomes, idempotent confirmation, and a scoped session-return recap. | O: reconnect cannot clear a mode/identity reset requirement or award credit. Recap comparisons need the same session and scope. See WF-05/09. |
| RUN-08 | Encore replay of already-earned goals. | E/O/P: keep replay events, new pending unlocks, and server-confirmed awards separate; mode selection is independent. |
| RUN-09 | DLC, control overrides, single-button turbo, and evidence-capture setup guidance. | E/P: source-linked capability guidance, not a macro engine or arbitrary installer. |
| RUN-10 | Player compatibility-testing request, approved assignment, candidate patch/category/rationale, completion/mastery commitment, requirements and per-achievement test/retest handoff. | I/E/P: requests and completed local checklists are not official assignments or accepted hashes. Bind evidence to the assigned copy/environment; changed inputs stale it. Refresh current program rules; see WF-01. |

Sources: [audit implementation map](research/prototype/AUDIT-IMPLEMENTATION.md), [companion contract](research/prototype/docs/COMPANION-INTEGRATION-9.md), [iteration 13](research/prototype/docs/PROTOTYPE-ITERATION-13.md).

## Progress, plans, and player support

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| PLAY-01 | Independent Casual/Hardcore progress viewing, goal mode, and remembered launch preference with per-game overrides. | I/P: ask once, recommend Hardcore for supported online use, keep Casual available and preserve imported choices. Viewed progress, goal mode, requested launch and observed runtime mode remain independent. See WF-09. |
| PLAY-02 | Typed Beaten, Completed and Mastered milestones, overlapping filters/counters, game milestone detail, recent awards and retained history. | I/P: use official semantics/results. Separate dated awards from current set requirements and file readiness. Unknown subset data cannot borrow a base-set badge. Local percentages/checklists cannot grant awards. See WF-09. |
| PLAY-03 | Game page with Overview, Play plan, Achievements, Sets & Files, Progress, and Help, plus source-attributed contributor roles and official contributor handoff. | P: current goals and results lead into optional setup/detail. Use implemented surfaces without empty future navigation. Apply the current prototype interaction guidance. |
| PLAY-04 | Achievement inspector, goal-specific remaining work, earned/locked/missable/Working on filters, grid/list parity, notes, checklists and attributed progressive help. | I/P: Beat uses typed progression/win requirements, Complete uses Casual-inclusive progress and Master uses Hardcore. Satisfied goals offer Browse achievements. Help reveals need real sources. Local planning never awards achievements. See WF-09. |
| PLAY-05 | Personal finish goals including Beat/Complete/Master, personal targets and exploration, Active/Paused/Satisfied status, shared Working on, Where I left off/My next step and wrap-up history. | P: Home, game, plan, Finder and Companion use the same membership/order/focus/notes/checklist owner. Removing an objective preserves its note. Personal status differs from official milestones and detected location. See WF-09/10. |
| PLAY-06 | Chapter/run plans, optional goal order, briefing acknowledgements, spoiler-level review and retained drafts on save failure. | P: selection/copy changes can stale acknowledgements. Adding stages/journal preserves the existing finish goal and ordered objectives. Retry must not duplicate wrap-up history. Missing missable flags cannot guarantee safety. See WF-09. |
| PLAY-07 | Cross-library goal finder and saved searches with community tip/report/comment context and shared Working on actions. | I/P: show actual source/freshness and deliberate reveals, without placeholder counts in real accounts. Preserve notes and disclosure through the shared owner. See WF-09. |
| PLAY-08 | Classify trigger, sync, incorrect-award, compatibility, runtime, metadata, typing, and conduct problems. | I/P: retain captured-session context or explicitly say none exists. |
| PLAY-09 | Manual-unlock request preparer, proof links, official IDs, mode/cause/type, missing requirements, and export. | P: preparing a draft does not validate proof, send a message, or grant an unlock. |
| PLAY-10 | Account capabilities, prominently displayed Hardcore points, separately labeled Casual points, sourced RetroPoints, and official recovery/conduct/rank/request handoffs. | I/P: account scores come from attributed profile snapshots, never partial library totals or pending outcomes. Tracked/untracked/social visibility remain separate from authentication and earning. Unsupported fields stay unavailable. See WF-09. |

Sources: [audit map](research/prototype/AUDIT-IMPLEMENTATION.md), [player research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md), [community previews](research/prototype/docs/PROTOTYPE-ITERATION-12.md).

Live-data follow-ons remain conditional on supported official endpoints: sourced rarity/RetroPoints, official unlock dates, achievement comments/change history, and profile/system summaries. The current prototype contains authored examples with explicit sample labels. Production feeds need actual source authority, freshness and privacy handling. Unsupported fields stay unavailable and do not become new initial-launch gates. See [WF-03](WORKFLOW-CONTRACTS.md#wf-03--player-counts-preferences-and-attributed-context) and [WF-09](WORKFLOW-CONTRACTS.md#wf-09--achievement-identity-goals-and-session-recaps).

## Companion, offline play, and continuity

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| OFF-01 | Native companion pairing, limited observation scopes, session identity/sequence, freshness, wake/reconnect handling. | O: reuse only supported observations; stale/unsupported fields stay unknown. |
| OFF-02 | Optional focused companion/overlay with shared Working on goals, notes, disclosure and a clear tracking panel. | O/X: browser window and OS overlay are separate capabilities. Reuse the personal-plan owner and exact session context. See WF-05/09. |
| OFF-03 | RAOfflineProxy detection, capability/status read, supported preparation, explicit Casual route, and lifecycle controls. | O/X: Android provider and desktop CLI differ; no invented dashboard HTTP API. |
| OFF-04 | Offline cache provenance by game/hash/account/device/settings/revision and last refresh. | O: queued/preparing/ready/stale/blocked differ; aggregate status may be insufficient for per-game readiness. |
| OFF-05 | Durable pending awards with correlated accepted/already-recorded/auth/blocked/stale outcomes. | O: local queued acknowledgement and a falling queue count do not prove remote acceptance. |
| OFF-06 | Restore direct emulator routing after proxy use, with interruption recovery and observed verification. | E/O: failure stays visible and blocks the direct transition; never upgrade proxy awards to Hardcore. |
| OFF-07 | Travel packs combining games, saves, notes, pinned guide revisions, cache readiness, and unresolved awards. | O/P: changed inputs invalidate preparation review; imported packs get a separate identity and cannot inherit readiness or adoption authority. See WF-06. |
| OFF-08 | Preserved departure snapshot, return comparison, and a self-contained travel reference export for offline reading. | O/P: default spoiler-free with explicit personal-note inclusion and draft state. Reference files are distinct from game/save transfer and runtime authority. See WF-06. |
| SAVE-01 | Save provenance and history: account, file/hash, emulator/core/build, mode, lineage, known/unknown context. | E: save states, in-game progress, and site awards are separate. |
| SAVE-02 | Separate Casual practice copies with attempt notes and preservation of the original return path. | E/P: practice cannot upgrade save history to Hardcore. |
| SAVE-03 | Device handoff, save comparison, keep-both default, destination backup, format compatibility, and transfer receipt; later qualified prelaunch comparison/post-session upload for opted-in providers. | E/O/X: local backup/restore/export precedes broad sync; copied files and verified usable saves are different outcomes. See WF-02. |
| SAVE-04 | Workspace export/backup, restore comparison, conflict handling, and undo. | F/P: migrations and real persisted content must be verified; no silent destructive restore. |

Sources: [proxy research](research/prototype/RAOFFLINEPROXY-INTEGRATION.md), [companion implementation](research/prototype/native-companion/README.md), [continuity research](research/prototype/docs/COMMUNITY-RESEARCH-CONTINUITY-8.md), [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [iteration 11](research/prototype/docs/PROTOTYPE-ITERATION-11.md).

## Guides, shared themes, and community

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| COM-01 | Credited, source-linked before-play guides with spoiler levels, local authoring, and immutable published revisions. | P: authenticity/accuracy remain attributed, not inferred from import. |
| COM-02 | Revision comparison and explicit adoption, optional ordering, preserving personal notes/checklists/focus and earlier plans. | P: new publication cannot silently move a user's pin. |
| COM-03 | Play-along themes/events linked to personal shelves, plans, and travel packs. | P: missing games remain visible without becoming installed or compatible. |
| COM-04 | Shared collection revisions and conflict-aware import/export, preserving private collection participation, personal order/additions and manual removals; deleted-shelf recreation. | P: shared removals require reconciliation, deleted shelves do not delete participation, and public packages exclude private work. See WF-07. |
| COM-05 | Friends, common games, exact game/set/mode comparison filters, and adding objectives to shared Working on. | I/P: local follow previews are not real account changes. Respect privacy, freshness, Blind and quiet preferences. See WF-09. |
| COM-06 | Personal/friend/rank score targets with distinct attempt, cancel, pending, and confirmed states. | I/O/P: only supported runtime/server evidence confirms official results. A result beating a saved reference cannot invent a new rank from a partial table. See WF-09. |
| COM-07 | Local/online play-together preparation with player/controller/account/copy/mode checks. | E/P: show actual title and mode restrictions; no blanket multiplayer Hardcore promise. |
| COM-08 | Event objectives, deadlines, eligibility, pinned goals, and submission checklist. | I/P: dated source events are not assumed open; draft checklist is not an event submission. |

Sources: [play hub iteration](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [community iteration](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [community research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md).

## History, memories, and comfort

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| HIST-01 | Calendar/day stories, selectable time ranges, unlock/session/milestone/return context and scoped session-end snapshots. | I/P: unlock timestamps cannot establish measured playtime. Session comparisons need matching scope and identity. Offline snapshots link separately to current outcomes. See WF-09. |
| HIST-02 | Memories gallery with spoiler controls, image import, notes, favorites, viewer/zoom, and share preview. | P/X: native capture is a separate adapter; imports remain private by default. |
| HIST-03 | Personal recap with selected highlights, title/note, quiet numbers, preview and export, plus inline session-return summaries. | P/O: exporting is not publishing. Session outcomes keep confirmed/pending/already-recorded/auth/rejected/failed/unavailable distinct. Preserve the source and baseline. See WF-09. |
| HIST-04 | Point history separating earned points, retained award history, adjustments, and added/changed/removed set requirements. | I/P: account profile totals and current set requirements have separate sources. Current set totals cannot replace historical credit or invent award dates. Label incomplete feeds. See WF-09. |
| UX-01 | Notification Studio presets, placement/size, badge/text/sound, challenge/measured/leaderboard controls, and saved profiles with explicit game/device scope and inheritance. | E/O/P: show effective precedence. Actual emulator configuration requires a supported adapter. Retry replaces obsolete operation errors, and dismissal preserves unresolved evidence. Display suppression cannot disable required runtime services. See WF-03/05/09. |
| UX-02 | Recording-safe areas, dialogue avoidance, conflict review, and low-pressure percentage/rank/rarity controls. | P: display preferences do not change account tracking or rules. |
| UX-03 | Global blind first playthrough plus deliberate per-item reveals, including accessible names. | P: enabling Blind closes already-open disclosures across consumers; imported plans clear reveals/briefing acknowledgements while preserving prior local plans. Normal guide adoption preserves local choices. See WF-04. |
| UX-04 | Handheld presentation with larger controls, controller navigation/glyphs/focus, text/density/contrast/motion preferences and the shared light/dark palette. | F/X/P: early controller browsing, game selection and launch. Keep the primary task reachable on narrow screens. Physical-controller/device testing remains separate evidence. Television presentation can follow later. |
| UX-05 | Keyboard navigation, screen-reader labels, reduced motion, responsive layouts, meaningful route/stage focus, field-specific errors and accurate empty/loading/failure states. | F/X: apply across delivered sections. Preserve input and unsaved drafts, distinguish failed reads from empty results, and confirm saving only after success. Background completion must not steal focus. Existing focused checks apply. |
| UX-06 | Deep-link continuity, search/palette, safe recovery for missing local IDs, clear current location and focus restoration after navigation or recovery. | F/P: preserve active collection/filter/view context and usable mobile search. URLs identify local content without transferring private bytes or authority. |

Sources: [history report](research/prototype/docs/ITERATION-13-HISTORY.md), [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [iteration 13](research/prototype/docs/PROTOTYPE-ITERATION-13.md), [iteration 14 product appendix](research/prototype/PRODUCT.md#iteration-14--launcher-cleanup-and-polish).

## Interaction quality across sections

The [v24 alignment record](PROTOTYPE-ALIGNMENT.md) covers Home, Library, all six game tabs, Achievements, Play, Discover, Community, setup/recovery, Companion/offline, Studio, Documentation and Settings. Apply its interaction guidance as each existing scope owner delivers a screen. Keep the primary task and results ahead of optional detail, and size empty states to the recovery they offer. Use the [shared design](../DESIGN.md), [writing guidance](WRITING-GUIDANCE.md) and official [glossary](../GLOSSARY.md).

Preserve meaningful focus on navigation and workflow changes, inline field errors, entered data, honest persistence outcomes and query-specific empty states. Ordinary layouts must remain usable at narrow widths and with increased text spacing. True two-dimensional comparisons can use named local scrolling regions. Source-based status and spoiler rules apply to accessible labels as well as visible content. These requirements refine UX-04/05/06 and each affected feature. They do not create another release gate or an exhaustive screen/device test matrix.

## Creator Studio: Plan → Build → Test → Review → Release handoff → Maintain

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| STU-01 | Multiple projects, autosave, migrations, separate imported projects, revision history, and portable project packages. | F/C: imports preserve original sources and clear unverified trust. |
| STU-02 | Project overview/attention queue deriving scope gaps, evidence freshness, reviews, maintenance, and next actions. | C: viewing a summary cannot create evidence or touch project timestamps. |
| STU-03 | Set plan with game/system/set identity, concepts, types, points, effort, routes, modes, endings, and open questions. | C: scoring/balance judgment stays editable; no invented total cap or arbitrary pass score. |
| STU-04 | Claim/role/author/maintainer context and externally sourced approvals. | I/C: local labels do not reserve games or prove permission. |
| STU-05 | Set quality: coverage mapping, content review, missing references, hash/language/save-slot evidence, change plan. | C: design category differs from official achievement type; heuristic findings differ from blocking policy. |
| STU-06 | Permitted native RACache/source-bundle import, original decoded text/IDs, upstream/local diff, proposals, and preserved-source export. | C: initial Studio uses user-authored/permitted sources; public metadata is not permission to reuse published logic. Real serialization/round-trip support is explicit and unknown syntax survives. |
| STU-07 | Achievement authoring with supported real runtime semantics and feature-version requirements. | C: canonical rcheevos/tool integration; the old educational evaluator is not production-equivalent. |
| STU-08 | Memory notes/search/history/bookmarks, provenance, pointers/endianness, dependency coverage, and conflict proposals. | C/O: synthetic snapshots versus live memory are labeled; shared notes need official authority. |
| STU-09 | Test bench with traces, fixture cases, initial state, expected/observed results, unsupported diagnostics, and retest invalidation. | C: preserve pass/fail/not-run/stale plus hash/runtime/environment/revision. |
| STU-10 | Rich Presence editing, contexts, lookups/formats, fallback/privacy review, and real validation/tool handoff. | C: raw script export does not mean compiled/validated. |
| STU-11 | Leaderboard Start/Cancel/Submit/Value lifecycle, formatting, replay, and change-impact comparisons. | C/O: expression evaluation, signal demonstrations, and real score submission are distinct. |
| STU-12 | Native creator session linking draft to supported tool/runtime, differences, notes, observations, and captured report. | C/O/X: selected project context and tested integration required; no pretend live session. |
| STU-13 | Separate plan approval, readiness/code review, AutoCR findings, revision-bound evidence, and release snapshots. | I/C: current source requirements drive handoff; a URL alone cannot authenticate approval. |
| STU-14 | Player-facing release preview, selection/order, attributed request drafts, export, and official management handoff. | C: no silent promotion, claim completion, announcement, or messaging. |
| STU-15 | Maintenance cases with reporter/runtime/hash context, before/proposed definitions, reproduction, false-trigger and legitimate-completion evidence. | C: a Fix handoff needs current evidence; removed/changed evidence invalidates it. |
| STU-16 | Set-wide refactor/maintainership review packets and leaderboard revision explanations. | C: ownership and community processes remain explicit. |
| STU-17 | Assets & credits: badge/icon/banner/cover/title/gameplay/completion slots, provenance, permissions, spoiler/capture context. | C: dimensional/local-duplicate checks cannot certify rights, global uniqueness, or official approval. |
| STU-18 | Separate original authorship, maintainership, contribution roles, and disclosure fields. | C: local credit proposals are not official assignments. No in-app AI creation feature. |
| STU-19 | Source-linked newcomer/developer pathway, role-aware next steps, bounded Logic lab concepts and native test-plan learning. | C: illustrative practice differs from real-set development; local roles cannot grant permission/graduation, and teaching models do not certify native semantics. See WF-08. |

Sources: [Studio research](research/prototype/CREATOR-STUDIO-RESEARCH.md), [official audit mapping](research/prototype/AUDIT-IMPLEMENTATION.md), [Studio continuity](research/prototype/docs/CONNECTED-WORKSPACES-ITERATION-7.md), [iteration 12 creator additions](research/prototype/docs/PROTOTYPE-ITERATION-12.md).

Retain the native capability separation in [WF-05](WORKFLOW-CONTRACTS.md#wf-05--companion-and-native-capability-boundaries) and distinct check/review categories, negative-case evidence and plan-versus-implementation invalidation in [WF-08](WORKFLOW-CONTRACTS.md#wf-08--creator-entry-learning-and-evidence). These are behavior contracts, not a requirement to duplicate the prototype's panel layout.

## Documentation, data ownership, and release

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| DOC-01 | Searchable official-source guide index, saved guides, compact reader/Back/Save navigation, player/creator/support/contribution paths, exact source revisions and related actions. | F/I/P/C: WIP/orphaned/dated-event sources retain their status. Historical snapshots are not live mirrors. Search recovery preserves the intended reader context. |
| DOC-02 | Reviewed source/export ledger, conflict/precedence notes, and dynamic refresh of relevant upstream guidance. | I: preserve changes for review; no claim all policy can be automated. |
| DOC-03 | Previewable diagnostic/support export with selected context and redaction. | F/E/O: no background telemetry or accidental secrets/path export. |
| DOC-04 | Settings with focused section navigation, data export/import, workspace backup, migration recovery and scoped reset. | F/P: private data remains local and destructive choices are explicit. Failed writes retain input without claiming durable success. |
| DOC-05 | Dependency/adapter update tooling, deterministic fixtures, provenance and platform support matrix. | F/X: changes are reviewed and tested; no paid hosted runner assumption. |
| DOC-06 | Direct distribution, update integrity, release notes, third-party notices, and platform qualification. | X: GPL-3.0-or-later is selected; signing, hosting, channel, and bundled-dependency qualification remain explicit where unresolved. |

## What is intentionally outside the product promise

No ROM/BIOS distribution, arbitrary game downloads, unconditional patch success, universal emulator credential injection, in-app AI, hidden analytics, fabricated compatibility, automatic authority over claims/reviews/moderation, or public publishing from an unreviewed local draft. Broad scope is a roadmap, not a certification that every native platform feature is already available.
