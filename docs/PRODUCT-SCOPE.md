# Product scope and prototype traceability

This inventory carries forward the agreed product scope. **A row is not a claim of shipped native functionality.** The public starting point is the **F0 preparatory slice**, not completion of the [original production foundation](PLANNING-ADHERENCE.md#original-foundation-acceptance). [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) own live completion status; [IMPLEMENTATION-STATUS.md](IMPLEMENTATION-STATUS.md) records the dated bootstrap evidence. Retain every scope ID when grouping implementation work into issues and check the linked code and verification before claiming delivery.

The full historical details are retained in the [prototype archive](research/prototype/ARCHIVE.md), especially [PRODUCT.md](research/prototype/PRODUCT.md), [AUDIT-IMPLEMENTATION.md](research/prototype/AUDIT-IMPLEMENTATION.md), and the iteration 11–14 reports. Later native designs may improve the workflow without dropping the underlying need or misrepresenting source authority.

The [conversation audit](CONVERSATION-AUDIT.md) reconciles the visible requests and recovered source material. [Retained workflow contracts](WORKFLOW-CONTRACTS.md) make recovery, ownership and state-transition details explicit before the corresponding implementation. The inventory contains **93 scope rows**, including conditional follow-ons; it is not a count of implemented features.

The [scope-to-issue map](SCOPE-ISSUES.json) assigns every row to one primary GitHub delivery issue. It records ownership, not a duplicate completion status.

## Delivery tracks

**F** foundation/shared core; **I** identity/account data; **E** emulators/preparation/saves; **C** Creator Studio; **O** companion/offline/continuity; **P** player/discovery/community/history; **X** platform qualification/accessibility/distribution. Tracks are dependency-ordered in the [roadmap](ROADMAP.md), not a commitment to implement every item in one release.

## Local library and collection

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| LIB-01 | Add local sources, enumerate files, fingerprint contents, retain scan issues and missing-file history. | F: first real slice. Originals are read-only; fingerprints do not prove RA identity. |
| LIB-02 | Identify exact RA game/system/set relationships and distinguish compatible, alternative-version, unknown, and unsupported files. | I: use rcheevos/authoritative data; no filename-only compatibility. |
| LIB-03 | Search, system/readiness filters, sorting, favorites, Play next, and grid/list/focus views. | F/P: each count names its scope; category badges share shelf/system/search before category selection, heading/repair totals remain whole-library, and shelf choices count active members. F0 folder/result counts retain their separate scopes. See WF-03. |
| LIB-04 | Named manual shelves, notes, membership, ordering, rename/remove, and undo. | P: stable local identities; explicit export/import rather than pretend cross-device links. |
| LIB-05 | Smart shelves with editable rules, match previews, saved queries, and undo. | P: distinct ownership from manual shelves and shared themes. |
| LIB-06 | Archive/restore games while preserving earned history, plans, notes, and saves. | P: hiding from suggestions is an independent preference. |
| LIB-07 | Copy organizer across local, RomM, and prepared/travel sources, with per-device preferred copies. | I/E: actual source availability and lineage; no speculative merging. |
| LIB-08 | Revisions, regions, languages, translations, hacks, related editions, and parallel releases. | I: preserve distinct official identities; surface ambiguous matches for review. |
| LIB-09 | Multi-disc playlists, disc identity, missing/mismatched members, and save binding. | I/E: native path resolution and actual swap observation need adapter evidence. |
| LIB-10 | Home continuation, selected game, current work, next action, and return-to-project summary. | F/P: derive from live local owners, not fixed sample metrics. |
| LIB-11 | Optional user-owned remote source: browse, download a selected game to play, and keep selected copies locally. | I/E/P: RomM is the first-provider recommendation; preserve metadata/transfer/local-byte distinctions. Qualified save sync follows local backup/restore/export. Conditional scope, not mandatory infrastructure or an immediate F1 gate; see WF-02. |

Sources: [prototype product](research/prototype/PRODUCT.md), [library iteration](research/prototype/docs/ITERATION-13-LIBRARY.md), iteration-14 appendices in the product record.

## Discovery and choosing a session

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| DIS-01 | Catalog search, alternate titles, system/set/game-type filters, and no-set games. | I/P: versioned source cache with freshness. |
| DIS-02 | Explainable recommendations by intent, time, goal, mode, readiness, shelf, and excluded/hidden entries. | P: deterministic filtering and user controls; no in-app AI requirement. |
| DIS-03 | A small deal of choices, previous choices, tunable preferences, and Play next. | P: the prototype's five-card count is a presentation choice, not a data limit. |
| DIS-04 | Before-you-commit comparisons of preparation, beat/complete/master estimates, sample counts, and missable guidance. | I/P: population medians are not remaining time; rarity is not difficulty. Unknown estimates stay unknown. |
| DIS-05 | Hubs/series atlas with release order and personal journey scope. | I/P: edition/subset identity stays separate; personal journey completion is not an official award. |
| DIS-06 | Read-only Want to Play import and local readiness/queue mapping. | I/P: honor endpoint privacy/access; local queueing does not mutate RA's list. |
| DIS-07 | No-set/development/request/revision watches and an actionable Inbox/changes briefing, including proposed-versus-released comparisons, affected goals, proposal follows and preserved-plan review. | I/P: a proposal cannot change the active run or become released metadata. Preserve spoiler choices; local follows, official requests and released state differ. See WF-04. |

Sources: [discovery report](research/prototype/docs/ITERATION-13-DISCOVERY.md), [community iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [player research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md).

## Compatibility, preparation, and launch

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| RUN-01 | A readiness explanation spanning file identity, earning eligibility, selected sets, emulator/build, required BIOS/support files, save compatibility/conflicts, account, mode, and initialization. | I/E: do not collapse these into one persisted green flag; inaccessible or unverified prerequisites stay explicit. |
| RUN-02 | Compatible alternative-copy/patch suggestions, recipe provenance, input/output integrity, and separate prepared outputs. | I/E: repair does not acquire replacement ROMs or overwrite originals; verify actual RA identity after preparation. An explicitly selected transfer from the user's own source is the separate LIB-11 workflow. |
| RUN-03 | Manual/batch/automatic preparation through one operation engine, receipts, recovery, and conflict-aware undo. | E: launched-game preparation is automatic within established policy; selected batches use one action and grouped exceptions. Preserve the same checks and do not undo newer user work. |
| RUN-04 | Emulator discovery, supported installation/setup, version-specific capabilities, account handoff, and launch profiles. | E/X: external emulators, RetroArch first then a standalone family; no universal automatic login or guessed config manipulation. |
| RUN-05 | Base/Bonus/Challenge/Specialty/Exclusive selection, dependencies, exclusions, account defaults and explicit per-game overrides. | I/E: requested sets differ from the sets actually loaded by the runtime; local selection does not prove an upstream preference write. |
| RUN-06 | Captured launch receipt and initialization/account/identity/mode checks. | E/O: process launch or a connection does not establish RA tracking. |
| RUN-07 | Direct-session reconnect, login-expired and restart-required recovery, pending outcomes, and idempotent confirmation. | O: a reconnect alone cannot clear a mode/identity reset requirement or award credit. |
| RUN-08 | Encore replay of already-earned goals. | E/O/P: keep replay events, new pending unlocks, and server-confirmed awards separate; mode selection is independent. |
| RUN-09 | DLC, control overrides, single-button turbo, and evidence-capture setup guidance. | E/P: source-linked capability guidance, not a macro engine or arbitrary installer. |
| RUN-10 | Player compatibility-testing request, approved assignment, candidate patch/category/rationale, completion/mastery commitment, requirements and per-achievement test/retest handoff. | I/E/P: requests and completed local checklists are not official assignments or accepted hashes. Bind evidence to the assigned copy/environment; changed inputs stale it. Refresh current program rules; see WF-01. |

Sources: [audit implementation map](research/prototype/AUDIT-IMPLEMENTATION.md), [companion contract](research/prototype/docs/COMPANION-INTEGRATION-9.md), [iteration 13](research/prototype/docs/PROTOTYPE-ITERATION-13.md).

## Progress, plans, and player support

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| PLAY-01 | Independent Casual/Hardcore progress viewing and remembered launch preference with per-game overrides. | I/P: ask once; recommend Hardcore for supported online use, keep Casual available, preserve imported choices, and distinguish observed session mode. |
| PLAY-02 | Typed Beaten, Completed, and Mastered milestones with history and a showcase of game awards. | I/P: use official semantics/results; completion percentage alone cannot establish Beaten. |
| PLAY-03 | Game page with Overview, Play plan, Achievements, Sets & Files, Progress, and Help; source-attributed contributor roles and official contributor handoff. | P: use current implemented surfaces rather than empty navigation to future features. |
| PLAY-04 | Achievement inspector, earned/locked/missable/pinned filters, grid/list parity, notes, and checklists. | I/P: local planning never awards achievements. |
| PLAY-05 | Personal finish goals; Active/Paused/Satisfied status; focused goals; Where I left off/My next step and wrap-up history. | P: personal status is independent of official milestones and detected location. |
| PLAY-06 | Chapter/run plans, optional goal order, briefing acknowledgements, and spoiler-level review. | P: selection/copy changes can stale acknowledgements; no claim that missing missable flags guarantee safety. |
| PLAY-07 | Cross-library goal finder and saved searches with community tip/report/comment context. | I/P: show actual source/freshness, not placeholder counts in real accounts. |
| PLAY-08 | Classify trigger, sync, incorrect-award, compatibility, runtime, metadata, typing, and conduct problems. | I/P: retain captured-session context or explicitly say none exists. |
| PLAY-09 | Manual-unlock request preparer, proof links, official IDs, mode/cause/type, missing requirements, and export. | P: preparing a draft does not validate proof, send a message, or grant an unlock. |
| PLAY-10 | Account capabilities and official handoffs for recovery, conduct, rankings, and requests. | I/P: tracked/untracked/social visibility are separate from authentication and earning. |

Sources: [audit map](research/prototype/AUDIT-IMPLEMENTATION.md), [player research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md), [community previews](research/prototype/docs/PROTOTYPE-ITERATION-12.md).

Previously recorded live-data follow-ons remain conditional on supported official endpoints: sourced rarity/RetroPoints, official unlock dates, achievement comments/change history, and profile/system summaries. Freshness, privacy and incomplete coverage remain visible. They are not populated prototype data or new initial-launch gates; see [WF-03](WORKFLOW-CONTRACTS.md#wf-03--player-counts-preferences-and-attributed-context).

## Companion, offline play, and continuity

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| OFF-01 | Native companion pairing, limited observation scopes, session identity/sequence, freshness, wake/reconnect handling. | O: reuse only supported observations; stale/unsupported fields stay unknown. |
| OFF-02 | Optional focused companion/overlay with personal goals and a clear tracking panel. | O/X: browser window and OS overlay are separate capabilities. |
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
| COM-05 | Friends, common games, comparison filters, and pins into the personal goal owner. | I/P: local follow previews are not real account changes. |
| COM-06 | Personal/friend/rank score targets with distinct attempt, cancel, pending, and confirmed states. | I/O/P: only supported runtime/server evidence can confirm official leaderboard results. |
| COM-07 | Local/online play-together preparation with player/controller/account/copy/mode checks. | E/P: show actual title and mode restrictions; no blanket multiplayer Hardcore promise. |
| COM-08 | Event objectives, deadlines, eligibility, pinned goals, and submission checklist. | I/P: dated source events are not assumed open; draft checklist is not an event submission. |

Sources: [play hub iteration](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [community iteration](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [community research](research/prototype/docs/COMMUNITY-RESEARCH-PLAYERS-8.md).

## History, memories, and comfort

| ID | Capability to retain | Delivery and boundary |
| --- | --- | --- |
| HIST-01 | Calendar/day stories, selectable time ranges, unlock/session/milestone/return context. | I/P: unlock timestamps cannot be transformed into measured playtime. |
| HIST-02 | Memories gallery with spoiler controls, image import, notes, favorites, viewer/zoom, and share preview. | P/X: native capture is a separate adapter; imports remain private by default. |
| HIST-03 | Personal recap with selected highlights, title/note, quiet numbers, preview, and export. | P: exporting is not publishing. |
| HIST-04 | Point history separating earned points, retained history, adjustments, and set changes. | I/P: current set totals are not necessarily the account's full historical credit; incomplete feeds must be labeled. |
| UX-01 | Notification Studio presets, placement/size, badge/text/sound, challenge/measured/leaderboard controls, and saved profiles with explicit game/device scope and inheritance. | E/O/P: show effective precedence; actual emulator configuration requires a supported adapter. Display suppression must not disable required runtime services. See WF-03/05. |
| UX-02 | Recording-safe areas, dialogue avoidance, conflict review, and low-pressure percentage/rank/rarity controls. | P: display preferences do not change account tracking or rules. |
| UX-03 | Global blind first playthrough plus deliberate per-item reveals, including accessible names. | P: enabling Blind closes already-open disclosures across consumers; imported plans clear reveals/briefing acknowledgements while preserving prior local plans. Normal guide adoption preserves local choices. See WF-04. |
| UX-04 | Handheld presentation with larger controls, controller navigation/glyphs/focus, text/density/contrast/motion preferences. | F/X/P: early controller browsing, game selection, and launch; physical-controller/device testing remain separate evidence. Television presentation can follow later. |
| UX-05 | Keyboard navigation, screen-reader labels, reduced motion, responsive layouts, and resilient empty/error states. | F/X: continuous implementation concern, not a final decorative phase. |
| UX-06 | Deep-link continuity, search/palette, safe recovery for missing local IDs, and clear current location. | F/P: URLs identify local content but do not transfer its private bytes or authorization. |

Sources: [history report](research/prototype/docs/ITERATION-13-HISTORY.md), [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [iteration 13](research/prototype/docs/PROTOTYPE-ITERATION-13.md), [iteration 14 product appendix](research/prototype/PRODUCT.md#iteration-14--launcher-cleanup-and-polish).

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
| DOC-01 | Searchable official-source guide index, saved guides, player/creator/support/contribution paths, exact source revisions and related actions. | F/I/P/C: WIP/orphaned/dated-event sources retain their status; historical snapshots are not live mirrors. |
| DOC-02 | Reviewed source/export ledger, conflict/precedence notes, and dynamic refresh of relevant upstream guidance. | I: preserve changes for review; no claim all policy can be automated. |
| DOC-03 | Previewable diagnostic/support export with selected context and redaction. | F/E/O: no background telemetry or accidental secrets/path export. |
| DOC-04 | Settings, data export/import, workspace backup, migration recovery, and scoped reset. | F/P: private data remains local; destructive choices are explicit. |
| DOC-05 | Dependency/adapter update tooling, deterministic fixtures, provenance and platform support matrix. | F/X: changes are reviewed and tested; no paid hosted runner assumption. |
| DOC-06 | Direct distribution, update integrity, release notes, third-party notices, and platform qualification. | X: GPL-3.0-or-later is selected; signing, hosting, channel, and bundled-dependency qualification remain explicit where unresolved. |

## What is intentionally outside the product promise

No ROM/BIOS distribution, arbitrary game downloads, unconditional patch success, universal emulator credential injection, in-app AI, hidden analytics, fabricated compatibility, automatic authority over claims/reviews/moderation, or public publishing from an unreviewed local draft. Broad scope is a roadmap, not a certification that every native platform feature is already available.
