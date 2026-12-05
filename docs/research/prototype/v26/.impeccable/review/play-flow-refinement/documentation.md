# Play-flow refinement — documentation record

Date: 2026-12-04 (America/New_York)  
Artifact: `dist/index.html` and its existing browser modules  
Direction: [A clearer path to play](../../../docs/PLAY-FLOW-REFINEMENT.md)  
Authority: incumbent code-led Operate world, seed `dda2a989`

## Documentation scope and system disposition

This record describes the prepared implementation. It follows the Impeccable documenter's ordinary-extension path: source and existing system evidence were inspected, with no browser, detector or test execution performed by this documentation pass. Responsive visual confirmation, the independent finish verdict and publication remain separate owner steps; this record does not assert their completion.

`DESIGN.md`, `.impeccable/design.json`, the shared palette and existing artwork remain unchanged. The implemented controls reuse the charcoal surfaces, gold primary-action and achievement emphasis, blue links/selection/focus, system sans serif, quiet dividers and existing dialog shapes. The set chooser's local 15px session context and 17px set headings are surface adaptations, not additions to the global type ramp. The new launch simulation label uses the existing 12px secondary treatment.

Source review covered `dist/app.js`, `dist/game-identity.js`, `dist/set-library.js` and its stylesheet, `dist/preparation.js` and its stylesheet, `dist/game-workspaces.js`, `dist/runtime.js`, `dist/offline.js`, `dist/game.js`, `dist/achievement-focus.js`, `dist/achievement-focus-core.js`, `dist/content-continuity.css` and the changed Library block in `dist/prototype-polish.css`. The existing `PRODUCT.md`, surface brief, `DESIGN.md` frontmatter and relevant prose, and sidecar structure were checked against that implementation.

## Implemented behavior

| Area | Source-grounded change | Main implementation owner |
| --- | --- | --- |
| Library composition | One Filters disclosure contains category, system, game type, set scope, milestone and display choices. Sort remains alongside the closed control. Selected refinements, including search, have individual removal buttons; Clear all preserves the selected shelf and sort. Closing filters and removing a choice restore focus to a remaining relevant control. | `app.js`: `library`, root click delegation; `prototype-polish.css`: Library control block |
| Filter scope | Category counts use shelf, search, system, identity filters and milestone before applying the category itself. Type counts use the shelf, search, category, milestone and set scope. Multiple game types match with OR and yield one card per game. Search can match a set's title/type and exposes a direct view action. | `app.js`: Library scopes; `game-identity.js`: `activeFilters`, `removeFilter`, `libraryFilters` |
| Set experiences | The catalog varies by game. Sonic supplies special-stage, no-shield, custom-flight and historical-route examples; Chrono Trigger supplies side quests and a standalone rematch gauntlet; other games receive only their authored examples. Copy and run requirements are written beside each experience. | `set-library.js`: `authored`, `catalog`, `row` |
| Viewing and playing | Viewing a set resets its achievement view position and inspector without changing launch preferences. Play this set selects exactly that set and its required Base dependency. A viewed set outside the saved setup gets a separate target action and a current-setup action with named set/mode context. | `set-library.js`: `targetSelection`, `launchView`, `playSet`, `handle`; `game-workspaces.js`: `selectTarget`; `achievement-focus.js` |
| Next-session context | Sets & Files begins with selected sets, mode, copy, written readiness and the relevant action. Custom selection stays in a disclosure. The active session retains its captured loaded-set report when the next-session choices change. File management and compatibility/testing follow in nested disclosures. | `set-library.js`: `sessionPanel`, `render`; `game-workspaces.js`: `files`, `runtimeSelection` |
| Known launch blockers | A shared readiness result identifies file, emulator, build, selected-set, save, direct-connection, offline-cache and restoration recovery. Library cards and game/set actions reuse that result. A target preview supplies alternative selected IDs without saving them. | `runtime.js`: `launchReadiness`, `launchSelected`, `startIssue`; `offline.js`: `launchState`; `game.js`; `app.js`: `gameCard` |
| Mode and continuation | Prepared offline play reports Casual while keeping the direct-launch default. Direct-play restoration preserves queued offline awards. Continue requires the recorded sets, requested mode, emulator/profile, selected copy and a verified matching checkpoint. A mode change still requires its existing review. | `runtime.js`: `launchReadiness`, `directReview`; `offline.js`: `launchState`, restoration delegation |
| Guided preparation | The dialog leads with target/version, original-copy treatment and save outcome. A good sample source is selected automatically with Change source available; a missing or mismatched source opens the input decision. Recipe, selected patch member, checksums, output and RA identity remain separately inspectable. | `preparation.js`: `plan`, `sourceSelection`, `recipe`, `renderDialog` |
| Management and repair | Healthy copies offer Manage copy. Diagnosed moved, missing, profile, preference and unsupported-file cases keep their specific remedy. Recorded rebuilds restore the same version; unknown lineage needs a compatible replacement. Updates prepare alongside the working version until an explicit switch. | `preparation.js`: `plan`, `open`, `remedy`, `gamePanel`, `apply` |
| Saves and results | New copies use separate fresh save profiles. An in-game save-copy request remains pending review; no save states transfer. Rebuilds retain the existing version's save context. The receipt names preservation outcomes and offers the target's shared next launch/recovery action. | `preparation.js`: `saveChoice`, `selectExistingCopy`, `makeReceipt`, `renderResult`; `runtime.js`: save owner |
| Removed examples | A previously viewed unavailable set falls back visibly to Base while retaining old progress and notes. A removed launch choice stays unavailable and blocking; rendering does not silently substitute Base. | `achievement-focus-core.js`: `model`, persisted view; `set-library.js`: `viewNotice`; `game-workspaces.js`: `runtimeSelection` |

