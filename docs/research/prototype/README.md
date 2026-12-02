# RetroAchievements Hub

An unofficial, interactive launcher prototype inspired by the RetroAchievements website. **Iteration 10 adds the Play hub:** travel packs, credited versioned play guides, and play-along collections connected to personal shelves and game plans. It also includes a runnable local companion with read-only RetroArch observations and an SDK for cooperating achievement runtimes. The charcoal, gold and blue interface, recognizable game artwork, Creator studio, save planning, and source-linked Documentation workspace remain in place.

**The hosted app provides local planning and explicit demonstrations.** Its cache preparation, save records, launch scenarios, sample progress, and award queues remain demonstration data. The downloaded Node helper provides a separate real HTTP/UDP observation path on your computer. Stock RetroArch supplies activity and content name only; account, mode, initialization, loaded sets, and synchronization need an instrumented runtime integration. Pairing does not add that integration to an installed emulator. No RA password is requested, no award is submitted, and live observations do not modify sample progress.

The [iteration 10 report](docs/PLAY-HUB-ITERATION-10.md) covers delivered scope, connected journeys, transfer rules, and freshness boundaries. The [native companion README](native-companion/README.md) provides startup and SDK instructions. Android native packaging, signed desktop installers, automatic emulator setup/login, and an OS-level overlay are not shipped. The fresh [independent finish review](.impeccable/review/audit-v10/finish-review.md) returned **ship**, with no material fixes, for the verified prepared source. Publication remains a separate operation.

The [iteration 9 report](docs/COMPANION-ITERATION-9.md) and [integration proposal](docs/COMPANION-INTEGRATION-9.md) retain the earlier simulated companion and its research. Its [independent finish review](.impeccable/review/audit-v9/finish-review.md) returned **ship** for that recorded version, with no material fixes. That historical disposition does not establish the iteration 10 QA result.

The [iteration 8 report](docs/COMMUNITY-ITERATION-8.md) retains the personal shelf, play-plan and save-planning history and its qualitative forum/Reddit research. Its [final verdict](.impeccable/review/audit-v8/verdict.md) remains **ship at fix-list scope**, resolving the Library shelf-count correction after the original twelve-capture review. The [iteration 7 report](docs/CONNECTED-WORKSPACES-ITERATION-7.md) retains the earlier Home, creator-overview and navigation history.

The [iteration 6 report](docs/DOCUMENTATION-ITERATION-6.md) and [per-source coverage ledger](docs/RA-DOCUMENTATION-COVERAGE.json) record the full-text review of 132 official Markdown documents at commit `6baeb57192906fcb18e84c7fae398dbfca0ff86d`: 119 main documentation pages and 13 WIP/orphaned pages, totaling 989,554 bytes. The claim includes those complete texts and site navigation; it excludes exhaustive review of linked videos, external tools/manuals and text embedded in every image. Baseline gaps in the ledger describe iteration 5; each record's `iteration6` field states the delivered behavior and remaining boundary.

## Find a workspace

Append the route to the Site URL, or use its navigation. Home is the default entry. Game tabs, creator section/project/achievement/test mode, Documentation selections and filters, the Library collection filter and selected shelf, Play hub documents, and companion views use URL state that restores on refresh and browser Back. A restored companion destination does not make its saved observations current.

| Destination | Route | What to try |
| --- | --- | --- |
| Home | `/#home` | Resume an active personal plan, choose a game, inspect local readiness, follow pending work and resume the selected creator project |
| Library | `/#library` | Create and order personal shelves; combine shelf, search and system filters; use favorites, Play next, grid/list/focus views and Scan library |
| Discover | `/#discover` | Choose a session by intent, time and current readiness; search the sample catalog, watch a no-set game and check demo updates |
| Travel packs | `/#play/travel` | Review demo caches, selected saves, personal notes, pinned guide detail and unresolved awards; download an offline HTML reference |
| Play guides | `/#play/guides` | Read credited before-play notes, control spoilers, pin a revision, compare updates, author local guides and exchange JSON |
| Play-alongs | `/#play/together` | Join a theme, create a linked personal shelf, keep private participation notes and make a travel pack |
| Compatibility | `/#compatibility` | Inspect readiness issues and open the relevant file or repair flow |
| Repair queue | `/#workshop` | Review a batch, run verification scenarios, inspect its receipt and use scoped undo |
| Achievements / Your progress | `/#achievements` | Switch Casual/Hardcore viewing, inspect typed milestones and sample account capabilities |
| Inbox | `/#inbox` | Follow release/revision/compatibility notices and recover direct-session synchronization |
| Game workspace | `/#game/metroid/overview` | Open Super Metroid; use `plan`, `achievements`, `files`, `progress` or `help` for an exact tab |
| Emulators | `/#emulators` | Review setup demonstrations, open the existing demo companion, or enter Native bridge |
| Demo session | `/#emulators/companion/session` | Inspect requested versus simulated observed session state, keep your next step in view and try recovery |
| Demo connection | `/#emulators/companion/connection` | Choose a simulated device/profile, inspect capabilities and confirm a single-use demo pairing |
| Demo diagnostics | `/#emulators/companion/activity` | Acknowledge retained history, preview the allowlisted record and download diagnostics JSON |
| Native bridge | `/#emulators/companion/bridge` | Download the local helper; pair from its local page, start RetroArch observation, inspect supported runtime reports and open a companion window |
| Offline play | `/#offline` | Prepare an eligible game, explicitly play in Casual, then reconcile local awards |
| Creator studio | `/#studio/overview` | Start with the current project and its next action, then enter any of the twelve sections |
| Sources & saves | `/#sources` | Prepare a separate Casual practice plan, review a device handoff, and inspect illustrative sources and save provenance |
| Documentation | `/#documentation` | Find and save a guide, follow a starting path, inspect source notes and export all 132 review records |
| Settings | `/#settings` | Set the launch default, watch preference and automatic repair scenario; export/reset sample state |

