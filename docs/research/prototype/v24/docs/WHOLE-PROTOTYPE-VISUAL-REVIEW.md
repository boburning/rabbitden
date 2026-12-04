# Whole-prototype rendered UI and UX review

Prepared December 3, 2026 for RAbbitDen’s RetroAchievements Hub prototype.

**Subsequent review:** the [UI/UX continuation](UI-UX-CONTINUATION-2026-12-03.md) recovered published version 20 and adds fresh section coverage, later interaction corrections and current acceptance. The evidence below remains the historical structural-review record.

## Outcome

The earlier documentation pass was not a sufficiently thorough visual review. The user's oversized Home “Working on 0” example exposed a real structural problem: empty and supplementary content inherited the size and emphasis of the primary task. That pattern also appeared in other sections. This pass inspected the actual rendered prototype section by section and changed the underlying composition, content hierarchy, responsive behavior and navigation context.

The root implemented the changes. Three independent agents reviewed separate areas, returned concrete findings, and repeated targeted checks after fixes. Their detailed ledgers retain failures and subsequent corrections rather than replacing the earlier findings with a clean checklist. Final reviewer dispositions appear below.

**Acceptance is scoped:** no known actionable findings remain from the recorded reviews and final targeted checks. This is not a claim that every possible data state, filter combination, viewport, browser, assistive technology or native device was exercised. Every named primary section was visually inspected, with representative subviews and workflows recorded in the coverage ledgers.

## Documentation basis and the correction to the previous claim

The [UI/UX documentation audit](UI-UX-DOCUMENTATION-AUDIT.md) retains the prior review of 80 distinct primary resources: Nielsen Norman Group, Adobe Spectrum, official Google Material guidance, public Refactoring UI material, Carbon, GOV.UK, Windows, Apple, KDE, Xbox accessibility guidance and W3C. It records which substantive sections were available and read, including the paid-book and linked-material exclusions. Those sources supplied principles; their number is not a quality score.

This visual pass applied those principles to actual task entry, density, empty states, comparison, disclosure, meaningful status, navigation and recovery. The implementation also used Impeccable and the Modern Web Guidance layout, CSS, card and responsive-design guides. We preserved the established RetroAchievements identity rather than starting another design system.

The separate [official RA coverage ledger](RA-DOCUMENTATION-COVERAGE.json) records the historical full-text review of 132 Markdown documents at its named commit. That earlier corpus review was not repeated or silently relabeled as current during this visual pass. Its account, set, save, native-evidence and publication boundaries remain in force.

This document supersedes the earlier audit's visual-acceptance implication. It does not invalidate the useful interaction, error-recovery, source-research or regression work recorded there.

## What changed across the prototype

| Area | Structural correction and resulting behavior |
| --- | --- |
| Home and Continue | Empty Working on is one compact heading, sentence and destination. Populated lists size from their objectives. An inactive game asks the user to choose a goal. The featured game is omitted from Other active goals. Three small library picks and flat related links replace overlapping legacy page compositions. Actual session attention remains prominent; setup and unfinished work are disclosed. Compact featured options retain changing the game and managing an active goal. |
| Library, copies and Archive | Games follow a shorter shelf/filter toolbar. Scan, repair and secondary organization live inside Organize library. The narrow shelf selector has readable names; counts remain with results and filters. A preferred copy reads as a status. Empty Archive has one recovery region, and populated Archive begins with a visible selection. |
| Game Overview and Play plan | One current goal and one ordered Working on list own the task. Optional setup does not repeat the same objective and plan invitation. Adding personal stages and a journal preserves the existing finish and ordered selected objectives. |
| Game Achievements, Files, Progress and Help | Achievement controls are compact and repeated missable/comparison controls are removed. Files follows selection, inspection and preparation; optional comparisons span the desktop width and preferences become labeled phone fields. Progress details supplement the main milestones with personal bests and memories. Existing help, provenance, recovery and reporting boundaries remain. |
| Achievement Overview and Finder | Milestone totals and progress mode form a compact summary with optional definitions. Phone first-game entry moved from roughly 860px to about 660px in the root's final 390-width check. Finder leads with compact result rows; advanced filters and saved searches no longer displace the task. No-results recovery addresses the actual query. |
| History, Memories, Recap and Points | Reference copy matches the actual scene. Recap highlights use a bounded, labeled picker with All/Selected filtering. Point history starts with a visible entry, keeps policy optional and reveals the active navigation item. |
| Ready, planner, events, briefing and travel | Readiness and its next action precede detailed checks. Planner/event introductions are compact and names are consistent. Briefing leads with updates rather than a large revision comparison. Travel packs distinguish preparation from connection status, prioritize cache preparation and disclose guide/notes details. |
| Overlay preview, handheld and replay | The gameplay scene is visible under a translucent overlay. Safe-area controls are beside the preview; recording follows it on phones, with appearance optional. Handheld preserves the full scene and dialogue, with captions in a separate row. Replay and overlay keep their Play navigation context. |
| Discover | Catalog search/results lead the page. Comparison uses aligned metrics and compact identities. Smart shelves use a phone selector and readable Readiness labels. Wishlist profile text retains useful width. |
| Community | Phone friend/player context is compact, optional rules are disclosed, score tables retain rank/player/time with one provenance caption and empty trophy showcase does not dominate earned history. |
| Compatibility and Repair | Phone compatibility rows keep identity, status and next action together. Repair stage transitions reveal the changed context. A resolved queue has a concise success/recovery state without an empty batch sidebar or obsolete stepper. |
| Emulators, Companion, Offline and Inbox | Repeated entry promotions become local links. Emulator phone rows preserve body width and separate actions. The five emulator/companion destinations share semantic navigation. Offline pending work stays ahead of preparation on phones. Inbox leads with actual updates and keeps empty synchronization detail secondary. |
| Sources, Practice and Handoff | Three URL-backed tasks keep sources/history, practice and transfer planning distinct. Failed checks lead review; passing details collapse. Completion focuses its receipt without a stale failure toast. Snapshot choices have readable phone text and separate actions. |
| Creator Studio | Compact project controls precede the actual task. Conditions precede optional replay; native identity is disclosed; phone leaderboard signals are labeled fields. Release requests use the available width. Maintenance keeps case context and task-stage navigation. Repeated checks group by category while retaining all target actions. Memory results are bounded on desktop; selection reveals the phone editor and its return control and preserves the selected desktop row. |
| Documentation and Settings | A compact reader switches with results, preserving heading, Back and Save focus. Search has one no-results recovery. Empty project/artwork states place their action in the useful context. Settings offers focused section jumps, actual preferences first and one supporting-tools region. Narrow account actions fit. |

