# Community research: saves, practice, and continuity

Reviewed on 1 December 2026 for iteration 8 of the RetroAchievements Hub prototype.

## Method and limits

This is a qualitative sample of public Reddit and official RetroAchievements forum discussions, checked against official rules and the existing iteration 7 capabilities. It is not a representative survey, a prevalence estimate, or a vote-ranked feature roadmap. Community comments can explain a player's confusion without correctly diagnosing its technical cause. Official documents determine the rules used by the prototype.

Some Reddit pages were available through indexed search content but not direct page retrieval. That distinction is recorded below. Dates are exact only where the retrieved material supplied one. No user was contacted and no post, ticket, or message was sent.

## Findings and decisions

| Community signal | Sources and dates | Product decision |
| --- | --- | --- |
| Players want to practice a difficult section without overwriting or contaminating a Hardcore save. | [Hardcore Saves Question](https://www.reddit.com/r/RetroAchievements/comments/1vzudvc/hardcore_saves_question/), 27 August 2026, full indexed post and replies; [Practicing on Softcore](https://www.reddit.com/r/RetroAchievements/comments/1lp0qn9), 2025, indexed excerpt. Direct retrieval failed for these two pages. | Add an explicit separate Casual practice plan, preserve the source context, record practice notes, and plan a return to the original. Never upgrade a practiced copy to Hardcore. |
| Moving between a PC and handheld creates confusion about save ownership, achievement records, and account rules. | [Question about saves](https://www.reddit.com/r/RetroAchievements/comments/1sn6mzs/question_about_saves/), 16 April 2026, indexed post/replies; [Changing PCs](https://www.reddit.com/r/RetroAchievements/comments/1q09uod/wondering_about_achievement_progression_when/), approximately December 2025; [Sync your saves between devices](https://retroachievements.org/forums/topic/30273), 2025 forum discussion. | Add source-to-destination handoff review with separate game identity, account, format, core, mode, conflict, and award-queue context. Export a planning receipt, not a save or a synchronization claim. |
| Players sometimes start playing while unknowingly logged out, and notice only after missed achievements. | [Way to prevent being logged out](https://www.reddit.com/r/RetroAchievements/comments/1rh09j1/way_to_prevent_being_logged_out_of_emulators/), 28 February 2026, opened page; [Dolphin repeated sign-in](https://www.reddit.com/r/DolphinEmulator/comments/1u2muht/constantly_have_to_relog_in_to_retroachievements/), 11 June 2026; [Login failed: No response](https://retroachievements.org/forums/topic/29720?page=1), February–May 2025 discussion. | Keep destination sign-in and requested mode explicit. Reuse the launcher session owner for runtime status. A saved username or a green file result cannot establish tracking. Do not infer a token, network, or server cause from a generic failure. |
| Network synchronization problems are often confused with achievement-code bugs. | [A Guide to Tickets](https://retroachievements.org/forums/topic/31627), 17 July 2025, edited 18 November 2025; [I'm not unlocking achievements](https://retroachievements.org/forums/topic/27810), 2024 discussion. | Keep pending awards separate from save transfer. Link to existing Inbox and support flows rather than add a competing ticket system. |
| Beginning creators may confuse an emulator's playing support with its authoring tools. | [Memory Inspector in RetroArch](https://retroachievements.org/forums/topic/21657), 17 May 2023; [How do I start developing sets?](https://www.reddit.com/r/RetroAchievements/comments/1uprhi1/how_do_i_start_developing_sets/), 7 July 2026. | Keep native authoring handoff as a future connection of the existing Studio tools. Do not add more Studio sections in this iteration solely to duplicate documentation and lessons. |
| Portable players want preparation before leaving a connection, not uncertainty during travel. | [Managing RetroAchievements on the go](https://www.reddit.com/r/SBCGaming/comments/1ncxltx), approximately September 2025, indexed content; [RAOfflineProxy introduction](https://raofflineproxy.com/introduction.html), opened 1 December 2026. | Existing offline preparation and reconciliation remain the owner of cached games and awards. A handoff receipt carries only the pending-count context, never the queues themselves. A future trip pack can connect these owners without promising offline Hardcore. |
| Translation patches can unexpectedly break identification. | [Is translation deactivate retroachievements?](https://retroachievements.org/forums/topic/27422?comment=231977), approximately 2024; [Player Compatibility Testing](https://docs.retroachievements.org/guidelines/content/player-compatibility-testing.html). | Preserve exact selected-copy context in save plans. A different copy requires review; the workbench does not infer save compatibility or perform conversion. Existing approved-test and patch workflows remain the place to resolve file support. |
| Capability depends on the emulator, core, build, platform, and selected sets. | [Multiset announcement](https://retroachievements.org/forums/topic/34021?comment=351672), 2026; [Apple II on Steam Deck](https://retroachievements.org/forums/topic/31582?comment=299231), 2025. | Device names alone confer no support. All five destinations are illustrative; unknown and incompatible scenarios prevent a prepared handoff receipt. |

## Authoritative constraints

- [Global Leaderboard and Achievement Hunting Rules](https://docs.retroachievements.org/guidelines/users/global-leaderboard-and-achievement-hunting-rules.html) permit creating save states in Hardcore for later Casual practice or support evidence. Loading a state is a different operation. A save created or progressed under Casual conditions must not be used to gain Hardcore points. The workbench preserves this distinction without certifying any real save's history.
- [A Guide to Tickets](https://retroachievements.org/forums/topic/31627) distinguishes incorrect/missing achievement triggers from network and mode issues. Existing Help and manual-unlock preparation remain the appropriate guided destinations; nothing is submitted here.
- [Handling Tickets](https://docs.retroachievements.org/guidelines/developers/handling-tickets.html) calls for reproducible evidence and testing both the failure and legitimate triggering path. Save plans are not reproduction evidence.
- [How to Become an Achievement Developer](https://docs.retroachievements.org/developer-docs/how-to-become-an-achievement-developer.html) describes the official junior program and human guidance. A local Studio project or workbench record does not grant a role, claim, review, or permission.
- [RAOfflineProxy](https://raofflineproxy.com/introduction.html) is a prerelease Casual-only companion. The opened documentation and indexed GitHub snippets exposed different version snapshots; this research therefore does not pin a new 'latest' release from search snippets. A local queue record never establishes official acceptance or Hardcore eligibility.

## Implemented workbench contract

The isolated implementation is `dist/save-workbench.js` with styles in `dist/save-workbench.css`. Root integration owns the application shell and route entry points.

### Practice

The workbench reads the selected runtime checkpoint and configured sample environment through the existing public APIs. A practice plan stores a copied source record, its fingerprint, a distinct `demo://` practice path, Casual-only mode, personal notes, and a practice log. Recording an attempt changes only the local practice record. Returning selects the original in the **return plan** and offers the runtime owner's save-history review; it does not reselect a runtime save, change modes, launch an emulator, or grant eligibility.

Source changes remain visible. Existing plan context is not rewritten to match a changed game copy, selected checkpoint, or environment. A new plan may be created from the currently reviewed source. Earlier plans and exportable receipts remain preserved in browser storage.

### Device handoff

Windows PC, Steam Deck, Android handheld, Mac, and Linux PC are destination labels, not detected hardware. The user chooses an explicit sample setup scenario. The review checks source ownership/history, current context, closed session, same player, same selected copy, compatible sample format/core, destination sign-in, requested mode, destination capability evidence, and preservation of an existing save.

**Keep both copies** is the default. **Use source, keep a destination backup** includes an explicit fictional backup path. A newer destination timestamp never silently chooses the winner. Wrong account, unknown format/capabilities, changed copy/core, missing sign-in, or a Casual-to-Hardcore request prevents receipt preparation.

Review and preparation are separate steps. Source, destination, mode, conflict choice, practice revision, running-session context, and pending-award context contribute to the review fingerprint. A changed fingerprint stales the review and earlier receipts remain exportable. A receipt never claims a transfer occurred.

Direct-session pending counts are scoped to the selected game. Offline counts describe the current offline queue across games/devices. These records remain owned by their original queues; they are not included in a handoff export. No progress total changes during planning.

### Public API

`window.RASaveWorkbench` exposes:

- `render(h)`: full section for Sources & saves.
- `homePanel(h)`, `gamePanel(g,h)`: compact entry points into the workbench.
- `handle(action, element, h)`: handles the `savework-` action namespace; returns ownership boolean.
- `input(event,h)`, `change(event,h)`: handle notes, game selection, and labeled plan controls.
- `open(gameId, 'practice' | 'handoff', h)`: selects local context, navigates to Sources, and focuses the workbench.
- `summary(h?)`, `inspect()`: cloned/read-only summaries for integration and tests.
- `reset()`: removes only `ra-hub-save-workbench-v1` state.
- Pure helpers: `practiceProblem`, `makePractice`, `destinationFor`, `validateHandoff`, `receiptFrom`.
- Model readers: `captureSource`, `planModel`, `sourceCurrent`.

Hook contract: `state.games`, `state.mode`, `state.session`, `emu`, `hasAchievementSet`, `esc`, `icon`, `render`, `refreshShell`, `navigate`, `notify`, and `download`. Read dependencies are `RARuntime.saveSummary/environment/records`, `RAGameDetail.runtimeSelection`, and `RAOffline.summary`; runtime save review delegates to `RARuntime.reviewSave`.

## Validation

The initial isolated module check passed `node --check dist/save-workbench.js` and all 12 entries in `node --test tests/save-workbench.test.cjs`. Coverage includes immutable practice lineage, separation from runtime state/progress, blocked unknown histories and mode mismatches, explicit review, source/destination staleness, conflict backups, separate pending awards, persistence/export, missing games, escaped display content, owner-scoped reset, and illustrative platform capability states.

Browser/layout checks and whole-app integration are owned by the root iteration and are not asserted by this isolated module record.