Exact destination examples:

| Destination | Route example |
| --- | --- |
| Play next collection | `/#library?filter=playLater` |
| A selected personal shelf | `/#library?shelf=<shelf-id>` |
| Chrono Trigger play plan | `/#game/chrono/plan` |
| Chrono Trigger example play guide | `/#play/guides/hub-chrono` |
| One good evening play-along | `/#play/together/one-good-evening` |
| A selected travel pack | `/#play/travel/<pack-id>` |
| Super Metroid files | `/#game/metroid/files` |
| Current project's content coverage workspace | `/#studio/quality` |
| A local achievement's fixture cases | `/#studio/tests?project=<project-id>&achievement=<achievement-id>&mode=cases` |
| Logic lab for a local project | `/#studio/tests?project=<project-id>&mode=lab` |
| Save-protection guide | `/#documentation/library?guide=developer-docs%2Fsave-and-password-protection` |
| Creator guides matching a search | `/#documentation/library?q=save&area=Creator&collection=all` |

Copy the address after selecting the destination to retain its actual local IDs. Play-guide, play-along and travel-pack URLs identify local documents; they do not transfer their content or private notes. Use the matching JSON export/import to share content, and review imported documents on the receiving device. Shelf URLs select browser-local collections; they do not carry their names, notes or members to another browser. A creator URL does not carry a project: it resolves only where that project exists in browser storage. Export/import remains the transfer path; import creates a separate project with new local identities, so select it and copy its new URL. Missing project IDs open the current draft with an explanatory notice. Invalid routes and unavailable guide selections recover to a valid local destination.

The player-facing names are **Casual** and **Hardcore**. Technical values named `softcore` remain for storage compatibility. Changing **View progress** leaves the launch default unchanged.

## Journeys through the update

### Connect a running emulator locally

1. Open **Emulators → Session companion → Native bridge** and choose **Download local companion**. Extract the archive so `native-companion/` and `dist/` are siblings.
2. With Node.js 22 or later, run `node native-companion/server.cjs` from the extracted folder. Open the printed `http://127.0.0.1:3217/#emulators/companion/bridge` address and enter the terminal's one-use pairing code. Use the printed address if you choose another port.
3. Enable RetroArch's **Network Commands**, load your game normally, and choose **Start observation** with the matching UDP port. Activity and content name are the available stock-interface observations. Unknown account, mode, initialization, or set information remains unknown.
4. Use **Open companion window** for a separate browser window, or review and download redacted diagnostics. A cooperating emulator host can supply richer observations through the included SDK; read the [native setup and integration guide](native-companion/README.md) before building that integration.

The helper serves its own local copy of the frontend. Hosted and local browser storage are separate; existing plan/guide/collection transfers are explicit. The hosted Site never probes a local service. The helper does not install or launch an emulator, copy saves, log into RA, submit awards, or provide an Android binary or OS overlay.

### Take a shared theme into your own plan and travel pack

1. Open **Play hub → Play-alongs** and choose an editorial example or import a shared JSON document. **Join and create my shelf** pins a revision and adds locally available games to a personal shelf. Missing games remain visible in the shared list. Your participation status and notes are private; collection exports contain only public theme content.
2. Use **Open play plan** to choose your own goals and write a next step. Browse **Play guides** to pin credited before-play notes. Choose a spoiler level and explicitly opt into optional goal ordering. Personal notes, checklist, status, focus and reveal choices are preserved.
3. From the play-along, choose **Make a travel pack**. Review demo cache availability and selected saves, choose which guide detail and personal notes to include, and acknowledge unresolved awards without clearing them. Review readiness before recording departure.
4. Download the self-contained offline HTML reference. It carries the selected guide text, credits and notes without ROMs, save bytes or live authority. On return, record changed save selections and review unresolved outcomes in their owning workflow. Changed preparation inputs require another review.

Guide and collection revisions require explicit update acceptance. New guide publication does not move a user's pin; a collection update preserves personal shelf edits and participation. The [iteration 10 report](docs/PLAY-HUB-ITERATION-10.md) details the comparisons, privacy defaults, schema boundaries, and import recovery.

### Explore the demo companion and recover a simulated session

1. Open **Emulators → Session companion → Demo connection**. Choose an example device and read the profile's available observations. **Proposed Hub adapter** models richer observations; **RetroArch command interface** models emulator activity and a content basename; **RAOfflineProxy Android status** models aggregate proxy state and is selectable only for Android; **Emulator handoff** supplies no runtime observations. Device labels do not certify native support.
2. Choose **Preview demo connection**, inspect the scope and expiring code, then **Confirm demo connection**. A code is single-use, and connection alone does not establish an active game or tracking. Profile and device choices are locked while a pairing is pending or a connection is retained. Remove the demo connection to choose another profile; activity and pending awards remain.
3. Start a game through the existing launch review, then choose **Check current session**. The Session view separates requested mode from observed game identity, account, mode, initialization and loaded sets. Connection and synchronization detail have their own disclosure. Limited or unsupported fields remain unknown; a successful emulator response is not RA initialization or an award.
4. Try **OS sleep / wake** or **Missed companion update**. Current observations become unknown while the launch intent and personal next step remain. Reconnect when required, then explicitly check again. Reloaded state is history until rechecked. There is no automatic heartbeat or elapsed-time staleness timer; explicit lifecycle actions and scenarios invalidate observations.
5. Try **Login expired**. Record **Simulate sign-in completed**, then check again; no credential is entered. **Quick-resume in Casual** changes the demo runtime mode and requires a reviewed fresh launch before more sample unlocks. **Different game loaded** also requires a new session. Reconnecting, acknowledging history or checking the same session cannot clear a required restart.
6. Use **Focus companion** to keep status, session checks and the existing personal plan in a smaller in-page view. **Show full workspace** returns the navigation. The next-step note, focused-goal count and personal checklist stay under the Play plan owner's existing spoiler and persistence rules.
7. Open **Demo diagnostics**. **Acknowledge** marks a warning as read without resolving its condition. **Preview diagnostics** and **Download diagnostics JSON** produce a functional, bounded export of classifications, capabilities, counts, Booleans and timestamps. It excludes account names, game/session identifiers, pairing secrets, paths, titles, journal notes and raw logs. Nothing is sent.