The approved palette, game artwork, local drafts, earned history, spoiler controls, Working on ownership, save provenance and distinctions between simulation, native observation and official authority remain.

## Section coverage

The detailed rows in the reviewer ledgers are the source of truth for the exact state, width and remaining scenario exclusions. This index makes the section coverage easier to locate.

| Reviewer | Named sections and subviews |
| --- | --- |
| Player / Assessment A | Home; Library grid/list/focus, copies and Archive; all six game tabs; Achievement Overview, Find goals, History, Memories, My recap and Point history; Continue, Ready to play, Device handoff, Run planner, Event goals and its three event variants, Travel packs, Play guides including draft editor, Play-alongs, My briefing, My workspace, Handheld, Replay and Overlay preview. |
| Setup / Assessment B | Discover For you, Compare sets, Smart shelves, Hubs & series, Want to Play and catalog; Friends, Score challenges, Play together and Trophy shelf; Inbox; Compatibility; Repair choose/review/run/receipt/resolved states; Emulators plus all four Companion subviews; Offline preparation/session/pending work; Sources, Practice and Handoff; save-history chooser; overlapping notification and handoff checks. |
| Creator / Assessment C | All 13 Studio sections: Overview, Set plan, Set quality, Native session, Native files, Achievements, Memory lab, Test bench, Rich Presence, Leaderboards, Review & release, Maintenance and Assets & credits. Recorded inner views include all six Logic lab lessons and Release/Native evidence/Local checks. All three Documentation views, Settings, account/profile, command palette, and named supporting overlays. |
| Root | Cross-area implementation and source reconciliation; independent inspection of representative Home, Library, achievements and workflow corrections; final Home 1280 Light / 390 Dark, Library 320 with increased text spacing and Achievement Overview 390 Dark. Root fixes were sent back to the owning reviewer. |

Every assigned main view was inspected beyond its introduction, through its working body and final meaningful section. This does not mean every repeated row or optional permutation was individually exercised. Some subviews received desktop inspection and representative phone coverage rather than the full width/theme cross-product.

### Evidence files

- [Player baseline](reviews/visual-2026-12-03/player-baseline.md): independent problem identification and route/state inventory.
- [Player iterations and closure](reviews/visual-2026-12-03/player-iterations.md): A01–A21 and later integration findings, fixes, actual retests and remaining scenario gaps.
- [Setup iterations and closure](reviews/visual-2026-12-03/setup-iterations.md): baseline, repeated workflow checks, merge preservation and final shelf/theme closure.
- [Creator iterations and closure](reviews/visual-2026-12-03/creator-iterations.md): all Studio/Docs/Settings coverage and the final Memory selection/return corrections.
- [Setup merge-preservation review](reviews/visual-2026-12-03/setup-merge-preservation.md) and [Creator merge-preservation review](reviews/visual-2026-12-03/creator-merge-preservation.md).
- [Regression test output](reviews/visual-2026-12-03/regression-tests.txt).

Reviewers used their own browser tabs. The root was the source writer. Browser actions used a disposable in-memory QA copy, so sample actions did not reset the user's real saved browser data. The temporary QA entrypoints are removed from the publication archive and downloadable companion.

## Iteration and source integrity

