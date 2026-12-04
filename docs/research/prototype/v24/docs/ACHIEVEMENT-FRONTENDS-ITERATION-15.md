# Achievement frontends — iteration 15

Prepared December 3, 2026. This iteration applies the earlier PlayStation, Steam and Xbox achievement-frontend review to RAbbitDen's existing launcher. The emphasis is a clear next objective and continuity from browsing through planning, play and return. The RetroAchievements charcoal, gold, blue, system sans serif and existing game art remain the visual authority.

## Delivered experience

| Area | Implemented behavior |
| --- | --- |
| Goal-specific remaining work | Beat uses typed progression and qualifying win requirements; Complete uses Casual-inclusive progress; Master uses Hardcore; personal goals use Working on. Viewed set and progress mode stay explicit. Six authored examples are separate from the larger sample totals. |
| Achievement browser | A compact game header leads into the goal, useful filters, readable rows and a contextual desktop inspector. Linked sets without records show an honest unavailable state. |
| Shared Working on | Existing pins, plan order, notes and checklist support Home, the game, the plan and the focused browser companion. Reveals also follow the objective into the cross-library finder. Removing a goal keeps its note. |
| Home continuation | Continue a selected goal, sort active plans by pinned/recent/ready/fewer-remaining, or pause, hide and restore a plan without losing its records. Prior Home tools remain under a labeled disclosure. |
| Progressive help | Credited editorial Hint and More detail are deliberate reveals. Full solution is visibly unavailable; official requirements and support remain linked. Covered objectives keep revealing labels and notes covered. |
| Session return | A quiet inline recap separates confirmed, pending, already-recorded, sign-in, rejected, failed and unavailable outcomes. Offline recaps are explicitly dated session-end snapshots with a link to current outcomes. |
| Progress and revisions | Current requirements sit beside preserved dated sample awards. Added/changed/removed revision examples explain personal impact and preserve the plan; review does not change sample totals. |
| Friend comparison | Compare illustrative records in the exact game, Base set and mode, then add an objective to Working on. Muted/quiet preferences and spoiler disclosure still apply. |
| Phone use | Native goal and filter disclosures retain scope and active-filter summaries. The first objective is visible below the controls. Inline detail returns to the selected row and restores focus. |

## State and evidence rules

The new [core](../dist/achievement-focus-core.js) coordinates existing owners: pinned achievements own Working on membership, [Play plan](../dist/play-plan.js) owns personal goal/order/journal, and [game workspaces](../dist/game-workspaces.js) own objective notes/checklist. The new local view state stores selected set, filter, ordering preference, inspector position and disclosure. Existing compatible plan focus migrates without discarding unmatched references or earlier personal history.

[Continuity](../dist/achievement-continuity.js) stores a session launch baseline with game, set, goal, effective goal mode, viewed mode, runtime mode, goal total and personal-list membership. Before/now comparisons require matching scope and session start identity. Refresh can retain that baseline; a new runtime session cannot reuse an earlier one. Only linked pending/sending records count as awaiting confirmation, and later account changes are not assigned to the session. Offline snapshots preserve what was saved at session end instead of pretending to refresh an outcome ledger.

[Achievement rendering](../dist/achievement-focus.js) and [records](../dist/achievement-records.js) extend the existing routes. Sets & Files, Help, setup, journals, guides, account context, collection tools and Creator Studio remain available. This is a browser prototype with authored progress, friends, revisions and help; no new live service, native integration, verified walkthrough or native counter was added.

## Verification and disposition

The final focused run passed **42 tests, zero failures**, including eight recap cases. Ten changed JavaScript modules passed syntax checks, local entry references resolved and the diff check passed. The broader navigation run passed eight of nine cases; the same bare `#play` expectation fails on baseline source, and `navigation.js` was unchanged. These are bounded results, not an all-application pass.

All eight desktop/phone captures were inspected. Three replacements close the identified phone-density and focused-list presentation issues. Phone evidence is a **390 × 844 iframe with 375px app content**. The single detector result is `[]`; it was not rerun. The [initial review](../.impeccable/review/achievement-v15/finish-review.md) requested three material fixes. The [final verdict](../.impeccable/review/achievement-v15/verdict.md) scores all three resolved and returns **ship at that fix-list scope**.

[Verification](../.impeccable/review/achievement-v15/verification.md) records the checks and limitations. [Documentation](../.impeccable/review/achievement-v15/documentation.md) records the merge into the existing design and product authority. The shipping raster directory and `asset-sources.json` are unchanged. Physical devices, native/emulator behavior, live services, comprehensive accessibility/motion coverage and publication are outside this source verdict.