The [iteration 9 report](docs/COMPANION-ITERATION-9.md) records these demo freshness and recovery rules. Its [native integration proposal](docs/COMPANION-INTEGRATION-9.md) remains historical research. The current [local helper and SDK documentation](native-companion/README.md) defines the implemented observation protocol and its limits.

### Choose a shelf and a session

1. Open **Library** and create a named shelf with a note. Add games, move them earlier or later, then close organization. Names, notes, membership, manual order and deletion undo persist in this browser. Initial illustrative shelves remain labeled as samples until edited.
2. Select a shelf and combine it with a system or title search. All six category badges describe that same shelf/system/search scope before the active category is applied. The page heading and repair summary continue to describe the whole library. Title and progress sorting are explicit alternatives to the shelf's manual order.
3. Open **Discover** and use its session chooser. Choose whether to continue a journey or try something different, a time budget, a shelf and whether setup work or unknown estimates are acceptable. Read the explanation beside each match.
4. The chooser reads the existing file, emulator, runtime and offline readiness owners. A recognized file alone does not make a launch ready. Its stopping-point estimates are editorial examples, not measured playtime, detected location, difficulty ratings or time-to-mastery promises. Paused and satisfied plans can be included explicitly.

### Plan a run at your own pace

1. Open **Chrono Trigger → Play plan** and explicitly start a personal plan. Choose a finish goal and **Active**, **Paused** or **Satisfied for now**. These choices do not change official Beaten, Completed or Mastered awards.
2. Select the stage yourself, organize example goals and put a few in focus. Use **Reveal a hint**, then **Reveal full requirements** only when wanted. Hidden goals also retain neutral accessible control names. These are authored sample groupings, not an official walkthrough or automatic location detection.
3. Review **Before you play** and acknowledge its sample revision. A changed selected copy requires review; missing missable tags never establish that other goals are safe to leave.
4. Add **My own steps**, then write **Where I left off** and **My next step** and choose **Save wrap-up**. Checking a personal step never awards an achievement. Earlier wrap-ups remain available.
5. Choose **Focus on this session** for a smaller browser companion view. Return to Home to resume an active plan with its saved next step. Paused or satisfied plans remain preserved but leave Home's continuation suggestions.
6. Use **Export, import and preserved plans** to transfer Hub JSON. Import preserves the current plan as an earlier copy and clears imported guidance acknowledgements and spoiler reveals. Browser persistence and explicit export/import do not synchronize devices.

### Practice and review a device handoff

1. Open **Sources & saves** or use a game's practice/handoff entry point. Review the selected checkpoint and its known ownership, mode, copy and environment before creating a plan.
2. Prepare a separate **Casual** practice branch, record an attempt and leave a note. The separate path and lineage are illustrative records; no save bytes are copied or changed.
3. Select the preserved original for the **return plan**, then use the runtime owner's save-history review. This does not reselect a runtime save, launch an emulator or grant Hardcore eligibility. A practiced copy never becomes Hardcore merely by changing a preference.
4. For a device handoff, choose a named destination and an explicit sample setup scenario. Review account, selected copy, format/core, sign-in, requested mode, capability and conflict context. Device names are labels, not detected hardware.
5. Keep **Keep both copies**, or explicitly plan to use the source while retaining a destination backup. Review before preparing a receipt. A changed source, destination, practice revision, session or pending-award context makes the review stale; incompatible or unknown prerequisites block receipt preparation.
6. Export the planning receipt if needed. It records reviewed intent and transfers no save or achievement. Direct-session pending counts are game-scoped; offline counts describe their separate queue. Neither queue is included in the receipt.

### Pick up the next useful task

1. Open **Home**. Its feature uses a game from the current collection, confirmed sample progress and the existing file/emulator/runtime checks. Choose another game to change its artwork, written readiness and available action. A ready file can still need launch checks; requested mode remains separate from confirmed session mode.
2. Use **Start here → Play a game**, **Fix a game** or **Create a set** to enter an existing flow. **Hide Start here** and **Show Start here** persist a reversible compact preference. Search, filters, favorites and collection views remain in **Library**.
3. Follow **Pick up where you left off** to a pending session, award synchronization, offline restoration, repair, unidentified copy or Inbox item. These rows derive from existing local models. Completing the compatible-copy choice updates Home's readiness and pending repair count; a pending award remains outside confirmed progress.
4. Open **Creator studio → Project overview**. Review scope, coverage, fixture freshness, self-reported native/review records and maintenance, then follow the next task. A fixture task opens its exact achievement in **Project test cases**, even if Logic lab was previously selected.
5. Use `Ctrl+K` / `Cmd+K` to find a creator section or search all 132 indexed guides. Open a guide, refresh, then use Back to verify that the URL retains the destination. This uses the existing iteration 6 source snapshot; it is not a new documentation review.

### Turn a documented rule into reviewable work