The baseline source was version 18 at `18f324dd4e86e9142faaecb21d2d9a73aa9eac29`. During the review, the remote advanced to version 19 at `9606c07279c7eef29a1c5a1ff96a7ee24dcaf83f`. The root preserved the local changes, advanced to that source, and reconciled conflicts. The work retains version 19's semantic sidebar disclosure, grouped 13-destination Play navigation, combined companion navigation, Documentation reader recovery, Discover disclosure focus, late disclosure restoration, shared palette, copy and prototype polish.

This reconciliation was followed by tests and independent rendered checks. It exposed a real Home fallback regression caused by changed function names; the fallback and empty-library Add games action were fixed before final review. Later targeted checks caught phone file overflow, clipped selectors, hidden Memory context, cropped handheld dialogue and stale destination copy. Each was corrected and returned to the reviewer.

Key frozen review revisions:

| Revision | Evidence boundary |
| --- | --- |
| `1796327940147150718` | Broad merged-source verification. The setup ledger explicitly records its limited non-Home equivalence to `1796327827856532769` for earlier snapshot/Back checks. |
| `1796328673476075076` | Phone preferences/progress, handheld scene/caption, duplicate setup removal, shelf label and QA-theme persistence. Setup final agreement is recorded here. |
| `1796328933881795138` | Memory scroll/return context, destination context, final copy and compact featured-game controls. Creator final agreement and player context/control checks are recorded here. |
| `1796329152657556996` | Final featured-menu closure after changing, pausing, hiding or restoring a game. Player final agreement is recorded here. |

No final targeted pass is presented as a fresh full sweep of every route. Later changes outside a reviewer's ownership are identified, and earlier findings remain tied to the revision that was actually inspected.

## Verification and disposition

| Reviewer | Final disposition | Final targeted revision |
| --- | --- | --- |
| Player / Assessment A | All 21 baseline findings and P01–P19 follow-ups closed; explicit agreement that no owned findings remain within the recorded scope. | `1796329152657556996` |
| Setup / Assessment B | Final shelf-label, keyboard and theme checks passed; explicit agreement that no owned concrete findings remain. | `1796328673476075076` |
| Creator / Assessment C | Final phone return-control and desktop selected-row checks passed; explicit agreement that no owned findings remain. | `1796328933881795138` |
| Root | Agrees with the three dispositions after implementation, independent rendered checks, source review and the verification below. | Final reconciled source |

Final source verification:

- **319 passing top-level Node test entries**, zero failures, skips or cancellations. The log includes bundled scenario checks under some entries; the count is not presented as the number of every individual assertion.
- **50 browser JavaScript modules** passed syntax checks.
- **93 local script/style entry references** resolve.
- Current report/design/product/readme links and staged/unstaged whitespace checks passed.
- The temporary QA entrypoints are absent from the shipping source.
- The downloadable companion was rebuilt with **118 files**, and its packager verified every archived byte against current source. Archive SHA-256: `e0f1a97607ccae9323e361f3435377ab21ad8cbc46434d94c65d315ca5b54a0b`.

The focused regressions cover preserving an existing finish and ordered objectives when adding journal/stages, Sources/Practice/Handoff route ownership and round trips, and the Home chooser's actual collection, saved selection and unchanged progress. Existing regression coverage remains in the full suite. Visual agreement is based on the separate rendered evidence above. See [source checks](reviews/visual-2026-12-03/source-checks.json).


The layout detector's baseline result was `[]` with zero rules/files reported. It supplied no affirmative assurance about visual quality. The actual visual defects were established and closed through rendered inspection and interaction, not inferred from that result or the automated test count.

The QA wrapper originally forced its selected theme only on load; the product's normal appearance application could change it after a rerender. The harness was corrected to retain the chosen review theme. Later checks explicitly verified persistence through routes and actions, with dense snapshot choices inspected in both Light and Dark. Earlier mostly-Light sequences remain labeled as such in the ledgers.

## Practical limits

- Widths were responsive browser iframe widths, generally 1280 desktop and 390 phone, with selected 320/760/1024 checks. The available browser constrained nominal 1440 review width; scrollbar-reduced app widths are recorded where measured. The phone frame was roughly 878px tall, so these observations do not establish short landscape behavior or physical-device usability.
- Each reviewer records the combinations they did not exercise. Examples include every filter permutation, every guide-authoring/export state, every event submission path, every error-category combination and every sample-data variant. A named route rendering is not evidence for all its states.
- This was expert review and independent-agent iteration, not representative-user research or a full screen-reader/browser/assistive-technology matrix. Existing automated accessibility and interaction work remains useful but separate evidence.
- No native handheld, installed emulator, actual save transfer, official account, official publication or production community service was visually certified here. Those prototype boundaries remain visible in the product.
- The current acceptance is that the root and reviewers have no known actionable findings from the recorded scope. New real-user observations should be treated as evidence to investigate, not rejected because this report says the reviewed findings are closed.
