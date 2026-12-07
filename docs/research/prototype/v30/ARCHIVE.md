# Prototype version 30 reference

Published **December 6, 2026 (America/New_York)** at the existing [RAbbitDen prototype](https://retroachievements-hub-concept.boburning.chatgpt.site/#home), Site version **30**, source commit **`28e4643ac360fec6896fda32c3f0ebfebda9866b`**. The successful release receipt records `2026-12-07T02:31:39.985335+00:00`. [Prototype alignment](../../../PROTOTYPE-ALIGNMENT.md) carries the accepted requirements into the application. [Issues](https://github.com/boburning/rabbitden/issues) and the [Project](https://github.com/users/boburning/projects/2) own live delivery status.

This reference summarizes the accepted design changes and their evidence boundaries. It does not copy the private comparison, screenshots or runtime data into the public application repository. Earlier version [14](../ARCHIVE.md), [24](../v24/ARCHIVE.md), [26](../v26/ARCHIVE.md) and [28](../v28/ARCHIVE.md) archives remain unchanged. All 93 scope IDs and the original F1 acceptance remain intact.

## Comparison provenance

The second review compared original v29 source `defed629d4a4989f2f700acf6357b80fb035b8dc` with the latest supplied Claude Next2 archive, SHA-256 `d7aac3270302360a1689c4132420be5477b51e9a26add34ebe6c6685159e5e8a`. The private artifact's current contents were not independently refreshed. Supplementary Next3 material did not replace that baseline.

The source reports live under `docs/reviews/claude-second-review/` at the recorded prototype commit. These digests identify the reviewed bytes; this public summary is newly written and is not a verbatim archive of those reports.

| Source report | Bytes | SHA-256 |
| --- | ---: | --- |
| `AUDIT.md` | 25,299 | `83421242d9dbeec383a9b4afa9a88a81b469d140e0eb6df1bb30163619201253` |
| `DESIGN-DECISIONS.csv` | 10,979 | `a25df1a40b8c1156d06d95d4a53f275201fd6b80714386a10bcb2e2aa95cda4b` |
| `ACCEPTANCE.md` | 14,474 | `fb052df41e1dc80c04354f61548ea25627cdef1d023923cb6478198448a514e2` |

## Accepted behavior

These refinements apply when each corresponding application feature is implemented. The prototype demonstrates the named browser behavior. Its release does not establish native delivery or close an issue.

### Shared identity and navigation

Keep RAbbitDen's palette, typography, artwork treatment and useful information density. Apply task improvements through the existing domain and interface owners. Home identifies the active session before a saved Home choice and restores that choice when the session ends. Show unfinished work as a counted preview with access to the complete list. Optional orientation retains its reviewed/skipped steps and position without changing readiness.

Use one global command search for games, tools and guides. Keep Library search local. Keyboard selection focuses the destination heading; Escape returns to the trigger. Setup, Settings and Discover retain shared local navigation across their specialist pages, including narrow layouts. Owners: #21 and #28, with each destination's existing issue.

### Browse, goals and history

Start comparison from catalog/Library results using the same shortlist. When adding a comparison requires replacement, offer explicit choices and Undo. The prototype's three-game shortlist is not a production cap. Phone comparison groups values by criterion. Want to Play accounts for every known entry exactly once. Place existing Archive and Play next actions beside the item without duplicating their state owners.

Keep an objective's inspector beside its row, and give narrow plans full-width notes with a visible journal entry. Working on and Awards link to the existing plan and trophy owners. Preserve viewed-set and launch-set separation. Upcoming-objective spoiler levels and reversible reveal reset retain the broader Blind rules.

Memories can begin with a dated note and optional image or canonical event reference. Ended local sessions use unique session/event IDs, including multiple sessions on one day. Carry the chosen history period into recap authoring. Local history never creates official progress. Owners: #12, #28, #29, #32, #34 and #35, with shared artwork in #415.

### Setup, launch and recovery

List all recorded save histories without creating entries while rendering. An ordinary first or materially changed launch reviews one complete request containing copy, checkpoint or fresh start, sets, requested mode, emulator and account context. Preserve that draft through save, Files, set and repair detours. Session-only mode changes leave the saved default intact. An unchanged, qualified recorded Continue uses current checks and avoids a redundant generic confirmation.

Ordinary starts, returns and successful repairs converge on one current Session page. Keep its frozen request separate from later runtime observations. Use the same readiness result on Home, Library, game pages and launch. Direct and proxy pending evidence may share an Inbox read view, while their identity, provenance and unconfirmed outcomes remain separate.

Show the exact retained preparation step, completed checks and publication/selection state. Travel presents departure blockers and remedies before deeper detail. Source/emulator check timestamps change only after an explicit check. Keep completion controls usable when dialog feedback appears. Owners: #14, #15, #16, #24, #27 and #31, with #21 for shared interactions.

Backup preview describes semantic changes even when record counts or displayed sizes match. Unchanged owners can collapse. Apply the preview to the actual core-supported restore scope under #10. Retain whole-workspace SQLite restore/replacement, keep-both recovery, destination backups and conflict-aware undo. The prototype's per-owner selection does not imply partial native restore. The prototype's file intake reads actual selected bytes for a SHA-256 receipt, followed by review. This does not establish RA identification. Its 20-file, 32 MiB-per-file and 64 MiB-batch limits are browser-demo bounds; #9/#11 retain measured production resource policies and visible failure outcomes.

### Creator work and evidence

Make the project inventory and game/set/project identity readable. Stage native input as a report before creating a separate project; Cancel leaves the inventory unchanged. Supported UTF-8 input preserves original BOM and line endings separately from the parsing view, rejects malformed bytes and clears a stale staged report. Changed/new/unchanged definitions remain inspectable. This preservation contract does not imply arbitrary encoding support or edited native serialization.

Verify provides addressable native-evidence, synthetic-case and execution views. Keep each selected case's purpose, expectation, frames and result together. Edits make dependent evidence stale until explicit replay or observation. Opening a view cannot mutate content revisions. Persist named Rich Presence current/previous fixtures and bind leaderboard conditions and Value evaluation to explicit inputs. The prototype's bounded evaluator does not establish canonical rcheevos semantics.

Release snapshots show semantic added/changed/removed records. Missing comparable legacy fields stay unavailable. Asset and review summaries link to the exact next workspace without certifying rights or approval. Owners: #22, #23, #25 and #26. Portable work remains available independently of qualified live native tools.

### Documentation and community

Retain the complete 132-document historical reference with its original source dates and review limits. Add topic groups, scoped counts, exact workspace actions and explicit related-document links under #13. Preserve URL queries and filtered-reader return with useful focus.

Community links to existing Guides, Play-alongs and Events. Follow preferences and comparisons use their actual data scope. The prototype's six authored goals cannot supply full-set progress. Guide/play-along filters survive URL navigation. Acknowledge a specific guide update without moving the pin, and alert again for a later revision. Keep acknowledgement, adoption and before-play review freshness separate under #30, with community in #34.

## Remaining comparative differences

The review found seven further advantages in the supplied Next design. They remain required follow-through in the existing owners, and are not delivered by v30. This ownership reference contains no live status or duplicate completion checklist.

| Remaining behavior | Existing owner and boundary |
| --- | --- |
| All-set progress on one game summary | #12 supplies canonical set/progress coverage; #29 presents it. Deduplicate shared sets and preserve unknown coverage. The selected-set view alone does not satisfy this summary. |
| Personal best in the leaderboard chooser | #34, with #29 presentation and #12 account data. Show the sourced score beside its scope/freshness; selected detail alone leaves this scan task incomplete. |
| Per-game friends and guides | #34, with #30's guide owner and #29's game context. Aggregate only matching canonical identities and show partial/unavailable coverage. |
| Shareable comparison selections | #32 with #28's Router state. Preserve validated game IDs through a URL and browser navigation; the locally retained shortlist alone does not transfer selections. |
| Project archive/restore and row management | #22. Retain project identity, authored content and evidence through archive/restore; the project inventory alone does not provide this lifecycle. |
| Merge native input into an existing project | #23 with #22 persistence. Review source/destination identity, comparison base and conflicts before an explicit recoverable merge. Creating a separate project is a different operation. |
| Edited native User.txt and Rich Presence output | #23, with #26 review handoff. Define supported syntax, preserve unchanged lines and provenance, review changes and qualify parser/serializer round trips. Original-text download, Hub JSON and proposals are separate exports. |

The narrow Creator leaderboard also has an unresolved layout defect owned by #21 with #23. Its iframe document reported 715 px scroll width in a 375 px content viewport. Visible body/app-shell controls fitted and tables had local scroll wrappers, but the cause was not established. Preserve this specific follow-up; do not claim every narrow layout passed.

## Evidence boundary

| Evidence from the v30 release | What it establishes |
| --- | --- |
| 475 passing Node test entries, zero failures or skips | Prototype model/controller checks at the recorded source; not application acceptance or native runtime tests. |
| 64 browser JavaScript syntax checks; 121 resolved entry references | Static checks of those source files/references; not every generated link or browser compatibility. |
| 94 route/state inventory entries: 28 player, 33 operations, 33 Creator/shell | Review inventory, not tests. It contains 83 distinct original URLs, 72 supplied-design URLs and 92 URL pairs. |
| Executed browser scenarios | Representative launch/session, keyboard search, comparison, memory, import, verification and documentation paths. A 390px iframe is a responsive browser observation. |

The historical 636-row capability inventory and screenshot counts are not acceptance counts. The second review broadened the earlier selected-workflow comparison and corrected its claim of exhaustive live review. It did not execute every state combination. Appearance preferences and sample data differed between builds, so relative fold counts were not controlled measurements.

This comparison did not test screen readers, physical devices/controllers, Safari, Firefox, a real RA account, native emulator/helper transport, RA hashing, real patch/save transfer or official unlock/score submission. Some races, malformed inputs and recovery paths have source/model evidence only. Native acceptance remains with each issue and its own production evidence. This documentation update does not rerun or supersede those results.