1. Open **Documentation → Find a guide**. Search titles and review notes, choose an area, then compare **Guides · 119** with **Drafts & archive · 13**. Save a guide locally, read its official source or exact reviewed revision, and use its workspace action. The Hub notes are paraphrases; the source remains authoritative.
2. Choose **Start here → Build a thoughtful first set → Open Set quality**. In the teaching project, map the remaining required route to a draft achievement. The required gap count changes, while the version/language/save-slot/asset matrix still shows which observations are missing. Mapping is a plan, not a passed native test.
3. Open **Content review**. Record a goal's purpose, effort, difficulty and scoring rationale, then review relevant risks. Preview a writing correction before applying it. Native source proposals remain separate from preserved originals.
4. In **Change plan**, add a concrete before/after change with its original identity and reason, then freeze the local plan. Editing its material content makes the snapshot stale and requires a new discussion; recorded external outcomes remain self-reported.
5. Open **Test bench → Logic lab & native plan**. Step through Memory/Delta/Prior, compare one changed frame with two collected items, or explore clocks, pointer translation and runtime minimums. **Native test plan** exports planned cases and context without marking them passed. **Project test cases** retains the fixture runner.
6. Open **Review & release** to prepare a junior handoff. Plan approval, implementation evidence and AutoCR acknowledgments have separate requirements. Missing items remain in an explicitly incomplete draft. Review **Assets & credits** provenance and **Maintenance** reproduction, negative and legitimate-completion evidence before taking an official handoff.

### Discover a set, then prepare a session

1. Open **Discover** and **Watch for a set** on **Syndicate**. Choose **Check demo updates** and open **Inbox**. The local release scenario adds a notice; it does not fetch an actual release feed.
2. Follow **Review sample release**, then add the catalog entry to the library. It still needs a compatible local copy; catalog metadata does not identify a ROM. Local watches and Play next are distinct from the **Request on RA** and **Want to Play on RA** links.
3. Open **Super Metroid → Sets & Files**. Explore set dependencies and exclusive selection, then compare a current versus legacy or unverified runtime profile. A requested set can remain selected while the explanation states why it will not load.
4. Review the selected copy, RA identification hash and separate full-file checksum. Recognized dummy/trainer and revoked-support scenarios show why successful identification alone does not establish earning eligibility. Restore the supported-file/current-profile scenario before launching.
5. Launch the demo and inspect its receipt: initialization, requested/confirmed mode, captured environment, selected/loaded sets and support counts. Later selection changes do not rewrite the active session's captured context.

### Understand progress and recover an award

1. Open **Achievements → Your progress**. Switch its viewing mode and try **40% and Beaten** or **90% with a win missing** under **Explore milestone examples**. Beaten follows required progression/win evidence, not the completion bar. Completed and Mastered use the relevant confirmed sample totals.
2. Filter unfinished, beaten, completed, mastered or near-milestone games. **Profile capabilities** demonstrates Tracked, Untracked and Social features muted without disabling earning simply because ranking/social participation differs.
3. In an initialized direct demo session, choose **Simulate connection loss**, then **Record sample unlock**. The local record remains pending and does not immediately increase confirmed progress. The persistent active-session panel keeps initialization, captured mode, changed setup, disconnection, expired-login responses and pending confirmation visible after the dialog closes. Only an accepted demonstration response supplies its last-confirmed time; ending the session removes the panel.
4. **Reconnect & send pending**, or use **Inbox → Direct-session synchronization**. Try Accepted, Already recorded, Login expired or Rejected. Accepted adds credit once; an already-recorded response avoids duplicate credit; blocked records remain available for recovery.
5. Use the game's **Help** tab to distinguish a failure to trigger from a synchronization problem or an incorrect award. Prepare/export a local support package, or create a local maintenance case. The package preserves selected or captured runtime/hash context and says when no session exists. Official tickets/manual unlocks require their own official process.
6. Choose **Prepare manual unlock request** to supply official achievement IDs or URLs, an explicit mode, cause, applicable ticket, proof links and the earned result. Review the completeness findings and preview/download the draft. More than three achievements receive a comma-separated ID list; fictional sample achievements never supply official IDs automatically. No request is sent.

### Verify a repair and protect a save

1. Open **Repair queue**, select the sample jobs and review the plan. Try an input checksum, output checksum or resulting RA identity failure. A correct RA identity does not prove that a binary file is the exact input required by a patch.
2. Start the batch. Failed checks preserve the previous selected copy; other eligible jobs can continue. Pause/resume, cancel pending work, or reload to recover unfinished work in a paused state.
3. Inspect/export the receipt and try **Undo this batch**. Undo changes only recorded repair/setup fields, preserves progress and collection choices, and refuses to replace newer state or an active session's setup.
4. For automatic preparation, enable **Prepare verified compatible copies** in **Settings**, choose a scenario under **Try automatic repair verification**, then scan the library. The scan queues the same verified jobs and receipt path used by manual preparation.
5. Review save history before a mode transition. Ownership, source mode/hash/runtime and unknown provenance remain visible. A fresh Hardcore restart does not change a save's history, and restoring a save never restores or grants official achievements.
6. Open Final Fantasy VII's **Sets & Files** to inspect the multi-disc example. Missing or mismatched modeled media blocks a valid continuity result; the browser does not inspect actual playlist paths or migrate real memory cards.

### Complete the offline loop

