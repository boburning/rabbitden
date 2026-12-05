# Prototype alignment

The implementation reference is **published prototype version 28**, source `759f13e9f3e9059671a8dd34a217ef7e76fdbb3b`, verified on **December 4, 2026 (America/New_York)**. Preserve its accepted player workflows and interaction rules when implementing the [product scope](PRODUCT-SCOPE.md). The [roadmap](ROADMAP.md) defines dependencies and acceptance. [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) own live priorities, blockers and delivery status.

This is a dated audit and requirement reference. It adds no competing completion checklist. All **93 existing scope IDs** remain assigned through [SCOPE-ISSUES.json](SCOPE-ISSUES.json), including requirements whose presentation changed little after version 14.

## Audited sources

| Source                                                                                                               | Exact boundary                                                                                                     |
| -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| [Current prototype](https://retroachievements-hub-concept.boburning.chatgpt.site)                                    | Published version 28, source `759f13e9f3e9059671a8dd34a217ef7e76fdbb3b`                                            |
| [Version 28 supplement](research/prototype/v28/ARCHIVE.md) | Original catalog/API, game-page and UX references, completed surface contract, verification and review reports. |
| [Version 26 supplement](research/prototype/v26/ARCHIVE.md)                                                           | Original game-type/set/preparation and play-flow reports, verification and bounded Impeccable review.              |
| [Earlier prototype archive](research/prototype/ARCHIVE.md)                                                           | Version 14, source `32cffdea331302570df415fc1fb95d39a089d797`                                                      |
| [Version 24 supplement](research/prototype/v24/ARCHIVE.md)                                                           | Selected original reports and review evidence. Earlier archive files retain their original wording and provenance. |
| [Application audit baseline](https://github.com/boburning/rabbitden/commit/7efe4329e56220f4dee4191c3b40a71f3972ab7f) | Repository main at `7efe4329e56220f4dee4191c3b40a71f3972ab7f`                                                      |

The December 3 audit compared source, retained reports, application boundaries and issue ownership at the application baseline above. The December 4 updates reconcile v25/v26 preparation and v27/v28 catalog usability requirements, and verify the published prototype reference. These updates do not replace that historical application audit or rerun its implementation checks. The prototype's browser reviews belong to their named revisions and tested states. Native acceptance remains with the owning issues.

The main source reports are the [achievement frontend iteration](research/prototype/v24/docs/ACHIEVEMENT-FRONTENDS-ITERATION-15.md), [copy pass](research/prototype/v24/docs/HUMANIZER-COPY-PASS.md), [interaction audit](research/prototype/v24/docs/UI-UX-DOCUMENTATION-AUDIT.md), [whole-prototype visual review](research/prototype/v24/docs/WHOLE-PROTOTYPE-VISUAL-REVIEW.md) and [continuation](research/prototype/v24/docs/UI-UX-CONTINUATION-2026-12-03.md). The last report includes the approved state-aware Home refinement. Version 24 preserves that refinement together with the later achievement presentation, as recorded in its [integration review](research/prototype/v24/.impeccable/review/achievement-identity/integration-review.md).

## Discover, Library and shared game pages in versions 27 and 28

Version 27 extends the RA directory and game page with local Library membership and the existing play/preparation workflows. Version 28 refines their hierarchy, labels, filtering and phone presentation. The [API feasibility audit](research/prototype/v28/docs/RETROACHIEVEMENTS-CATALOG-API.md), [game-page rationale](research/prototype/v28/docs/CATALOG-GAME-DESIGN.md) and [UX reference review](research/prototype/v28/docs/CATALOG-UX-REFERENCES.md) preserve the source evidence. [WF-12](WORKFLOW-CONTRACTS.md#wf-12--catalog-browsing-library-membership-and-shared-game-pages) is the durable interaction contract.

| Area | Accepted behavior | Existing owners |
| --- | --- | --- |
| Shared game identity | Open the same RA-ID game page from Discover, Library, search, subsets and hubs. Membership and local files do not determine the URL. Preserve the browsed set through section navigation and restore the preceding catalog query on Back. Unavailable identities complete an accessible recovery view. | #11, #28, #29; LIB-02/08, DIS-01, UX-06, PLAY-03 |
| Independent Library membership | Opening a game never adds it. Save a game before a file exists. In library opens explicit options, removal preserves files, notes, plans and progress, and Undo restores membership. Keep Library, Play next and RA Want to Play distinct. Failed writes cannot report saved success. | #28, #32; LIB-03/04/06, DIS-06 |
| Catalog capability | Retain title/alternate-title/RA-ID search, multi-system and multi-type filters, Base/Subsets/All, achievement availability, exact/at-least progress, optional columns, sortable facts, paging and random choice from the complete result. Keep no-set games discoverable and label game versus set counts. Readiness, local membership and set-role filters extend these controls. | #11, #12, #28, #32; DIS-01, PLAY-02, LIB-03/05 |
| Query and API authority | Use complete indexed coverage for global search, filters, counts and derived sorting. Show incomplete, stale and failed coverage. V2 game tags and the core-set player denominator are missing from the audited public contract. Do not infer official types from title prefixes or mastery percentages from game players. Preserve unknowns and RA handoffs. | #11 with #9; LIB-02/08, DIS-01 |
| Progress semantics | Join current game/set progress with retained awards. None and Some inspect either-mode unlocks. Exact and at-least award tiers, revised completion and RA's Not Yet predicate retain their audited semantics. Current counts, award dates, Casual/Hardcore and additional-set progress remain separate. | #12, #28, #29, #35; PLAY-01/02/10, HIST-01/04 |
| Common catalog actions | Search, Filters and results lead. One inline panel applies choices immediately. Chips and counts remain visible when it closes. Clear filters preserves sort, direction, page size, columns, view and collection scope. Show results and Close restore useful focus. | #28, #32, #21; LIB-03/05, UX-04/05/06 |
| Returning to play | Library defaults to actual recent initialized play and shows personal progress with a specific next action. Manual shelves retain authored order unless explicitly sorted. Reuse the existing readiness/continuation owner for Review patch, Check game file, Restore connection and eligible Play/Continue actions. | #28 with #15/#16/#24/#35; LIB-10, RUN-01/06, SAVE-01 |
| Game | Achievements, Leaderboards, Community, About, Play plan, Sets & Files, Progress & awards and Help & reports. Keep shared identity, selected-set continuity, source-attributed credits and support context. | PLAY-03 through PLAY-09, RUN-05, LIB-07 through LIB-09, COM-06, HIST-01/04: #29/#33/#12/#16/#11/#34/#35 |
| Leaderboards and community | Distinguish competition rankings, top achievers, recent masters and personal progress. Preserve rank scope and freshness. Use supported comment/award/distribution reads and official destinations for unsupported writes or complete credits. Retain no-set/request and contributor handoffs. | #34, #35, #32 with #11/#12/#29/#33; COM-06, HIST-01/04, DIS-07 |
| Narrow layouts and navigation | Adapt comparison rows into readable game entries. Keep all eight game sections in the phone selector, and reuse global search/Done. Maintain touch targets, visible focus and 320px reflow without hiding overflow. Legacy view state must not disable visible navigation. | #21 with #28/#29/#32; UX-04/05/06 |

The reviewed 390 × 844 prototype views show two complete Discover entries, one complete Library entry and the first achievement title/description before scrolling. The 320px Library correction keeps sorting and its first entry accessible. These are useful composition references, not fixed content-count gates for every device or localization. The [final review](research/prototype/v28/docs/reviews/catalog-usability/finish-verdict.md) accepted this changed surface after the correction. Its sampled source, responsive frames and supplied prototype tests do not establish native parity, live-service capability or measured task-time improvement.

Retain earlier Home, Focus, shelves, planning, preparation, recovery and conditional integration scope. A compact catalog must not strand an older preference or silently remove a retained workflow. Implement these refinements through the existing Rust, Router, Query and shared-component owners.

## Game types, sets and preparation after version 24

The [game-type and preparation report](research/prototype/v26/docs/GAME-TYPES-SETS-PREPARATION.md) records the first extension. [A clearer path to play](research/prototype/v26/docs/PLAY-FLOW-REFINEMENT.md) supersedes its generic catalog examples and describes the retained preparation interaction. The v28 catalog section above governs the later browsing presentation. The authored catalog demonstrates relationships and recovery decisions; its set names, patches and availability are not official catalog claims.

| Area                            | Accepted behavior to carry forward                                                                                                                                                                                                                                                                                                                                                  | Existing scope and owners                                               |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| Independent identities          | Keep overlapping Retail/Hack/Homebrew/Prototype/Unlicensed/Demo classifications on one game. Separate game, achievement set and relationship, copy/version, recipe and save profile. Unknown metadata stays unknown. Shared sets use one identity.                                                                                                                                  | LIB-02/08, DIS-01: #11; PLAY-01/02/10, RUN-05: #12                      |
| Library                         | One Filters disclosure retains category, system, display, game types, set scope and milestones. Sort stays outside. Removable active choices remain visible. Clear all resets refinements/search while preserving shelf and sort. Additional sets do not duplicate games.                                                                                                           | LIB-03–06/10, UX-06: #28                                                |
| Set browsing and choice         | Viewing achievements leaves the launch selection unchanged. A deliberate target action selects the experience and required dependencies. The examples select Base alone, Base + Bonus/Challenge/Specialty, or Exclusive/Legacy alone. Resolve real dependencies from supported source/runtime evidence.                                                                             | RUN-05: #12; PLAY-03–07: #29; WF-03/11                                  |
| Next session                    | Put the named sets, compatible copy, effective mode, blocker and one primary action before the catalog. Keep the viewed set, saved next-session setup and active session distinct. A removed viewed set gets an explicit fallback; a removed launch selection stays blocked until deliberate replacement.                                                                           | PLAY-03: #29; RUN-01/06: #15; OFF-01/02: #24                            |
| Preparation and repair          | Reuse a compatible result before patching. Select a unique verified source automatically, with Change source available. Lead with output/original/save effects and disclose recipe/check details. Use Manage for healthy copies and specific Locate/Rebuild/Choose matching file actions for faults.                                                                                | RUN-02/03: #14; LIB-07/09, SAVE-01–03: #16; WF-11                       |
| Version and save preservation   | Verified same-version relink/rebuild retains copy identity, version and save context. Unknown imported lineage never acquires an inferred recipe. An update creates a separate version and retains the working selection until an explicit switch. New versions start with separate save profiles; an in-game-save copy needs review, and save states never transfer automatically. | RUN-02/03: #14; LIB-07/09, SAVE-01–03: #16                              |
| Shared readiness and Continue   | Library, game, set preview and next-session actions use one readiness owner. Name known copy prerequisites before connection recovery, and block while routing restoration remains pending. Continue needs initialized play and matching copy/version, sets, mode, emulator/profile and verified checkpoint.                                                                        | RUN-01/04/06/09: #15; SAVE-01: #16; RUN-07/08, OFF-01/02: #24; WF-05/10 |
| Progress and offline boundaries | Base awards remain separate, shared progress is deduplicated and unavailable historical records remain retained. The prototype offline path is Base-only and Casual. Preserve the direct-play preference and unresolved pending evidence; wider native support needs its own qualification.                                                                                         | PLAY-02: #12; OFF-01–06: #24/#27; WF-09/11                              |
| Responsive preparation          | Keep the dialog heading and actions visible while long details scroll. Preserve named selection, source and save effects, keyboard/focus behavior and useful narrow-screen actions.                                                                                                                                                                                                 | UX-04/05: #21, with #14/#29                                             |

The [verification record](research/prototype/v26/.impeccable/review/play-flow-refinement/verification.md) reports focused simulated behavior checks and desktop/390px responsive captures. The initial [finish review](research/prototype/v26/.impeccable/review/play-flow-refinement/finish-review.md) requested one wording correction. The [final verdict](research/prototype/v26/.impeccable/review/play-flow-refinement/verdict.md) accepts that correction at the scored-fix scope. These records do not establish real patching, emulator launch, save transfer, official credit, physical-device qualification or a usability-study result.

## Retained changes from version 14 through version 24

These clauses refine existing scope. Detailed state and ownership rules belong to [WF-09](WORKFLOW-CONTRACTS.md#wf-09--achievement-identity-goals-and-session-recaps) and [WF-10](WORKFLOW-CONTRACTS.md#wf-10--state-aware-home-continuation). Issue numbers in this section refer to the linked ownership index below.

| Change                                   | Requirement to carry into the application                                                                                                                                                                                                                                                               | Scope and owners                                             |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Persistent account score                 | Show clearly labeled Hardcore and Casual account totals in the player experience. Explain RetroPoints separately when available. Obtain totals from a sourced account snapshot, independent of the partial library, point-history feed and pending awards.                                              | PLAY-01, PLAY-02, PLAY-10: #12. Placement: #28/#29.          |
| Milestones across the interface          | Keep Beaten, Completed and Mastered visible on Home, library entries and game pages. Distinguish them from file readiness. Preserve text/icon cues and the stronger earned emphasis for mastery.                                                                                                        | PLAY-02, LIB-03, LIB-10, PLAY-03: #12/#28/#29.               |
| Milestone filters                        | Retain All, In progress, Beaten, Completed and Mastered views across route history and grid/list changes. Milestone counts can overlap. A mastered set also satisfies completion. State each count's collection and mode scope.                                                                         | PLAY-02, LIB-03, UX-06: #12/#28.                             |
| Current requirements and recorded awards | Preserve sourced award dates and identities when current set requirements change. Current requirements met without a dated award remain undated. Missing typing and unavailable linked-set progress stay unknown.                                                                                       | PLAY-02, HIST-01, HIST-04: #12/#35.                          |
| Recent and next milestones               | Present recent dated awards and useful next milestones. Remaining counts describe requirements, without implying duration or difficulty. Keep the primary play action visible.                                                                                                                          | LIB-10, PLAY-02, HIST-01: #28/#12/#35.                       |
| Goals and remaining work                 | Beat, Complete, Master, Finish my plan and Explore at my pace have explicit remaining-work rules. Keep viewed set, progress mode and goal mode distinct. Retain the Casual-to-Hardcore filter. A satisfied goal opens All achievements.                                                                 | PLAY-04, PLAY-05, PLAY-06: #29, with #12 data.               |
| Shared Working on                        | Home, game pages, plans, the finder and focused companion share membership, order, notes, checklists and deliberate reveals. Removing membership retains notes. Adding stages or a journal preserves the existing finish and order.                                                                     | PLAY-04, PLAY-05, PLAY-06, PLAY-07, OFF-02: #29/#24.         |
| Progressive help                         | Offer attributed Hint and More detail reveals. Mark a missing solution or live counter unavailable. Cover revealing titles, notes and accessible names under the spoiler policy. Enabling Blind closes existing reveals across consumers.                                                               | PLAY-04, PLAY-07, UX-03, COM-01: #29/#30.                    |
| Session return                           | Separate confirmed new awards, already recorded responses, pending/sending, sign-in, rejected, failed and unavailable outcomes. Credit only evidence correlated with the session.                                                                                                                       | RUN-07, HIST-01, HIST-03: #24/#35.                           |
| Comparable before/after counts           | Compare the same session, game, set, goal, goal mode, view mode, runtime mode, denominator and personal membership. A restarted session cannot reuse an earlier launch baseline. Later account changes do not become session results.                                                                   | HIST-03, PLAY-05, RUN-07: #35/#29/#24.                       |
| Offline recap snapshot                   | Label the recap as a dated session-end snapshot and link to current outcomes. Missing records or a smaller queue cannot prove acceptance.                                                                                                                                                               | OFF-05, OFF-08, HIST-03: #27/#31/#35.                        |
| Set-change impact                        | Show Added, Changed and Removed requirements with personal impact. Preserve notes, order and historical references. Reviewing changes does not award credit. A failed or incomplete refresh cannot prove removal.                                                                                       | PLAY-02, PLAY-04, PLAY-05, DIS-07, HIST-04: #12/#29/#32/#35. |
| Friend comparison                        | Compare matching game, set and mode. Retain They earned / I need, Neither and All views, with an action to add a goal to Working on. Respect spoiler and quiet/social preferences.                                                                                                                      | COM-05: #34, with #12 data.                                  |
| State-aware Home action                  | Use Play for a first or fresh start. Continue playing requires successful play and a verified in-game checkpoint for the same game and copy. Return to session reopens an active session. Blockers name the recovery action. View play plan is secondary.                                               | LIB-10, RUN-01, RUN-06, SAVE-01: #28/#15/#16.                |
| Checked direct start                     | A ready game passes the shared final launch checks and starts without another routine confirmation. Preserve explicit mode changes, offline Casual review and save/setup/build/restoration recovery. A new start cannot inherit stale dialog choices.                                                   | RUN-01, RUN-04, RUN-06, OFF-03, OFF-06: #15/#27.             |
| Actual recent play                       | Record successful initialization, including successful retry. Failed starts, plan edits and illustrative recaps do not count as play. The feature and chooser share eligible explicit choice, active session, recent play, then plan/library fallback. Use last played game clears the explicit choice. | LIB-10, HIST-01: #28/#35, with #15/#24 observations.         |
| Compact Home goal management             | Keep empty Working on compact and populated lists sized to their content. Retain pin/recent/ready/fewer-remaining ordering and pause/hide/restore without losing notes or awards. Exclude the featured game from Other active goals.                                                                    | LIB-10, PLAY-05: #28/#29.                                    |

The [achievement review](research/prototype/v24/.impeccable/review/achievement-identity/finish-review.md) and [verification record](research/prototype/v24/.impeccable/review/achievement-identity/verification.md) support the later score and milestone presentation. Native data must retain the authority and freshness rules above when replacing those samples.

## Shared interaction requirements

Apply these rules through the existing [frontend owners](FRONTEND-GUIDANCE.md) and [writing guidance](WRITING-GUIDANCE.md). UX-04/05 belong to #21, navigation continuity to #28, and each feature retains its own persistence and recovery acceptance.

| Area                     | Required behavior                                                                                                                                                                                                                                                         |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Task hierarchy           | Keep the primary task and next action ahead of setup, explanations and examples. Use compact empty states and nearby disclosures. Preserve access to every retained destination.                                                                                          |
| Focus and orientation    | Deliberate navigation focuses the destination heading and updates its title. In-place updates preserve controls, text selection and open disclosures. If an action removes its invoker, focus the new stage or selected item. Background completion does not steal focus. |
| Dialogs and drawers      | Use the existing Base UI interaction owner. Preserve focus during updates and return it to the invoker on close. Modal navigation keeps background content inert, contains keyboard focus and supports Escape.                                                            |
| Search and commands      | Keep global-search focus when typing opens Library. Narrow search expands with a Done action. Clear returns to the relevant field. Respect IME composition. Palette no-result recovery stays outside its hidden listbox.                                                  |
| Forms and drafts         | Keep field errors visible, connect them to controls, retain entered values and focus the first invalid input. Date edits remain drafts until a valid range is applied.                                                                                                    |
| Failed persistence       | Confirm saving only after a successful write. Retain unsaved work with an accurate recovery message. Retrying a failed wrap-up updates its pending entry without duplicating history.                                                                                     |
| Status and notifications | Use stable live regions and persistent operation state. Replace an obsolete error when that operation recovers. Support pointer and keyboard dismissal. Disable Mark all read at zero unread.                                                                             |
| Empty-state recovery     | Distinguish no matches, no collection, unavailable data and failed reads. Clear filters preserves shelf/archive scope. Recovery must perform the named action and reveal its result.                                                                                      |
| Layout and appearance    | Keep labels, selection, focus and primary actions usable at narrow widths and increased text spacing. Use local scrolling for genuinely two-dimensional content. Retain semantic light/dark tokens, Forced Colors treatments, coarse-pointer targets and reduced motion.  |
| Honest descriptions      | Separate verified files, launch readiness, initialized tracking and confirmed progress. Keep preview/reference/sample labels beside their results. Immutable leaderboard references do not acquire a new rank from a partial sample table.                                |

These rules carry forward the later [visual review](research/prototype/v24/docs/WHOLE-PROTOTYPE-VISUAL-REVIEW.md) and [continuation corrections](research/prototype/v24/docs/UI-UX-CONTINUATION-2026-12-03.md). The earlier interaction audit explicitly withdrew its implication of whole-prototype visual acceptance.

## Primary page coverage

| Area                           | Retained presentation and workflows                                                                                                                   | Scope / issue ownership                                                      |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Home                           | Score, current game, state-aware play, Working on, goals, recent awards and disclosed unfinished work                                                 | LIB-10, PLAY-02, PLAY-05, RUN-06: #28/#12/#29/#15                            |
| Library                        | Grid/list/focus, shelves, filters/counts, milestone badges, Organize library, copies and Archive                                                      | LIB-01 through LIB-09, UX-06: #9/#11/#28/#16                                 |
| Game | Achievements, Leaderboards, Community, About, Play plan, Sets & Files, Progress & awards and Help & reports. Keep shared identity, selected-set continuity, source-attributed credits and support context. | PLAY-03 through PLAY-09, RUN-05, LIB-07 through LIB-09, COM-06, HIST-01/04: #29/#33/#12/#16/#11/#34/#35 |
| Achievements                   | Your progress, Find goals, History, Memories, My recap and Point history                                                                              | PLAY-01/02/07, HIST-01 through HIST-04: #12/#29/#35                          |
| Discover                       | For you, Compare sets, Smart shelves, Hubs & series, Want to Play and catalog                                                                         | DIS-01 through DIS-07, LIB-05: #11/#32/#28                                   |
| Community                      | Friends, Score challenges, Play together and Trophy shelf                                                                                             | COM-05 through COM-08, PLAY-02: #34/#12                                      |
| Compatibility and Repair       | Identity/status/next action. Choose, review, run, receipt, mixed failures and remaining-only retry.                                                   | LIB-02, RUN-01 through RUN-03: #11/#15/#14                                   |
| Emulators and Companion        | Emulator setups, Native bridge, Demo session, Demo connection and Demo diagnostics. Preserve actual versus simulated observation.                     | RUN-04, RUN-06/07/09, OFF-01/02: #15/#24. Standalone qualification: #17/#54. |
| Offline play                   | Preparation, cache provenance, session, pending outcomes and routing restoration                                                                      | OFF-03 through OFF-06: #27                                                   |
| Inbox and briefing             | Watches, actual updates, meaningful filtered-empty states and dated comparisons                                                                       | DIS-07, HIST-01, UX-01: #32/#35                                              |
| Sources and saves              | Sources & history, Practice copies and Device handoff. Show failed checks before passing detail and focus the receipt.                                | LIB-07/11, SAVE-01 through SAVE-04: #16/#18/#10                              |
| Documentation                  | Find a guide, Start here, and Review & source notes. Preserve saved guides, the exact-source reader, search/save/back and compact reader transitions. | DOC-01/02: #13                                                               |
| Settings, account and commands | Preferences first, section jumps, scoped reset/export, account capabilities and search/palette recovery                                               | DOC-03/04, PLAY-10, UX-01/02/04/05/06: #10/#12/#35/#21/#28                   |

### All 13 Play destinations

| Destination     | Scope                      | Owners      |
| --------------- | -------------------------- | ----------- |
| Continue        | LIB-10, PLAY-05, RUN-01/06 | #28/#29/#15 |
| Ready to play   | RUN-01/04/06, LIB-02       | #15/#11     |
| Device handoff  | SAVE-03, OFF-07/08         | #16/#31     |
| My briefing     | DIS-07, PLAY-06            | #32/#29     |
| Run planner     | PLAY-05/06, UX-03          | #29         |
| Event goals     | COM-08                     | #34         |
| Travel packs    | OFF-07/08                  | #31         |
| Play guides     | COM-01/02                  | #30         |
| Play-alongs     | COM-03/04                  | #30         |
| My workspace    | SAVE-04, DOC-04            | #10         |
| Overlay preview | UX-01/02, OFF-02           | #35/#24     |
| Handheld view   | UX-04/05                   | #21         |
| Replay workshop | RUN-08, SAVE-02            | #24/#16     |

Retain the groups Your session, Plan & explore, and Tools & workspace. Compact navigation may change its control type while preserving destinations and context. Overlay preview keeps the scene visible and safe-area controls nearby. Handheld presentation preserves dialogue and places captions outside the image.

### All 13 Studio sections

| Section          | Scope           | Owners                     |
| ---------------- | --------------- | -------------------------- |
| Project overview | STU-01/02/04/19 | #22                        |
| Set plan         | STU-03/04/19    | #22                        |
| Set quality      | STU-05          | #22                        |
| Native session   | STU-12          | #25, with #24 observations |
| Native files     | STU-06          | #23                        |
| Achievements     | STU-07          | #23                        |
| Memory lab       | STU-08          | #23                        |
| Test bench       | STU-09/19       | #25/#22                    |
| Rich Presence    | STU-10          | #23                        |
| Leaderboards     | STU-11/16       | #23/#26                    |
| Review & release | STU-13/14       | #26                        |
| Maintenance      | STU-15/16       | #26                        |
| Assets & credits | STU-17/18       | #26                        |

Keep project controls compact and the actual editing task before examples. Memory selection and Back preserve the selected result. Narrow operands and leaderboard signals have readable labels. Group repeated checks without losing any target-specific action. Native-observation errors retain inputs and identify each correction. Record native observations opens Native evidence. Release and maintenance retain their case and revision context. [WF-08](WORKFLOW-CONTRACTS.md#wf-08--creator-entry-learning-and-evidence) still distinguishes teaching examples, native evidence and official authority.

## Application evidence and prototype limits

The [December 4 bounded comparison](IMPLEMENTATION-STATUS.md#prototype-reference-and-bounded-source-comparison--2026-12-04) records existing set catalogs/preferences, patch preparation and save-state continuation at native main `f2dfeb75c60e27457a8c21587df6e2d15fac28cb`. Extend those owners while retaining their unresolved set/version/mode/profile and in-game checkpoint qualification. The paragraphs below describe the earlier December 3 audit baseline.

At the application audit baseline, [navigation](../apps/desktop/src/components/ApplicationNavigation.tsx) exposes Library, Recovery and What's next. [Saved progress](../apps/desktop/src/components/RetroAchievementsProgress.tsx) can show cached account game totals, the highest reported award, its date and fetch time in File details. The core already owns [profile snapshots](../crates/rabbitden-core/src/store/ra_account_profile.rs) and [game-progress records](../crates/rabbitden-core/src/store/ra_account_game_progress.rs). Reuse these owners when delivering the broader player pages. Those partial capabilities do not establish Home, the complete achievement experience or Studio delivery.

The repository already received the [palette](https://github.com/boburning/rabbitden/pull/119), [copy guidance](https://github.com/boburning/rabbitden/pull/124) and [glossary refinement](https://github.com/boburning/rabbitden/pull/135). Preserve those accepted foundations. Prototype data and verification still have these limits:

- Account scores, friends, award examples, help and revision comparisons are authored samples. They are not live feeds. Unavailable rarity, linked-set progress and solutions remain unavailable until their actual source supports them.
- Six authored achievements, three-item summary lists and sample totals are fixture/presentation choices. They do not cap production collections or account results.
- Studio's sample limits on achievements, notes, condition groups, scenarios and replay frames belong to its teaching implementation. Production uses measured resource policies, visible incomplete results and resumable/bounded work where needed. Do not silently truncate imported user work.
- The educational frame simulator does not establish canonical rcheevos semantics. A browser companion is separate from an OS overlay. A responsive phone frame does not qualify Android storage, emulator handoff or controller behavior.
- Continue playing uses successful local demo initialization in this prototype. Production needs its qualified runtime and save owners to provide the corresponding evidence. An observed process alone does not establish initialized achievement tracking.
- A local checklist, reviewed revision, imported guide or prepared request cannot grant points, trust, an official role, approval or publication. Existing travel, guide, save and evidence contracts remain in force.
- The prototype's game artwork and personal sample identity are not default production account data or permission to redistribute third-party assets.

### Branding integration remains unverified

The accepted direction includes a rabbit mascot, RetroAchievements colors and the later Genesis-style wordmark exploration. Version 24 adds no shipping raster assets over version 14. It does not establish that the later Raiden-inspired mascot or a final custom wordmark has been integrated. Preserve the accepted palette and product names. Track recovery of the latest approved asset source, necessary cleanup/exports and application integration in [#36](https://github.com/boburning/rabbitden/issues/36). The inspected source does not establish which later artwork is final, and this audit does not reopen choices already approved in the design thread. A final mascot is not a prerequisite for functional delivery, consistent with [D02](DECISIONS.md#confirmed-direction).

## Complete retained scope ownership

Every original scope ID appears in this ownership index. Entries identify responsibility, not status. Secondary dependencies and cross-surface uses above do not move the primary owner. Requirements for conditional integrations, support, distribution and early native qualification survive even when they have no new version-24 screen.

| Primary issue                                           | Retained scope IDs                                 |
| ------------------------------------------------------- | -------------------------------------------------- |
| [#9](https://github.com/boburning/rabbitden/issues/9)   | LIB-01                                             |
| [#10](https://github.com/boburning/rabbitden/issues/10) | SAVE-04, DOC-03, DOC-04                            |
| [#11](https://github.com/boburning/rabbitden/issues/11) | LIB-02, LIB-08, DIS-01                             |
| [#12](https://github.com/boburning/rabbitden/issues/12) | PLAY-01, PLAY-02, PLAY-10, RUN-05                  |
| [#13](https://github.com/boburning/rabbitden/issues/13) | DOC-01, DOC-02                                     |
| [#14](https://github.com/boburning/rabbitden/issues/14) | RUN-02, RUN-03                                     |
| [#15](https://github.com/boburning/rabbitden/issues/15) | RUN-01, RUN-04, RUN-06, RUN-09                     |
| [#16](https://github.com/boburning/rabbitden/issues/16) | LIB-07, LIB-09, SAVE-01, SAVE-02, SAVE-03          |
| [#18](https://github.com/boburning/rabbitden/issues/18) | LIB-11                                             |
| [#21](https://github.com/boburning/rabbitden/issues/21) | UX-04, UX-05                                       |
| [#22](https://github.com/boburning/rabbitden/issues/22) | STU-01, STU-02, STU-03, STU-04, STU-05, STU-19     |
| [#23](https://github.com/boburning/rabbitden/issues/23) | STU-06, STU-07, STU-08, STU-10, STU-11             |
| [#24](https://github.com/boburning/rabbitden/issues/24) | OFF-01, OFF-02, RUN-07, RUN-08                     |
| [#25](https://github.com/boburning/rabbitden/issues/25) | STU-09, STU-12                                     |
| [#26](https://github.com/boburning/rabbitden/issues/26) | STU-13, STU-14, STU-15, STU-16, STU-17, STU-18     |
| [#27](https://github.com/boburning/rabbitden/issues/27) | OFF-03, OFF-04, OFF-05, OFF-06                     |
| [#28](https://github.com/boburning/rabbitden/issues/28) | LIB-03, LIB-04, LIB-05, LIB-06, LIB-10, UX-06      |
| [#29](https://github.com/boburning/rabbitden/issues/29) | PLAY-03, PLAY-04, PLAY-05, PLAY-06, PLAY-07, UX-03 |
| [#30](https://github.com/boburning/rabbitden/issues/30) | COM-01, COM-02, COM-03, COM-04                     |
| [#31](https://github.com/boburning/rabbitden/issues/31) | OFF-07, OFF-08                                     |
| [#32](https://github.com/boburning/rabbitden/issues/32) | DIS-02, DIS-03, DIS-04, DIS-05, DIS-06, DIS-07     |
| [#33](https://github.com/boburning/rabbitden/issues/33) | RUN-10, PLAY-08, PLAY-09                           |
| [#34](https://github.com/boburning/rabbitden/issues/34) | COM-05, COM-06, COM-07, COM-08                     |
| [#35](https://github.com/boburning/rabbitden/issues/35) | HIST-01, HIST-02, HIST-03, HIST-04, UX-01, UX-02   |
| [#36](https://github.com/boburning/rabbitden/issues/36) | DOC-05, DOC-06                                     |

## Use during delivery

Start with the relevant issue and scope owner, then consult the applicable page and workflow clauses here. Record intentional presentation differences while preserving the underlying behavior. Reuse Rust domain/persistence owners, generated contracts, Query, Router and shared components.

Verify the changed behavior and a meaningful failure/recovery boundary on the relevant real surface. Include native Windows evidence where the work changes that boundary and the environment supports it. Preserve missing evidence as an explicit issue limit. The prior prototype test count does not justify closing application work, and this audit adds no exhaustive viewport, emulator or platform matrix.