Bonus, Challenge and Specialty target choices include Base. Exclusive and Legacy target choices stand alone. Bonus and Challenge use the supported Base copy; specialty, standalone and historical experiences identify their required copy. Challenge text explicitly describes opting in and starting the specified run. Each set keeps its own sample progress; the linked Pokédex example uses one shared set identity, and historical Base awards remain with Base.

## Responsive and interaction implementation

The Library filter panel uses native labeled selectors and fieldsets, explicit expanded/hidden state, a visible results count, theme-bound selection/focus and wrapped removable choices. At narrow widths, its field layout becomes one column and its active-choice controls reach 44px. Sort remains accessible beside Filters. These are source-confirmed layouts; this documenter did not independently inspect rendered captures.

The next-session panel has a content/action grid that stacks at 900px. At 600px, set rows and selection choices become single-column, progress becomes compact written detail, and the primary action is full width. Set names, mode, copy and blocker text wrap instead of being removed. The game action region follows the existing achievement workspace container behavior.

At 700px and below, preparation dialogs keep the top and action footer separate from the scrolling body; the body contains long recipe and save detail. Footer actions have 44px targets and can wrap. The persistent original/save facts remain in the body when the supplementary footer note is hidden. This is a local dialog treatment, not a new global layout rule.

## Evidence read

| Record | Observed evidence | Limit |
| --- | --- | --- |
| [Focused behavior log](../../../docs/reviews/play-flow-refinement/behavior.log) | 61 named `node:test` cases plus one wrapper for the 12-case offline harness; the runner reports 62 passed and 0 failed. Relevant cases cover filter scope/removal, set preview and explicit launch selection, immutable active-session selection, unavailable fixtures, independent/shared progress and existing Home/recap behavior. | Automated behavior evidence does not establish visual completion, physical-device support or native file effects. |
| [Launcher log](../../../docs/reviews/play-flow-refinement/launcher.log) | All 48 recorded cases pass. New cases include readiness without launch mutation, non-mutating set previews, Casual offline mode, pending restoration, exact Continue, fresh/unverified checkpoints and recipe-qualified rebuilds. | A simulated lifecycle harness does not certify a real emulator or server integration. |
| Parent implementation handoff | The implementation owner reports 10 JavaScript syntax checks passed. | This documentation pass did not rerun them; no separate syntax log was supplied here. |
| [Detector result](detector.json) and [disposition](detector-disposition.md) | One detector run produced 17 advisories and 0 primary findings. The source correction raises the new launch simulation label from 11px to 12px; no detector rerun was performed. | Advisory disposition and visual inspection have separate authority. No ship verdict follows from the detector count. |

The working review directory contains desktop and narrow screenshots, but the parent owner was still completing responsive confirmation and the independent finish review when this documentation was written. Their final verification record and publication receipt should be read separately when supplied.

## Simulation and preservation boundaries

The catalog and objectives are authored prototype examples. Their identities, counts, shared progress and availability are local sample data, not fetched official set listings. Viewing or preparing a set grants no achievement. Completion/mastery remains set-specific; Beaten belongs to the Base/game milestone.

Preparation changes browser metadata only. The sample filenames, checksums, patch members and recipes demonstrate provenance decisions; they do not represent ROM reading, hashing, copying, patching or file transfer. A receipt confirms the simulated branch and preservation decisions, not native output verification. A fresh profile or pending save-copy review is metadata, not save-byte conversion. The hosted session opens no emulator and supplies no live achievement authority. Existing separate Native bridge capabilities are neither changed nor revalidated by this refinement.

## Documentation changes and uncanonized drift

`PRODUCT.md` now describes the current Library controls, set catalog and target semantics, shared launch readiness, exact continuation, guided preparation and preservation boundaries. `.impeccable/surfaces/prototype-polish.md` replaces its stale Library composition paragraph and links this refinement to its local direction/evidence.

`DESIGN.md` still contains the older Library categories/Filters & view placement. That task-local wording is now behind the source; it is reported here rather than silently rewriting the incumbent system in an ordinary extension. Existing detector observations about fixture backdrop colors, the inherited dialog heading, border/shadow pairing and older 11px/18px rules were not promoted to tokens or new guidance. The local set-heading steps likewise remain local. No fresh metaphor, palette, type scale, artwork or system-wide prohibition was introduced to justify this pass or erase a finding.

## Owner completion addendum

The parent completed the [desktop/phone verification](verification.md), then the fresh [finish review](finish-review.md). One wording inconsistency was corrected and the two affected desktop views were recaptured. The [final verdict](verdict.md) returns **ship at the scored-fix scope**, with the finding resolved and no introduced regression visible. This addendum records the later supplied review; the documenter did not repeat it. Publication remains a separate operation.