1. Open **Offline play**, keep **Windows PC** selected and choose **Start demo companion**. Its experimental qualifier remains visible. Android and Miyoo/Onion have their own qualifications; Steam Deck stays unverified and cannot start this demo setup.
2. Prepare an eligible game while the modeled connection is online. Inspect account/device, preparation time/revision, selected file/hash, sets and runtime context. Changing relevant inputs or cache/configuration state makes preparation stale.
3. Explicitly launch the **Casual** offline session. The global launch preference remains unchanged. Ending the demo records illustrative awards locally, outside confirmed progress.
4. Reconnect and explore Accepted, Already recorded, Login expired and Rejected outcomes. New accepted records update only sample Casual progress; blocked or other-device work is preserved.
5. Stop the companion before returning to direct play. Try the configuration-restoration failure and recovery scenario. A failed restoration stays visible and blocks the modeled transition.

The [RAOfflineProxy integration plan](RAOFFLINEPROXY-INTEGRATION.md) records the inspected upstream facilities and missing adapter work. The Site does not run a native proxy, cache official definitions, rewrite emulator configuration or upload awards.

## The six game tabs

| Tab | Current behavior |
| --- | --- |
| Overview | Game identity, readiness, before-you-start context, file/environment checks, shelves, practice/handoff entry points and launch action |
| Play plan | Personal intent/status, sample stages, focused goals/spoilers, personal checklist/journal, pinned source-linked guide revision and optional ordering, preserved copies and Hub JSON transfer |
| Achievements | Six authored examples per identified game; search, locked/missable/pinned filters, spoilers, inspector and local notes/checklists |
| Sets & Files | Set relationships and selection, runtime capability scenarios, supported copies and labels, checksum/hash distinction, multi-disc and approved-test examples |
| Progress | Game milestones and sample progress, local demonstration leaderboard attempts, official event/ranking/community handoffs |
| Help | Context-sensitive support triage, evidence preparation/export, maintenance handoff, guides, capture/controls/DLC and official policy destinations |

