# Community-informed player experience — iteration 8

Prepared December 1, 2026. This report describes an iteration of the existing RetroAchievements Hub prototype, not a released native launcher.

## Direction

The user requested ambitious improvements based on RetroAchievements forums and Reddit. The research sampled concrete requests and problem reports, then compared them with the existing prototype. These are qualitative signals, not a representative survey or a measured ranking of community demand. Posts can contain mistaken technical explanations; official documentation supplies the rules used in the design.

The selected experience is: choose a game from a manageable shelf, make a plan at your own pace, reveal only the guidance you want, preserve a useful note for your next session, and keep practice and device-transfer decisions attached to save provenance. This extends existing Library, Discover, game, Home and Sources & saves routes rather than adding top-level navigation.

## Evidence and product decisions

| Observed need | Source | Product decision |
| --- | --- | --- |
| Want to Play becomes a large undifferentiated backlog; a player asks for a childhood-games checklist. | [Personalized lists?](https://retroachievements.org/forums/topic/38514?comment=449789), November 23, 2026. The engineer reply says native support is intended eventually. | Local named shelves, explicit membership and ordering, and a session chooser. Keep official Want to Play separate. |
| Missable requirements can be needed long before their unlock; players disagree that another severity label would help. | [Missable Achievements Solution](https://retroachievements.org/forums/topic/35290?comment=377564), April 6, 2026. The thread includes criticism of the proposed classification and requests for better guides. | Ordered, manually selected planning stages and spoiler-controlled reminders, not an invented official missable severity system. |
| Players request chronological ordering and area-level warnings without story spoilers. | [Reddit missables discussion](https://www.reddit.com/r/RetroAchievements/comments/1eodulx), August 2024; [Super Mario RPG ordering discussion](https://retroachievements.org/forums/topic/259?comment=416170), May–August 2026. | A Play plan with a current stage and deliberate hint/requirement reveal. Sample routes remain explicitly authored examples. |
| Set-specific instructions about game settings and saving can be buried in forum/comments. | [Developer’s Notes feature request](https://retroachievements.org/forums/topic/38410), November 14, 2026. | A Before you play briefing with a review acknowledgement attached to the sample revision. Do not invent an official developer-notes API. |
| A player feels obligated to return to nearly finished sets; others prefer leaving them behind. | [Reddit completion-pressure discussion](https://www.reddit.com/r/RetroAchievements/comments/1esqb26), August 2024. | Personal intent and Active / Paused / Satisfied for now, separate from official Beaten, Completed and Mastered. |
| Players want useful notes beside achievement tracking rather than repeatedly switching windows. | [RetroAchievements overlay](https://www.reddit.com/r/RetroArch/comments/1pa8an7/retroachievements_overlay/), November 2025; [CheevoDeck](https://retroachievements.org/forums/topic/37433), September–November 2026. | A focused browser companion view and return-to-game journal. A native overlay and cross-device service remain future work. These ideas have existing precedents. |
| Casual practice can accidentally overwrite a checkpoint intended for Hardcore. | [Hardcore Saves Question](https://www.reddit.com/r/RetroAchievements/comments/1vzudvc/hardcore_saves_question/), August 27, 2026; [Practicing on Softcore](https://www.reddit.com/r/RetroAchievements/comments/1lp0qn9). | A separate simulated Casual practice branch with preserved source context and an explicit return to the original planning record. |
| Transferring personal saves between a PC and handheld raises questions about account, format, conflict and mode. | [Question about saves](https://www.reddit.com/r/RetroAchievements/comments/1sn6mzs/question_about_saves/), April 16, 2026; [Sync your saves between devices](https://retroachievements.org/forums/topic/30273). | Reviewable device-handoff plans with named prerequisites, source/destination context, conflict choices and stale-review invalidation. |
| An unnoticed expired emulator login can mean playing without achievement tracking. | [Way to prevent being logged out of emulators?](https://www.reddit.com/r/RetroAchievements/comments/1rh09j1/way_to_prevent_being_logged_out_of_emulators/), February 28, 2026. | Persistent active-session tracking status based on existing demo initialization, captured mode, setup, connection and award responses. No generic failure is diagnosed as a specific network/token cause. |

Some Reddit threads were available through indexed search text while direct page retrieval failed. Those are identified in the supporting [player research](COMMUNITY-RESEARCH-PLAYERS-8.md) and [continuity research](COMMUNITY-RESEARCH-CONTINUITY-8.md) records. The research does not claim an exhaustive read of Reddit or all forum history.

## Rules that shape the UX

- [Achievement Set Requirements](https://docs.retroachievements.org/guidelines/content/achievement-set-requirements.html) recommends Missable typing but does not require it. A lack of tags is not evidence that a set is free of missables.
- [Achievement hunting rules](https://docs.retroachievements.org/guidelines/users/global-leaderboard-and-achievement-hunting-rules.html) permit creating save states in Hardcore for later Casual practice. Casual-progressed save files must not be used to gain Hardcore points. Copying a record never upgrades its history.
- Game saves and achievement awards remain separate. A restored/transferred save does not retrospectively award actions. The existing launch and award owners remain authoritative within the demonstration.
- Community opinions about challenge, grind or completion are preferences. The chooser does not turn rarity or RetroRatio into objective difficulty, and sample time-to-checkpoint hints are not promised mastery durations.

## Implementation and verification

The iteration implements four connected improvements inside the existing navigation:

| Workspace | Delivered behavior |
| --- | --- |
| Library and Discover | Named shelves with notes, membership, ordering, removal undo and a stable route; all six category badges use the selected shelf/system/search scope before category filtering, while heading/repair totals remain global; an explainable chooser uses personal intent, available time, shelf membership and current launch checks. |
| Game → Play plan | Personal finish goals; Active, Paused and Satisfied for now; manual sample stages, focused goals, deliberate spoiler disclosure, a separate personal checklist, before-play guidance and a saved next-step journal. Local JSON import/export preserves earlier plans and clears untrusted review acknowledgements. |
| Home and active sessions | A compact continuation from an active plan; persistent tracking status for initialization, mode, changed setup, disconnected service, expired-login responses and pending confirmation. Status derives from the existing demo runtime and response records. |
| Sources & saves | A separate Casual practice plan with original lineage and notes; reviewable device-handoff plans with context checks, keep-both conflict handling, stale-review invalidation and exportable planning receipts. |

All **198 top-level automated test entries pass**. All **23 browser JavaScript modules** pass syntax checks, and all **41 local script/style references** resolve. Desktop and responsive mobile journeys were inspected; the mobile evidence is a 390 × 844 browser iframe with a 375px application content area, not a physical Android test. New state recovery and stale-review regressions were added when the semantic review found concrete defects. The complete [verification record](../.impeccable/review/audit-v8/verification.md), [test output](../.impeccable/review/audit-v8/tests.log) and [capture manifest](../.impeccable/review/audit-v8/screenshots.json) preserve that evidence.

The Impeccable detector ran once and reported **72 advisories with zero primary findings**: 29 color, 41 type-size, one radius and one border/shadow combination. The [independent finish review](../.impeccable/review/audit-v8/finish-review.md) inspected all twelve captures and the detector output, judged the advisories nonmaterial for this extension, and requested one material correction, **F1: align Library filter counts with the selected shelf**. The correction gives all six badges the same shelf/system/search scope as the results before applying the active category; heading and repair totals remain global. Bundled regressions cover the two-game shelf, a title search, an empty shelf and restored whole-library totals without changing the 198 top-level test count.

The [final verdict](../.impeccable/review/audit-v8/verdict.md) resolved F1 and returned **ship at fix-list scope** after inspecting the correction, its regression and the replaced desktop/mobile Library images. It did not repeat the whole-surface review or run the detector again. Seven desktop and five responsive captures remain the visual evidence. The final mobile Library capture shows the scrolled selected shelf, filter row and two game cards, replacing the earlier organizer view. Motion was not independently assessed from still captures. The [documentation record](../.impeccable/review/audit-v8/documentation.md) records the final documentation scope. The incumbent visual system and artwork are retained; this is prepared source, with publication handled separately.

The existing 132-document review remains its pinned iteration-6 snapshot; this iteration researches community needs and checks the specific official rules above. It is not a second exhaustive documentation crawl.

## Bigger follow-on opportunities

1. **A native companion bridge:** real initialization/account/mode observations, wake/reconnect checks and an optional in-game overlay, using supported emulator integrations rather than guessed process state.
2. **A travel pack:** review prepared offline games, applicable saves, local notes, cache freshness and unresolved awards together. RAOfflineProxy remains Casual-only; actual adapters and server outcomes must be observed.
3. **Source-backed community play guides:** versioned before-play notes, optional ordering and spoiler layers with provenance and contributor review. The launcher must preserve author credit and not promise completeness.
4. **Event goals and play-along collections:** official event references and eligibility alongside a personal plan. Existing RA events, following and comparison capabilities should be connected rather than presented as absent.
5. **A guided creator/native-tools handoff:** connect existing native import/export, memory notes, test plans and recorded observations. Most authoring mechanics already exist in the prototype; additional tabs would add little value.

## Boundaries

Browser-local shelves, plans, journal edits, checklist state, validated imports/exports and model transitions are functional. Compatibility, game progress, routes, device settings, save records, practice copies, handoff execution and service responses use illustrative or recorded local data. No ROM is patched, emulator launched, save copied, credential entered, ticket submitted or official achievement awarded by this Site. No real cross-device synchronization, native overlay, live heartbeat, automatic player-location detection or complete official walkthrough is implied.