Sample achievement identities, credits, unlock states and examples are not a fetched official set. Inspector planning checkboxes do not award achievements. Live rarity/RetroPoints, unlock timestamps, comments/changelogs, current event deadlines, followed-player activity and comparisons are not populated by the Site. Their official destinations and [production follow-ons](AUDIT-IMPLEMENTATION.md#production-follow-ons) remain explicit.

## Creator Studio

Studio opens on **Project overview**. Desktop navigation groups its twelve sections under **Overview**, **Plan**, **Build** and **Review & manage**; the labeled **Studio section** select exposes all twelve on mobile. The overview summarizes current records without creating evidence, updating project timestamps or saving a draft merely because it was viewed.

The studio retains the **Zebes — a creator study** teaching project with five achievements and 14 fixture cases. Its addresses, traces and definitions are invented; they are unrelated to the official Super Metroid set. Native imports occupy separate projects and do not silently become executable teaching definitions.

| Section | Local workflow and boundary |
| --- | --- |
| Project overview | Derive the next task, scope gaps, coverage, current/stale/missing fixture evidence, self-reported native observations, review records and maintenance from the selected project. Open the relevant existing tool without marking work complete. |
| Set plan | Record intended experience, exclusions, set type/relations, game/set identity, role, claim/author context and external evidence links. Local fields do not confer permissions. |
| Set quality | Map required content to achievement IDs, organize hash/language/save-slot/asset observations, review purpose/writing/risks and preserve revision plans with stale-review detection. |
| Native files | Import one game's supported RACache bundle; inspect native IDs, cached/upstream and local definitions, original files, note differences and provenance; prepare local proposals and download preserved source text. |
| Achievements | Edit teaching achievements, types, points, Core/Alt groups and bounded condition logic; preview a local badge and credit. |
| Memory lab | Search synthetic byte snapshots, bookmark addresses and maintain local notes. Imported shared-note provenance/conflicts remain visible in Native files. |
| Test bench | **Project test cases** replays teaching fixtures, edits synthetic traces and runs regression cases. **Logic lab & native plan** adds six interactive lessons and a planned-case export. Fixture evidence is bound to the tested definitions and traces. |
| Rich Presence | Preview a restricted Lookup/Format/Display subset, compare title/menu/gameplay/ending contexts and export draft text for native testing. Static-output and privacy findings remain local review prompts. |
| Leaderboards | Replay explicit start/cancel/submit/value signals and attempt states. This does not compile full native leaderboard logic or submit a score. |
| Review & release | Separate **Release plan**, **Native evidence** and **Local checks**. Keep plan approval distinct from implementation readiness/code review; check junior handoff requirements, record observations and prepare complete or explicitly incomplete local requests. |
| Maintenance | Keep local cases, reporter/runtime/hash context, original/proposed definitions and reproduction, negative and legitimate-completion observations. A Fixed handoff requires current evidence; a local case never closes an official ticket. |
| Assets & credits | Organize metadata, image slots, source type, capture context, AI involvement, permission, approval source and contribution proposals. Replacing/removing an image clears its previous provenance/review observations. No official upload or credit assignment occurs. |

### Try native sources, evidence and release

1. Open **Native files → Explore a sample bundle**. The new project is labeled synthetic; it preserves the previous draft in the project selector. Inspect **Definitions**, **Code notes** and **Original files**.
2. Compare upstream and local text, prepare a native change proposal, and resolve a note using upstream, imported local text or a local merge. Original source text remains intact. A proposal is a review draft; it is not compiled into the downloaded original.
3. Open **Review & release → Native evidence** and use **Fill an example** or **Add observation**. Record the case, expected/observed behavior, tester/date and environment. Synthetic examples and self-reported native observations stay distinguishable from the teaching fixture runner.
4. Change relevant project content or the recorded environment. Earlier evidence becomes **Needs retest**. Record review attribution and an external URL separately in **Release plan**, then prepare the request or create a local snapshot. The local revision fingerprint is not an RA hash or cryptographic integrity proof.
5. Open **Maintenance** to work with a case. A support package from a game's Help flow can populate the local context. Use official links for actual ticket changes, review, promotion, claim completion or release actions.
6. Review **Assets & credits** before export. Record source and contribution roles; a supplied file or credit string is not proof of rights, policy compliance or official assigned credit.

### Native import and portable drafts

**Import RACache files** accepts supported numbered files from one game: `<GameID>.json`, `<GameID>-User.txt`, `<GameID>-Notes.json` and `<GameID>-Rich.txt`. Import validates the bundle before creating a separate workspace, rejects malformed/mixed-game inputs and preserves unknown native syntax for inspection. It retains original decoded UTF-8 text and native achievement IDs; it does not promise original binary bytes/encoding, parse every native feature, run the source or verify a native round trip. Public API fingerprints are not treated as executable logic.

**Download original file** returns preserved text. **Export source archive JSON** produces `ra-hub-native-source-archive` version 1, a Hub transport container rather than native compiler output. A local change proposal does not rewrite an original download. Continue in the linked native tools to edit, compile and test real definitions.

Hub drafts autosave to this browser. **Save draft** saves immediately; new projects and imports remain independently selectable. Recognized v1 drafts migrate without overwriting their original storage. **Export project** uses `ra-hub-creator-project` version 2; importing Hub v1/v2 JSON creates a new draft and resets trusted test/review state. Preserved native asset identity is separate from newly assigned Hub project/teaching identities.

Hub review packages, memory-note exports, support manifests, repair receipts, native test plans, quality packages and demo-state exports use their own schemas. Revision handoffs, manual-unlock drafts, preserved native-source downloads and Rich Presence draft text are separate formats. None publishes notes, claims, assets or sets. Browser storage is per origin/browser and does not synchronize accounts or devices.

### Teaching evaluator boundary

The evaluator supports integer **Mem**, **Delta**, **Prior** and **Value** operands; six comparisons; Core and Alt groups; Standard, PauseIf, ResetIf and Trigger flags with hit targets; and one Measured condition of the form `memory >= positive constant`, without a hit target. Reads include bits, nibbles, BitCount and supported 8/16/24/32-bit integer sizes/byte orders.

Unsupported definitions are rejected explicitly. Chained flags, pointer/address arithmetic, source arithmetic, AddHits/SubHits, Remember/Recall, BCD, inverted/floating-point reads, raw RA condition syntax and broader Measured combinations require native tools. RACache text import preserves such definitions; it does not make them runnable in this evaluator. No live memory, RAIntegration bridge, RATools compiler, official AutoCR or canonical rcheevos validation is connected. The [creator research](CREATOR-STUDIO-RESEARCH.md) records the sourced workflow and its historical implementation proposals.

## Keyboard controls

| Context | Keys | Action |
| --- | --- | --- |
| Anywhere | `Ctrl+K` / `Cmd+K` | Open or close command palette |
| Command palette | Up / Down, Enter, Esc | Choose, open or close a result |
| Command search | Start with `>` | Limit matches to actions/destinations |
| Focus view with a focused game | Arrow keys, Enter | Move through visible covers and open a game |
| Focus view | Esc or **Exit focus view** | Return to the normal grid |

Focus view preserves current library filters. **Surprise me** opens a ready game's workspace for review. These controls are browser keyboard interactions; there is no native controller bridge.

## Real operations and demonstration state

| Area | Functional now | Remaining boundary |
| --- | --- | --- |
| Hosted planning | Navigation, shelves, personal plans, guide authoring/revisions, play-along participation, travel review and JSON/HTML transfer | No hosted community backend, authenticated authorship, account synchronization or official event entry |
| Local companion | Runnable Node HTTP service, browser pairing, read-only RetroArch UDP adapter and redacted diagnostics | Stock RetroArch exposes activity/content only; no automatic emulator launch, setup or RA login |
| Runtime SDK | Authenticated session-bound observation transport and C observer source for a cooperating host | Requires instrumentation; the helper cannot independently validate a reported RA server outcome |
| Companion display | In-page tracking and a separate local browser window | No OS overlay, always-on-top guarantee, native Android binary or signed installer |
| Travel preparation | Demo cache/save review, revision-bound notes, stale-input checks, departure/return history and offline reference document | No ROM/save/cache bundling, actual save transfer, proxy installation or real offline-cache certification |
| Repair and offline scenarios | Queue state, recovery, receipts, sample verification and conflict-aware undo | No native hashing/patching, file rollback, emulator configuration restoration or award submission |
| Creator studio | Native-text import/inspection/download, bounded teaching evaluation and revision-bound review records | No native compilation, live memory, canonical rcheevos validation, official AutoCR or official publication |
| Official service handoffs | Source/action links and local support/review drafts | Messages, tickets, claims, account actions, uploads and releases require the owning official tools |

The library file picker records names and sizes, without reading ROM bytes. An unknown filename remains unidentified. Native observations stay separate from the sample library and award queues; a reconnect is not an award confirmation. Player-facing mode labels are Casual and Hardcore, with `softcore` retained in technical schemas.

Resetting demo state clears local plans, shelves, packs, guide drafts/revisions, play-along participation, and repair/runtime/player/offline/companion demonstrations. Creator studio drafts and the native helper connection are retained. Keep independent exports of important local content; browser storage is scoped to its origin and does not synchronize devices.

## Run and verify locally

For the hosted-style planning and demonstration app, serve the dependency-free static files:

```sh
python3 -m http.server 4173 --directory dist
```

Open `http://localhost:4173/`. The private Site uses `.openai/hosting.json` and the same static directory. This static server does not provide the native bridge.

For real local observation, use Node.js 22 or later and the included helper instead:

```sh
node native-companion/server.cjs
```

Open the exact `127.0.0.1` address printed in the terminal and pair there. No `npm install` is required. See [native-companion/README.md](native-companion/README.md) for RetroArch configuration, port selection, SDK integration and platform caveats.

### Iteration 10 verification

The complete run passed **293 top-level Node test entries with zero failures**. The launcher lifecycle harness's 30 internal assertions are already within that run and are not added again. All **38 JavaScript modules** across the frontend and native companion passed syntax checks, all **58 local entry-point references** resolved, and `git diff --check` passed. The [verification record](.impeccable/review/audit-v10/verification.md), [test log](.impeccable/review/audit-v10/tests.log), [capture manifest](.impeccable/review/audit-v10/screenshots.json) and [documentation record](.impeccable/review/audit-v10/documentation.md) retain the evidence.

Visible browser checks covered travel cache/save review, offline reference download, departure and return, stale preparation after guide adoption, guide pinning and revision comparison, play-along participation and shelf/travel handoffs, and the native companion download. All **ten final captures** were inspected: five desktop full-page images and five **390 × 844 responsive crops** with a 375px app content area. The guide-reader mobile capture intentionally shows the lower reading area. Physical-device validation is false. The bounded console review found no application errors after excluding extension-owned entries; motion and comprehensive keyboard/accessibility behavior were not established.

The single detector run returned **eight advisories and zero primary findings**. Six concern incumbent shell treatment. The two offline-export type sizes were corrected to 24px/18px in current source; the detector was not rerun. The fresh [independent finish review](.impeccable/review/audit-v10/finish-review.md) inspected all ten captures and sampled source, judged the retained advisories nonmaterial, and returned **ship** with no material fixes. `DESIGN.md`, its sidecar and the artwork provenance manifest remain byte-for-byte unchanged.

Native evidence includes 15 actual loopback HTTP/controlled UDP tests, C-observer compilation against an API-shaped stub, documented CLI startup, and startup from a clean extraction of the final archive. The extracted helper returned HTTP 200 for `/bridge/info`, `/`, `/native-bridge.js`, `/play-hub.js` and `/native-companion.html`. The final package contains **82 files**, is **1,733,362 bytes**, and has SHA-256 `7fb5cfe657871556bfb95f6e27585fdf05bd0e89f83e7ca466e17f9c55e87ef9`. The browser download matched the package at download time; the archive was subsequently rebuilt and source-verified after the two export type-size corrections.

The remote browser could not reach the helper's separate port 3217. **Full live-browser pairing, a physical emulator session and platform certification remain unverified.** Automated transport evidence does not supply those missing checks. The review concerns prepared source and does not claim deployment or publication.

Run the complete automated suite from the project root:

```sh
node --test tests/*.test.cjs
```

### Historical iteration 9 verification

The supplied final iteration 9 run passed **217 top-level Node test entries**, with zero failures. Bundled integration assertions are not added again to that count. The companion core has 18 focused cases, and the launcher lifecycle entry includes six new integration cases covering pairing, capability limits, stale or mismatched evidence, recovery, reload behavior, award isolation and diagnostics redaction. The 14 in-app teaching fixtures remain a separate dataset.

Static checks covered **25 browser JavaScript modules**, **46 resolving local script, stylesheet and asset references** in `dist/index.html`, and a clean `git diff --check`. The [verification record](.impeccable/review/audit-v9/verification.md), [test output](.impeccable/review/audit-v9/tests.log), [capture manifest](.impeccable/review/audit-v9/screenshots.json) and [documentation record](.impeccable/review/audit-v9/documentation.md) preserve the evidence. One detector run produced **seven advisories and zero primary findings**: four incumbent color values, one incumbent radius, an incumbent border/shadow combination and the 24px demo pairing code. The fresh [independent finish review](.impeccable/review/audit-v9/finish-review.md) judged these nonmaterial, inspected all nine captures and returned **ship** with no material fixes. The detector was not rerun, and the design contract was not rewritten to absorb advisories.

The six desktop captures are full-page views. The three mobile captures use a **390 × 844 responsive iframe**, with a 375px app content area after its scrollbar; the recovery capture intentionally shows the lower scrolled region. All final images were inspected. Browser interaction checks include an actual diagnostics JSON download. Physical-device validation is false: these checks do not establish native emulator, live-service, transport or overlay operation. Motion was not independently assessed from still captures, and no comprehensive console or accessibility audit is claimed. `DESIGN.md`, its sidecar and the asset provenance manifest remain byte-for-byte unchanged. The [iteration 8 record](.impeccable/review/audit-v8/verification.md) and [iteration 6 report](docs/DOCUMENTATION-ITERATION-6.md#verification) preserve their historical gates and counts.

## Implementation and documentation map

| File | Responsibility |
| --- | --- |
| `dist/index.html`, `styles.css`, `enhancements.css` | Shell, shared tokens, navigation, library hierarchy and responsive behavior |
| `dist/app.js` | Root navigation/history integration, sample library/settings, shared repair entry points, launch/save flows and integration hooks |
| `dist/navigation.js` | Shared route parsing/formatting for exact game, creator, Documentation and collection destinations |
| `dist/home.js`, `home.css` | Readiness-aware Home model, selected feature, goals, pending work, creator task and responsive presentation |
| `dist/player.js`, `player.css` | Progress/milestones, account scenarios, Discover, watches and Inbox |
| `dist/game.js`, `game.css`, `game-workspaces.js` | Six game tabs, examples/inspector, sets/files/capabilities, multi-disc/testing, support context and handoffs |
| `dist/collections.js`, `collections.css` | Browser-local shelves, stable identities/order, membership and undo, game controls and explainable session chooser |
| `dist/play-plan.js`, `play-plan.css` | Personal plans/status, sample stages, spoiler/focus controls, briefing review, checklist, journal and plan transfer |
| `dist/play-hub.js`, shared styles in `dist/travel-packs.css` | Travel/guide/play-along navigation, Home entry points and shared Play hub layout |
| `dist/travel-core.js`, `travel-packs.js`, `travel-packs.css` | Demo preparation signatures, save/award review, departure/return records, JSON and self-contained offline HTML |
| `dist/play-guides-core.js`, `play-guides.js`, `play-guides.css` | Credited immutable guides, safe spoiler rendering, explicit adoption/update, local authoring and transfer |
| `dist/play-alongs-core.js`, `play-alongs.js`, `play-alongs.css` | Public theme revisions, private participation, linked shelves, import/update review and travel handoff |
| `dist/native-bridge.js`, `native-bridge.css`, `native-companion/` | Local HTTP/UDP service and UI, pairing, runtime SDK/C observer, freshness, companion window and diagnostics |
| `dist/save-workbench.js`, `save-workbench.css` | Separate Casual practice lineage, return planning, device-handoff review/staleness and exportable planning receipts |
| `dist/runtime.js`, `runtime.css` | Initialization, captured direct-session context, persistent tracking status, award queue/outcomes and session evidence |
| `dist/companion-core.js`, `companion.js`, `companion.css` | Existing demo companion state/recovery, focus and diagnostics; navigation also exposes the distinct native bridge |
| `dist/workshop.js`, `workshop.css` | Shared manual/automatic/batch repair verification, pause/recovery, receipt and scoped undo |
| `dist/offline.js`, `offline.css` | Device-scoped preparation/provenance, Casual proxy session, reconciliation and restoration recovery |
| `dist/commands.js`, `commands.css` | Command palette, creator-section and 132-guide search, exact destination handoffs and keyboard navigation |
| `dist/documentation.js`, `documentation.css`, `documentation-data.js` | Searchable source list/detail, saved guides, starting paths, source decisions and reviewed feature-version data |
| `dist/documentation-coverage.json`, `docs/RA-DOCUMENTATION-COVERAGE.json`, `scripts/build-documentation-catalog.py` | Identical downloadable/research ledgers and reproducible catalogue generation from verified review records |
| `dist/studio.js`, `studio.css` | Creator controller, pure project summary/overview, grouped navigation, teaching editor/tests and local projects/import/export |
| `dist/studio-core.js`, `studio-data.js`, `studio-extras.js` | Educational evaluator, synthetic practice data, restricted RP and leaderboard replay |
| `dist/studio-panels.js`, `studio-panels.css` | Teaching Memory lab, RP and leaderboard panels |
| `dist/studio-quality.js`, `studio-quality.css` | Content coverage, hash/asset observations, concept/writing review, revision proposals and frozen-plan state |
| `dist/studio-lab.js`, `studio-lab.css` | Six synthetic/calculator lessons and native test-plan export within Test bench |
| `dist/studio-lifecycle.js`, `studio-lifecycle.css` | Native text import/diffs, scoped plan/implementation evidence, junior review, maintenance, source-bound media provenance and credits |
| `tests/*.test.cjs` | Browser state, routes, summaries, shelves, play plans, save planning, evaluator and integration boundaries |
| `dist/assets/asset-sources.json` | Existing artwork sources and provenance; unchanged, with no new raster in iteration 10 |
| `PRODUCT.md`, `AUDIT-IMPLEMENTATION.md` | Current product contract, audit coverage, source decisions and production follow-ons |
| `docs/PLAY-HUB-ITERATION-10.md`, `native-companion/README.md`, `.impeccable/review/audit-v10/` | Current Play hub scope, connected journeys, privacy/freshness/import boundaries, local startup/runtime protocol, verification and independent finish/documentation records |
| `docs/COMPANION-ITERATION-9.md`, `docs/COMPANION-INTEGRATION-9.md`, `.impeccable/review/audit-v9/` | Delivered companion behavior, primary-source native contract, tests, captures, diagnostics example and independent finish/documentation records |
| `docs/COMMUNITY-ITERATION-8.md`, `docs/COMMUNITY-RESEARCH-PLAYERS-8.md`, `docs/COMMUNITY-RESEARCH-CONTINUITY-8.md`, `.impeccable/review/audit-v8/` | Community evidence, delivered player workflows, verification, captures, full finish review and F1 verdict |
| `docs/CONNECTED-WORKSPACES-ITERATION-7.md`, `.impeccable/review/audit-v7/` | Home/Studio/navigation scope, verification, captures and independent finish/documentation records |
| `docs/DOCUMENTATION-ITERATION-6.md`, `.impeccable/review/audit-v6/` | Full-text review scope, delivered workflows, verification, captures and independent finish/disposition records |
| `DESIGN.md`, `.impeccable/design.json` | Preserved incumbent visual system and component previews |
| `CREATOR-STUDIO-RESEARCH.md`, `RAOFFLINEPROXY-INTEGRATION.md` | Historical source-backed research and native integration constraints, with Iteration 5 status notes |

Production release work still needs cooperating emulator integrations, OS-specific lifecycle/packaging and validation, signed installers, Android service integration, secure account/API contracts, real identification/patch/save integrity, verified native serialization, and current official permission/upload contracts. The included local helper establishes a bounded observation path; it does not complete those release requirements. [AUDIT-IMPLEMENTATION.md](AUDIT-IMPLEMENTATION.md) maps the implemented model and official handoffs to the preceding audit without claiming those integrations already exist.

Game names, artwork and the RetroAchievements mark belong to their respective owners. This is an unofficial concept; existing art origins are recorded alongside the assets.
