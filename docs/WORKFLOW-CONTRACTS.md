# Retained workflow contracts

Recorded **2026-12-02** during the [conversation audit](CONVERSATION-AUDIT.md). These clauses promote consequential details from the prototype and recovered conversation into the implementation handoff. They supplement the [feature inventory](PRODUCT-SCOPE.md), [integration contracts](INTEGRATIONS.md), and [roadmap](ROADMAP.md). **They describe required behavior when the corresponding feature is implemented; they do not claim those features exist in F0.**

The **2026-12-03** [prototype alignment audit](PROTOTYPE-ALIGNMENT.md) adds WF-09 and WF-10 for the achievement experience and Home continuation retained in Site v24. Existing scope and issue owners remain unchanged.

The **2026-12-04** update carries the published v26 game-type, set, preparation and play-flow behavior into WF-11 and the related clauses below. All 93 scope IDs retain their existing owners.

The later **2026-12-04** update adds WF-12 for the published v27/v28 Discover, Library and shared game-page requirements. It preserves those scope owners and the earlier native acceptance boundaries.

The **2026-12-05** RA coverage review adds WF-13 for account access, development interests, requests, support follow-up, awards, events and recap handoffs. These refinements stay within the existing scope IDs and delivery issues; they add no F1 gate.

The **2026-12-06** approved follow-through extends WF-13 with RA checklist exchange, official content advisories and Achievement Groups, creator feedback, and precise claim, privacy, notification, revision and time semantics. The [integration reference](INTEGRATIONS.md#ra-capability-follow-through--2026-12-06) retains the December 5 source evidence and qualification limits.

The **2026-12-06** [v30 reference](research/prototype/v30/ARCHIVE.md) refines these existing contracts for active-session Home priority, retained launch requests, shared navigation, Creator evidence and guide acknowledgement. It preserves all 93 scope IDs and original F1 acceptance. Its remaining comparison gaps and narrow Creator overflow retain existing issue owners; prototype publication does not establish application delivery.

Historical recommendations, prototype demonstrations, official authority, and actual native observations have different status. Use current, versioned sources when implementing policy-sensitive behavior. Do not embed the archive's eligibility thresholds, vote windows, platform lists, or tool versions as timeless constants. A source-linked handoff can satisfy a workflow boundary without recreating an official service.

## WF-01 — Player compatibility testing

Related scope: **RUN-10, LIB-02/08, PLAY-08**. This is a distinct player workflow, separate from ordinary support tickets and Creator hash-extension work.

Keep a candidate request, an approved tester assignment, local test observations, and official hash support as separate states. A request carries the patch/source, candidate category, reason, and completion or mastery commitment. An assignment records the maintainer/source, required game/set/copy, emulator/core/build, deadline and additional requirements. A local checkbox or a completed checklist cannot grant the Tester role or make a hash officially supported.

Bind each test/retest observation to the assigned copy and environment, the relevant achievement and its current definition. Changing a copy, patch, set, runtime or other material test input makes affected evidence stale. Preserve useful save references and failures; route assigned-test feedback to the maintainer according to the current program instead of automatically filing ordinary broken-achievement tickets for a test-only hash. Completion produces a reviewable result handoff, not automatic support or publication.

Retrieve the current candidate/program rules before use. The historical player program's patch categories differ from developer hash-addition rules; do not flatten them into one permission flag.

Sources: [prototype product](research/prototype/PRODUCT.md), [official audit implementation](research/prototype/AUDIT-IMPLEMENTATION.md), [iteration 6](research/prototype/docs/DOCUMENTATION-ITERATION-6.md), and the pinned coverage entry `guidelines/content/player-compatibility-testing` in the [source ledger](research/prototype/docs/RA-DOCUMENTATION-COVERAGE.json).

## WF-02 — Optional remote library and save continuity

Related scope: **LIB-07/11, SAVE-01/03/04**. RomM was the first optional server recommendation. It is a planned integration candidate, not required infrastructure or an assertion that the user owns a server. The later accepted sequence still puts **local backup, restore and export before broad cross-device synchronization**.

For an opted-in, user-owned provider, retain the browse → select/download → keep available locally journey. Distinguish remote metadata, available remote bytes, an in-progress transfer, and a verified local copy. A user can select copies to retain locally. Downloads reuse shared jobs, deduplication and receipts; failed or interrupted downloads cannot be launched as complete. Source identity, local integrity and actual RA identification remain separate checks.

Later qualified save continuity compares available saves before launch and snapshots/offers completed-session saves afterward, including provider upload under the established sync policy. Bind saves to game/file, account, emulator/core/build and format. Preserve local and remote versions on conflict, default to keep-both, and record the destination backup and transfer outcome. Do not assume a state file is portable or that copying bytes proves it can be loaded. Refresh supported progress after the session through its actual owner.

This selected transfer from the user's own source differs from searching for or acquiring a replacement ROM as a compatibility repair. Do not add arbitrary download discovery, a mandatory server, a paid service or a new immediate F1 gate.

Sources: the reviewed initial proposal, prototype requests, and later planning attachment; their [public provenance](SOURCE-PROVENANCE.md#private-planning-sources) identifies the private originals. The accepted behavior is specified above.

## WF-03 — Player counts, preferences and attributed context

Related scope: **LIB-03/04, RUN-01/05, PLAY-03, UX-01**.

- Each count names its scope. Game-category badges share the shelf/system/search scope **before** the active category is applied. Heading and repair totals remain explicitly whole-library totals. Shelf choices count active members. The current F0 folder and filtered-result counts retain their own documented scopes; do not force unrelated counts to match.
- Subset preferences preserve account defaults and explicit per-game overrides. Requested sets and actually loaded sets remain separate. Do not infer successful upstream preference writes from a local selection.
- Game classifications can overlap without duplicating a game. Keep set scope independent of game type. Viewing a set does not select it for play; a deliberate target action resolves its required dependencies under WF-11. Keep requested, eligible and actually loaded sets distinct.
- Notification profiles name their game/device scope and inheritance. Define deterministic precedence before implementation; show the effective profile and why. A scoped editor or preview is not evidence that an emulator accepted the configuration. Each choice resolves independently from the narrowest saved profile that sets it: game on this device, then game, then device, then Everywhere, then the built-in default. A game-on-device profile covers a game's screen choices for one device. A preset fills choices when a profile is saved; it does not add another layer at resolution time.
- The game Overview retains source-attributed contributor roles and the official contributor handoff. Studio's credit editor does not replace player-visible credits.
- Readiness includes required BIOS/support files, save-format compatibility and unresolved save conflicts where the adapter can observe them. Missing or inaccessible prerequisites remain explicit. Do not distribute BIOS files or infer valid prerequisites from a game title.

Supported live-data follow-ons remain conditional: rarity/RetroPoints, official unlock dates, achievement comments/change history, and profile/system summaries. Show source, freshness, privacy and incomplete coverage. Unavailable data stays unavailable. The current prototype contains authored examples of these records, with explicit sample labels. Those examples do not establish live data feeds or new foundation prerequisites.

Sources: [initial proposal](SOURCE-PROVENANCE.md#private-planning-sources), [player community iteration](research/prototype/docs/COMMUNITY-ITERATION-8.md), [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [library iteration](research/prototype/docs/ITERATION-13-LIBRARY.md), and [production follow-ons](research/prototype/AUDIT-IMPLEMENTATION.md).

## WF-04 — Spoiler transitions and set-change review

Related scope: **UX-03, DIS-07, PLAY-06, COM-02**.

Enabling global Blind immediately closes already-open spoiler disclosures across the local plan, guide reader/editor, discovery, friends, notifications and companion. Hidden text must not leak through accessible names or imagery. A fresh deliberate per-item reveal remains possible. Merely hiding future disclosures leaves already-open content exposed and does not satisfy this transition.

An imported plan starts with spoiler reveals and briefing acknowledgements cleared, while the previous local plan remains recoverable. Ordinary adoption of a newer guide revision preserves the user's existing local choices unless the global preference changes. Importing another workspace and updating a locally adopted guide are intentionally different operations.

Set-change review distinguishes **proposed** and **released** revisions, explains affected goals, permits local proposal following, and preserves the active personal plan while the user reviews a comparison. A proposal cannot alter the current run or become released metadata. Reveal titles deliberately under the same spoiler policy. Official set changes, guide revisions, personal plan adoption and point-history adjustments have distinct owners.

If a viewed set becomes unavailable, retain its progress and notes and explain any browsing fallback. Keep an unavailable launch selection visible and blocked until the player deliberately chooses another target. A display fallback cannot silently change the next session.

Sources: [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [library disclosure fixes](research/prototype/docs/ITERATION-13-LIBRARY.md), [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), and [prototype product](research/prototype/PRODUCT.md).

## WF-05 — Companion and native capability boundaries

Related scope: **RUN-06/07, OFF-01/02, STU-12, UX-01**. The [integration contract](INTEGRATIONS.md) and [architecture trust boundary](architecture/README.md#security-and-privacy-by-design) remain authoritative.

Qualify player observations, overlay rendering, portable source editing/compiling, and live developer memory/control operations separately. Opening Studio or a companion cannot enable debugger/write/freeze/frame-advance facilities, change the emulator's mode, or certify a valid Hardcore session. A supported developer operation must respect the actual tool, authority and observed session constraints. Display preferences may suppress notifications; they do not silently disable runtime services required by the selected mode. Portable editing and supported read-only observation retain their independent capabilities.

Keep companion transport, runtime initialization/account/game/mode, network reachability and RA synchronization as separate observations. An explicit expired-login response can establish expiry; an ordinary transport failure cannot. A non-null/dummy game record or a matching filename does not establish identity. Source observation time and local receipt time differ, and a synchronization callback cannot renew an unrelated snapshot's freshness.

Game/account mismatch and restart requirements remain latched through disconnect, reconnect, re-pairing, reload and warning acknowledgement until the appropriate matching/new-session evidence clears them. Acknowledgement cannot delete unresolved evidence or confirm a pending award. Correlated terminal results need the relevant game/session and prior event context. A wrong-game observation must not write a checkpoint into the selected game's plan. The companion reads the existing personal plan owner rather than maintaining a second plan database. Ordinary start, return and successful recovery use one current Session destination. Show its frozen launch request beside qualified later observations. A shared Inbox can present direct/proxy evidence while retaining each owner, identity and outcome.

The optional OS overlay and a browser companion are different capabilities; retain a useful fallback. Preserve origin/pairing/credential separation, scope and expiry properties from the linked helper reference without requiring its literal Node routes or timeout constants. Browser preview must not automatically probe localhost.

Sources: [companion contract](research/prototype/docs/COMPANION-INTEGRATION-9.md), [recovery iteration](research/prototype/docs/COMPANION-ITERATION-9.md), [bounded helper reference](research/prototype/native-companion/README.md), and [notification/creator previews](research/prototype/docs/PROTOTYPE-ITERATION-12.md).

## WF-06 — Travel import, departure and return

Related scope: **OFF-04–08, SAVE-03, COM-02/03**.

Travel packs compose the existing file, cache, account, mode, save, note, plan, guide and pending-award owners. Relevant selection/copy/cache/save/note/guide/award changes invalidate preparation review. A new guide publication alone does not move an already pinned revision. Departure preserves the reviewed snapshot; return compares the current state with that snapshot.

An imported pack creates a separate identity from its selection/settings. It cannot import cache validity, save-review completion, guide adoption, personal-plan authority or departure readiness. The destination must re-prepare and review local evidence. A pending-award acknowledgement is not an upload, acceptance, deletion or permission to discard the queue.

Preserve a self-contained travel reference export for offline reading without the application or network; the prototype used HTML. Default it to spoiler-free, make personal-note inclusion explicit, and label an unreviewed export as a draft. The export contains descriptive context, not game/save bytes or live runtime authority. Actual transfer uses its separate verified operation.

Sources: [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [prototype product](research/prototype/PRODUCT.md), [continuity research](research/prototype/docs/COMMUNITY-RESEARCH-CONTINUITY-8.md).

## WF-07 — Guide and collection adoption

Related scope: **COM-01–04, LIB-04, PLAY-06**.

Guides preserve attribution, source links, spoiler levels and immutable public revisions. New publication cannot silently move a pin. Acknowledge a specific update independently of adoption and before-play review freshness. Acknowledging revision 2 must not suppress a later revision 3. Preserve guide and play-along query/filter state through URLs, reload and reader return. Explicit adoption preserves personal notes, checklists, journal history, plan status, finish goal, focus and existing local reveal choices, and retains the earlier plan. Import does not authenticate a source or inherit another user's review. This is already retained scope; it remains an acceptance rule when porting the prototype.

Collection participation pins a public revision and links to a personal shelf containing locally available members; missing members stay visible without becoming installed. Private Planned/Started/Satisfied/Skipping states belong to the participant. A public update must preserve the shelf's name, notes, personal order/additions and deliberate removals. It cannot resurrect a manually removed game; removing games absent from a newer shared list is a separate reconciliation choice.

Deleting a linked shelf preserves participation and offers shelf recreation. Divergent imported public history can become a separate copy. Public collection exchange excludes private participation, plans and shelf edits. No hosted community service is required for these file-based journeys.

Sources: [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [prototype product](research/prototype/PRODUCT.md), [connected workspaces](research/prototype/docs/CONNECTED-WORKSPACES-ITERATION-7.md).

## WF-08 — Creator entry, learning and evidence

Related scope: **STU-01–19**. **RAbbitDen Studio** names the achievement-authoring area; “Creator Studio” remains a clear functional label.

### Entry and learning

Retain a source-linked newcomer/developer pathway and clearly distinguish illustrative practice from real-set work. The prototype's bounded learning concepts cover Memory/Delta/Prior, multiple events in one frame, clock conversion, pointer translation, feature-version comparison and native test planning. They may be integrated into the editor; a separate permanent lesson dashboard is not required. Connect goals to signals, conditions, observed results and a counterexample that should not earn.

Unsupported syntax and live-memory actions need an honest native handoff. A teaching model is not a production-equivalent evaluator. Local role selection cannot grant permission, reserve a game, publish notes, graduate a junior or complete retraining. Refresh role-specific restrictions and official routes from current sources. A historical suggestion for a complete recipe library, retraining portfolio or rollout coordinator is not automatically a new accepted product requirement.

The project inventory exposes readable project/game/set identity and management actions. Archive/restore preserves the same project and its authored records. Stage native import as a read-only file/identity/warning report before explicit creation; Cancel leaves the inventory unchanged. Supported UTF-8 import preserves original BOM and line endings separately from parsing, rejects malformed bytes and clears stale staged reports. It does not promise arbitrary encodings.

Merge into an existing project requires explicit destination/source identities, comparison base, conflict review and a recoverable apply. Edited native User.txt/Rich Presence output requires a supported-syntax contract, unchanged-line/provenance preservation and parser/serializer round-trip evidence. Creating a separate project, downloading original text, exporting Hub JSON and producing review proposals are distinct operations. These remaining v30 gaps stay with #22/#23.

### Distinct evidence

Keep deterministic checks, explainable heuristics, runtime observations, human review and official authority as separate result categories. They need not appear in five columns, but one green score cannot collapse them into “approved to release.” Rules carry scope/source revision and distinguish a hard constraint from a recommendation or an explanation/exception route.

Runtime evidence records the actual definition, initial state, hash, runtime, environment, expected/observed result and revision. Preserve pass/fail/not-run/unsupported/stale distinctly. Test valid earning alongside applicable false-trigger cases: demo/title/boot/reset/reload, completed saves/passwords, unusual order/retries, every scoped slot/language and relevant Rich Presence contexts. Preserve later legitimate earning after protection; a screenshot alone cannot mark a replay case passed.

Verify connects addressable native-evidence, synthetic-case and execution views. Keep the selected case's purpose, expectation, inputs and result together, with nearby validation and useful focus. Named current/previous Rich Presence fixtures and leaderboard replay inputs persist with the project. An explicit replay or observation establishes a new result; opening a view cannot change content revisions or revalidate stale evidence.

Relevant scope, logic, source or environment changes stale dependent evidence. Plan-scope approval and implementation evidence have separate fingerprints: a logic-only edit need not erase an unchanged scope approval, while it can invalidate runtime/code review. Maintenance fixes require both false-trigger prevention and legitimate-completion evidence when applicable. Incomplete review/release packets remain exportable with open findings and truthful provenance. Release comparisons derive added/changed/removed records from retained semantic content; equal counts or sizes cannot establish equality. Missing comparable legacy fields remain unavailable. Asset/review summaries link to exact affected workspaces without certifying rights or approval. Publication, claim completion, announcements, authorship and maintainership changes stay separate official actions.

Sources: [Creator research](research/prototype/CREATOR-STUDIO-RESEARCH.md), [prototype product](research/prototype/PRODUCT.md), [connected workspaces](research/prototype/docs/CONNECTED-WORKSPACES-ITERATION-7.md), [later Creator previews](research/prototype/docs/PROTOTYPE-ITERATION-12.md), and the [pinned documentation ledger](research/prototype/docs/RA-DOCUMENTATION-COVERAGE.json).

## WF-09 — Achievement identity, goals and session recaps

Related scope: **LIB-03/10, PLAY-01–07/10, RUN-07, OFF-02, COM-05/06, HIST-01/03/04, UX-01–03**. The [glossary](../GLOSSARY.md#achievements-and-progress) defines the official terms. This contract preserves the v15 achievement work and v24 presentation across their existing issue owners.

### Profile and game awards

Show the selected account's Hardcore points prominently in the shell, Home and Achievements. Label Casual points separately. Show RetroPoints when the supported source supplies them. Treat the profile as an attributed snapshot with its account identity and retrieval time. Partial library totals, the point-history ledger, pending uploads and local sessions cannot supply an account score. Sample profiles remain explicitly labeled and separate from real account records.

Keep Beaten, Completed and Mastered meaningful throughout Library, the game page and Achievements. Beaten requires all typed Progression achievements and any one Win Condition when Win Condition achievements exist. Completed means every achievement in the selected set is unlocked, including Hardcore unlocks. Mastered requires every achievement in Hardcore. Unknown or incomplete records cannot establish these results. Preserve the mode of Beaten when the source supplies it.

Milestone filters can overlap: a mastered set also satisfies completion. Counters name their collection and set scope, and filters intersect the existing shelf, system and search choices. They survive route and view changes. Unknown subset progress cannot borrow the base set's badge. Keep earned milestones separate from file verification and readiness, with a written label or icon alongside color.

Distinguish a reported game award and its date from the current set's requirements. Preserve dated awards when a set changes. Current requirements satisfied without a reported date cannot create an award date. Added, changed or removed achievements explain their effect on the player's goal without replacing its plan or rewriting history. A local checklist, percentage or placeholder total cannot grant an official award.

### Goals and shared Working on

Keep Beat, Complete, Master, personal goals and exploration available. The goal determines its remaining work: Beat uses the typed progression and win requirements, Complete uses Casual-inclusive progress, and Master uses Hardcore progress. Viewed progress mode, goal mode, requested launch mode and observed runtime mode remain independent. A satisfied goal offers Browse achievements, and unavailable set records have an explicit unavailable state.

Home, the game page, Play plan, achievement inspector, cross-library Finder and Companion read one personal-plan owner. Working on membership, order, focus, notes, checklists and deliberate reveals stay consistent across these consumers. Removing an objective preserves its note. Adding stages or a journal preserves the existing finish goal and ordered objectives. Pause, hide, restore and archive retain authored records under their existing ownership rules. Keep the selected objective inspector adjacent to its row, narrow notes readable and the journal directly reachable. Working on and Awards reuse their plan and trophy owners.

If persistence fails, retain the unsaved draft and report that it was not saved. A retry of the same wrap-up updates its pending record instead of duplicating history. Local plans and successful writes never establish official progress or the player's detected location.

### Help and comparison

Reveal credited Hint and More detail deliberately, with source and revision where available. A Full solution action needs an actual permitted source. Keep unavailable help explicit. Apply Blind and per-item reveal rules to visible text, images, notes and accessible labels. Missing missable flags cannot guarantee a safe run.

Friend comparisons use the exact game, set and viewed mode with visible privacy and freshness limits. Adding an objective uses the same Working on owner. Quiet and spoiler preferences follow the comparison. A score that beats a saved reference does not establish a new official rank from a partial leaderboard.

### Session return

Capture a launch baseline with the account, game, set, goal, goal mode, viewed mode, runtime mode, goal total, Working on membership and session identity. Before/after comparisons require matching scope and session start. A refresh can retain that baseline. A new session cannot reuse it, and later account changes cannot be attributed to the old session.

Keep confirmed, pending, already-recorded, sign-in-needed, rejected, failed and unavailable outcomes distinct in the inline return recap. Only correlated pending or sending records count as awaiting confirmation. An offline recap is a dated session-end snapshot with a separate route to current outcomes. An unrelated callback or falling queue count cannot confirm an unlock. Dismissing a recap or notification cannot delete unresolved evidence.

Sources: [v24 prototype alignment and source record](PROTOTYPE-ALIGNMENT.md), [official glossary](https://docs.retroachievements.org/general/glossary.html), [Progression and Win Condition Guidelines](https://docs.retroachievements.org/guidelines/content/progression-and-win-condition-guidelines.html), and [User Profile API](https://api-docs.retroachievements.org/v1/get-user-profile.html). The prototype's profiles, friend records, help, revisions and session outcomes are authored examples. Production uses supported sources and qualified observations.

Local memories can contain a dated note, optional image and optional canonical event reference. Distinct sessions on the same day retain unique identities. Carry the chosen history period into recap authoring. Local session records and memories cannot create official points or awards.

## WF-10 — State-aware Home continuation

Related scope: **LIB-10, RUN-01/04/06/07, PLAY-05, SAVE-01, UX-05/06**. Home and Play → Continue share the same selected game and primary action. Keep View play plan as the secondary action and size empty Working on content to its useful next step.

| Current state                                                                                                                         | Action and result                                                                                                       |
| ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| Ready for a fresh start, or no successful initialized local play is recorded                                                          | Play establishes the complete request, runs current checks and starts the supported launch.                                                           |
| Ready, with initialized local play and a verified in-game checkpoint matching the game, copy/version, sets, mode and emulator/profile | Continue playing follows the same checked launch path.                                                                  |
| The relevant session is open                                                                                                          | Return to session opens that session without starting another.                                                          |
| Selected sets, saves, emulator build or setup need attention                                                                          | A specific recovery action opens the workflow that owns the blocker.                                                    |
| The requested goal mode differs from the emulator profile                                                                             | Review play mode retains the explicit mode-change decision.                                                             |
| Prepared Offline play is active                                                                                                       | Review Casual launch retains the offline decision. Preparation or routing-restoration blockers keep their own recovery. |

Review one complete request before an ordinary first or materially changed launch. An unchanged, qualified recorded Continue can proceed through current readiness checks without a redundant generic confirmation. Preserve consequential copy, set, mode and permission choices. Run the final checks against the selected copy and environment. A prior dialog's fallback or failed-initialization options cannot carry into a fresh action. A process start alone does not establish successful initialization, a checkpoint or RA tracking.

Choose the featured game from the relevant active session, then the eligible explicit Home choice, recent successful local play and existing plan/library fallback. The feature and Change game chooser use the same selection. An active session keeps its identity even if that game is hidden or archived. Ending it restores the prior explicit choice when eligible. Use last played game clears the explicit choice. Hidden or archived games retain history but are excluded from ordinary fallback selection where required. Return focus to the featured primary action after a game choice.

Record successful local initialization with its game, copy, mode and session start identity. Failed initialization is not play. A successful retry can create the record. Do not seed real play history from illustrative activity, plan edits, notes, checkpoints or preview recaps. Revalidate continuation when the copy or relevant evidence changes. Unsupported native observations remain unknown and retain a useful manual or setup route.

Continue also requires the recorded copy version, selected set IDs, mode, emulator/profile and a verified matching checkpoint. A newly prepared version or fresh save profile does not satisfy an older setup. Keep the active session's captured selection unchanged when the player edits next-session preferences. Library, game pages, set previews and the session summary share the same readiness owner. Target previews must not persist a new selection. A known missing copy takes the player to copy recovery before connection recovery; pending routing restoration still blocks launch. Show effective offline Casual separately from the saved direct-play preference.

Show unfinished work as a counted preview with access to the complete list. Optional orientation retains its reviewed/skipped steps and position without changing readiness or claiming an account/emulator connection.

Keep the play action visually primary and reachable on narrow screens. Place the account record, selected goal and next step around that task without letting empty or optional sections displace it. This contract preserves the interaction and evidence rules. It does not require the browser prototype's storage architecture or exact panel layout.

Sources: [v24 prototype alignment and source record](PROTOTYPE-ALIGNMENT.md), [readiness and account boundaries](INTEGRATIONS.md), and WF-03/05 above. The prototype demonstrates this flow with browser-local simulated sessions. Native continuation requires the implemented adapter's actual initialization and checkpoint evidence.

## WF-11 — Game types, set targets and copy recovery

Related scope: **LIB-02/03/07/08/09, DIS-01, PLAY-01/02/03/10, RUN-01–06/09, SAVE-01–03, OFF-01–06**. Existing owners are #11/#12/#14/#15/#16/#24/#27/#28/#29. The [roadmap](ROADMAP.md#game-types-sets-patching-and-repair) supplies delivery order and the [alignment record](PROTOTYPE-ALIGNMENT.md#game-types-sets-and-preparation-after-version-24) supplies the accepted UX.

### Resolve the requested experience

Retail, Hack, Homebrew, Prototype, Unlicensed and Demo classify games and can overlap. They do not determine set role, file health or preparation needs. Keep game identity, set identity, its relationship to each game, copy/version, preparation recipe and save profile separate. Preserve unknown metadata and historical records. A shared set has one identity and progress record across its supported games. Additional-set progress cannot inflate Base awards.

Browsing a set changes only the viewed context. A deliberate Play or Set up action chooses that experience and its required dependencies. The prototype demonstrates Base alone, Base with a Bonus/Challenge/Specialty target, and Exclusive/Legacy targets alone. These are illustrative relationships. Production resolves the available set IDs, dependencies, copy requirements and runtime capabilities from current supported sources. Preserve account defaults and explicit overrides, and require the appropriate opt-in for challenge rules. Never infer that every subset needs a patch, every hack starts from the same base ROM, or a role name proves that a copy is compatible.

### Prepare only the missing prerequisite

Resolve the target before proposing work. Reuse an existing verified copy or suitable configuration when it satisfies the request. Select a unique compatible source automatically and retain a Change source action. Missing, mismatched or ambiguous input needs a specific choice. Show the intended result, original-copy preservation and save treatment before technical detail.

When patching is required, resolve the exact source revision and ordered recipe or patch chain. Keep full-file input/output checks separate from the system-specific RA hash and authoritative identity match. Produce a separate output and validate it before offering it as ready or selecting it. A failed or canceled operation preserves the source, saves and prior working selection. Receipts retain source evidence, recipe/version, output, verification result and save treatment. Reopening setup reuses a still-valid result rather than applying the patch again. Interrupted work names the retained step, completed checks and whether publication or selection occurred. Travel uses the same readiness to show blockers and exact remedies before deeper pack detail. A changed input or recipe invalidates the affected evidence.

### Recover the selected version

Healthy copies offer management. Diagnose faults before offering Locate file, Rebuild copy or Choose matching file. A verified relink changes location while retaining copy identity and save context. A rebuild needs recorded lineage and reconstructs the recorded version; it must not substitute a newer recipe. Unknown imported lineage stays unknown and requires a compatible replacement or an explicit new preparation route. Verify replacement bytes before associating them with the expected copy/version.

An update prepares a separate version. Keep the working version selected until the player explicitly switches, and retain it if update preparation fails or is canceled. Verified same-version recovery retains the save profile. New versions default to separate fresh profiles. An optional in-game-save copy requires compatibility review and a recoverable destination backup. Save states never transfer automatically. A save copy or restore does not award achievements or establish valid session history. The save index lists every recorded history through the existing copy/account/mode owner without creating history while rendering.

### Launch and evidence

The next-session summary names selected sets, copy/version, effective mode and the specific blocker or primary action. Review one complete request for an ordinary first or materially changed launch, with copy, checkpoint or fresh start, sets, requested mode, emulator and account context. Retain that draft through save, Files, set and repair detours; abandoning it cannot seed another request. An unchanged, qualified recorded Continue uses current checks without another generic confirmation. Session-only mode changes leave the saved default intact. The shared launch owner revalidates file, set, emulator, environment, save and connection prerequisites. Unsupported or unknown requirements remain explicit. Requested and eligible sets never become actually loaded sets without qualified runtime evidence. Apply WF-05/09/10 to session capture, progress and exact continuation.

The prototype's offline route is Base-only and Casual. Native support must report the capabilities of its qualified adapter rather than importing that sample as proof of multiset support. Preserve unsupported or unscoped pending records for review. Do not credit them to Base, discard them during routing restoration or rewrite the direct-play preference.

Sources: [v26 text reference and provenance](research/prototype/v26/ARCHIVE.md), [current game/set terminology](../GLOSSARY.md#games-and-achievement-sets), and the existing [integration authority boundaries](INTEGRATIONS.md). The prototype catalog, recipes, checksums, copy operations and sessions are simulations.

## Applying these contracts

For each implementation slice, name the relevant scope IDs and contract clauses; record actual platform capabilities, normal/failure behavior and completion evidence in [implementation status](IMPLEMENTATION-STATUS.md). Use meaningful tests for the selected behavior and authority boundary. Do not add a test suite for every sentence or turn this document into an all-at-once release checklist.

If a new upstream policy or a better native design changes a clause, update the maintained contract and its source rationale in the same change. Preserve historical sources unchanged. The purpose is to avoid losing an agreed behavior, not to freeze a browser prototype's exact layout or every earlier suggestion.

## WF-12 — Catalog browsing, Library membership and shared game pages

Related scope: **LIB-02–06/08/10, DIS-01–07, PLAY-01–07/10, COM-06, HIST-01/04, UX-03–06**. Primary delivery remains with #11, #12, #28, #29, #32, #21, #34 and #35. The [version 28 reference](research/prototype/v28/ARCHIVE.md) and [API audit](research/prototype/v28/docs/RETROACHIEVEMENTS-CATALOG-API.md) preserve the reviewed sources. Apply the existing Rust, Router, Query and shared-control ownership rules.

### Identity, membership and return context

Use the stable RA game ID in the canonical `/game/<raGameId>` path; Super Mario World uses `/game/228`. Discover, Library, search, hubs and set results open that same game identity. Preserve the selected set separately through game-section navigation. A direct route without a set selects Base. An unavailable game or set explains the recovery and leaves navigation usable. The prototype's hash syntax is not a requirement to replace the application's router.

Opening a game has no membership effect. A player can save a catalog game before adding a local file. In library opens explicit membership options. Removal preserves the game identity, local copies, progress, notes, plans and save records, with Undo for membership. Keep saving distinct from Play next, Archive and RA Want to Play. A failed write retains useful state and cannot report durable success.

Back restores the originating query, filter, sort, view, columns, page and meaningful scroll/selection context. Preserve context across membership changes and reloads according to the existing persistence owner. An obsolete Focus preference cannot make visible navigation inert. Reuse the existing route and state owners rather than a second browser-only state store.

### Catalog queries and progress

Retain title/alternate-title/RA-ID search, multi-system and overlapping game-type choices, Base Sets Only/Subsets Only/All Sets, achievement availability, progress, optional columns, sorting, pagination and random choice within the full filtered result. Keep readiness, local membership/collection and additional-set role as separate refinements. Base views avoid duplicate games, while set views expose each set's identity and progress. Label game and set counts distinctly. No-set games remain discoverable.

Global results, counts and derived sorts require sufficient indexed coverage. Do not search only a downloaded page and present the result as the entire catalog. Reuse durable pagination, refresh and revision invalidation. Distinguish no matches, no saved games, unavailable source data, partial/stale coverage and failed reads. Account progress and public metadata have separate cache ownership and freshness.

Use the audited RA progress predicates rather than replacing them with one percentage or convenience award filter. None requires no unlocks in either mode and no retained award. Some (No Awards) requires unlocks in either mode and no award. Exact tiers exclude higher awards; at-least tiers include the site's higher tiers. Missing New Achievements compares a retained completion/mastery award with current corresponding completion. RA's mode-labeled Not Yet filter excludes retained completion/mastery awards irrespective of tier. Label any different local predicate as a RAbbitDen addition. Current counts, recorded awards and their mode/date remain distinct, and additional sets cannot borrow Base progress.

### Controls and information hierarchy

Keep search, an identifiable Filters control, compact sorting and game results prominent. One inline filter panel applies choices immediately. Its expanded state and live result count remain accurate. Removable applied chips remain visible when it closes. Close returns focus to the trigger; Show results closes the panel and returns useful focus to results. Clear filters removes refinements/search while preserving collection scope, sort, direction, page size, columns and view.

Library leads with recognizable games, personal progress and the specific next useful action. Recently played uses successful initialized play from the existing history owner. Failed starts and plan edits do not manufacture activity. Manual shelves retain authored order unless the player selects another sort. Library and game pages reuse the readiness/continuation owner for file, patch, setup, connection, Play and Continue actions. Saving a game never proves readiness.

The game workspace retains Achievements, Leaderboards, Community, About, Play plan, Sets & Files, Progress & awards and Help. Achievements is the default overview and achievement list, preserving the earlier Overview functions within this section. Personal progress precedes secondary catalog metrics. Set details retain supported totals, source and freshness. Keep achievement search and common status choices visible, with specialized type/missable/sort/goal/reveal controls nearby. Preserve Working on, notes, inspector and spoiler state through their existing owners. Browsing a set leaves the next session's selection unchanged under WF-11.

Browse rows and grids feed the same comparison shortlist. When adding a comparison requires replacement, offer explicit choices and Undo while preserving browse context. The prototype's shortlist size is not a production cap. Phone comparison groups values by criterion. Want to Play accounts for every known entry exactly once, with unknown readiness explicit. Shareable selection URLs remain separate delivery under #32/#28.

On narrow screens, reflow comparison rows, keep a labeled route selector for all game sections and use the shared game/tool/guide command search. Library search stays local. Command selection focuses the destination heading and Escape returns to the trigger. Preserve control labels, touch targets, focus and content at 320 CSS pixels without concealing overflow. The reviewed 390px composition is a design reference; it does not impose a fixed row quota on every device or translated layout. Verify the changed flow and a meaningful recovery boundary without creating an exhaustive platform matrix.

### Supported data and official handoffs

Keep catalog totals separate from account progress, and competition leaderboard ranks separate from top-achiever and recent-master views. Use supplied rank/score formats, mode, population and freshness. Preserve supported metadata, achievement type/author/earn dates, comments, award history, distributions and official links where their sources provide them. Paginate supported collections and render external text safely.

The dated API audit identifies structured game tags, core-set player denominators, complete contributor/maintainer context and public writes as coverage gaps. Unknown values remain unknown. Title-prefix classification cannot claim authoritative RA taxonomy, and game-wide players cannot supply the missing core-set mastery denominator. A union of achievement authors cannot claim complete credits. Do not add RA star ratings from the removed rating feature.

Prefer supported V2 reads through the existing integration owner, with documented V1 fallback where required. Recheck the source contract at implementation time. Comments, reports, requests, contribution and Want to Play mutations use labeled RA destinations unless a supported authorized integration is deliberately implemented. A local preference or membership change cannot claim RA synchronization. Preserve source/save checks for supported-file and patch actions under WF-11. No website-session scraping, shipped API credentials, new mandatory service or additional spending is implied.

## WF-13 — RA account, participation and support follow-through

Related scope: DIS-01/07, PLAY-02–05/08–10, COM-04/05/08, HIST-01/03/04, UX-01–03/06 and STU-01–04/06/14–16/18. Existing owners are #11/#12 for source data, #22/#23/#26 for Studio, #29 for the game workspace, #30 for adoption and exchange, #32 for discovery, #33 for player support, #34 for community and #35 for history and notifications, with #415 for artwork. Policy guidance remains under #13.

Stage presentation on available shared contracts without making completion of whole downstream issues a prerequisite. The [participation reference](INTEGRATIONS.md#ra-participation-api-reference--2026-12-05) and [approved capability follow-through](INTEGRATIONS.md#ra-capability-follow-through--2026-12-06) record source contracts and their limits. This workflow supplements WF-04/07/08/09/12 without changing their acceptance or the F1 gate.

### Account access and recovery

Keep the connected account, selected or viewed profile, Web API key owner and emulator login distinct. A supported OAuth connection requests only the scopes needed for the chosen feature. Handle grant expiry, revocation, account switching and disconnect with clear recovery; store credentials through the existing protected credential owner and keep private cached data isolated by account. Recheck authorization before showing private data after a switch or revoked grant. Source-permitted saved data and local work remain useful offline; a cached response does not override revoked access.

Qualify the deployed API and a supported native/public-client flow for desktop, Android or RADen before offering an OAuth connection on that surface. Authorization-code and device support remain capability-gated. Source routes, scope declarations and a feature flag's default do not establish production availability. Retain the supported V2 preference and narrowly justified V1 fallback. No account connection establishes an emulator session, and this work requires no new service, paid dependency, password injection or website-session scraping.

Provide official destinations for block, contact and privacy preferences. Native activity or discussion views respect known source visibility and masking, including when cached content is available. Identify any RAbbitDen hide or mute choice as local. The inspected public APIs do not expose a complete block list, so an absent relationship or failed lookup cannot establish blocking. A local preference cannot enforce RA's contact rules or change an official block.

### Want to Develop and Studio projects

Read the connected user's Want to Develop list only through an authorized supported source. Preserve its account, game identity and retrieval date. Let the creator deliberately import an interest as a local project idea or create a Studio project from it, without duplicating an existing local project silently. An interest, a local project and an official claim remain separate records. An interest or local project cannot reserve a game, create an official claim or prove approval. Unsupported list changes and claim actions open the appropriate RA destination; creating or removing a local idea cannot change the official list.

### Claims and creator feedback

Preserve a set claim's lifecycle status, claim type, set type and special type separately. Retain the source capture, supplied claim/finish/update dates, extension count and remaining-time context. Release Scheduled is special-type context, not a lifecycle status. Local reminders and progress-report drafts can point to the official action. Local project counts cannot establish available claim slots. Refresh applicable rules and retain source conflicts rather than hardcoding quotas or extension limits. Claim creation, extension, completion and scheduling remain official actions.

Offer an optional later Studio entry to the intended account's official Developer Profile/Feed. Supported contribution totals retain their source, capture, population and time scope. Preserve original authorship, active maintainership and other contribution roles separately. The website feed has eligibility and visibility rules, and its recent queries are bounded. Public yield totals do not supply the complete feed. Use the official destination until an equivalent read is qualified, without assembling a misleading aggregate through unbounded activity requests.

### Set requests and development watches

Show the account's active requests, request history, maximum allowance and points until the next allowance when the source provides them. `TotalRequests` is the maximum allowance, not the number of unused requests. Derive available requests only from complete, consistent active-request data; otherwise leave availability unknown. Use the supplied `PointsForNext` value and current policy rather than hardcoded formulas.

Keep requested, observed in development and released states separate, with source and observation date. A request does not promise development or release. Official request actions use supported authorized operations or a labeled RA handoff. Existing watches can notify the user of a sourced change without claiming to create a request or reserve work.

### RA checklist adoption and exchange

Recognize supported RA game and achievement checklist links through a qualified URL format. Preview headings, order, account context and canonical game/set/achievement references before deliberate adoption into the existing collection or personal-plan owner. Resolve game/set pairs through #11 and retain unavailable entries honestly. Keep the source link and imported public structure separate from personal notes, progress and later local edits. Apply WF-07's adoption rules when updating an adopted collection or plan.

The URL supplies a list definition and target-account context. Read progress separately through the permitted account owner. A checklist does not establish authorship, event enrollment, eligibility or earned credit. It is not a mutable remote account list. Compatible link export includes only the IDs and text the user chooses to share and excludes private notes and participation state. Checklist import/export requires no new hosted community service.

### Official advisories and Achievement Groups

Preserve known official Mature Content and Photosensitive Epilepsy Warning notices with their source, capture and selected backing game/set context. Keep advisory preferences separate from Blind and spoiler controls. Make a known advisory available without exposing spoiler-protected content, and apply deliberate reveal behavior to affected artwork. Use an official game-page destination when the native source is unavailable. Verified relevant positive hub membership can support a qualified advisory, but missing or incomplete data cannot establish absence or safety. Missing advisory metadata alone leaves ordinary artwork eligible for display; known advisories and active Blind/spoiler rules still govern reveal. Do not infer advisories from titles, genres, images or spoiler settings.

When a qualified read or permitted import supplies official Achievement Groups, preserve group ID, owning set, label, order and achievement membership. Present grouped and ungrouped achievements without changing earning identity. Retain the same relationships through Studio import, revision comparison and release preview. Additional sets and personal plan chapters keep their separate identities and owners. A qualified signed-out selected-set capture can supply official groups and assignments. The inspected public API and runtime data leave this structure out. When group evidence is unavailable, use the ordinary achievement list and the official page. Achievement order or titles cannot establish group membership. A local group proposal does not edit RA or establish the required official role.

### Player reports and creator maintenance

Before preparing a report, help the player find existing reports for the relevant achievement or leaderboard. Associate a local support case with the actual RA ticket ID and link when known. Read the user's reported tickets across all supported states, including Open, Request, Pending Review, Resolved and Closed, with their resolution and permitted official follow-up or manual-unlock destination. Preserve what each state means for the next action. Keep captured session, game/set, mode, runtime, proof and source context under PLAY-08/09. A failed or partial read cannot mean there are no reports.

The player's reported-ticket view and a developer's assigned maintenance queue are separate queries and roles. Qualify reporter-scoped all-state reads and complete paging for history; the inspected ticket collection defaults to open reports. Selecting only open and closed states can omit Pending Review. Refreshing a linked ticket can drive an opt-in local notification under #35. A local watch does not subscribe the user on RA. Filing, replying, reopening and subscribing remain official handoffs unless a supported authorized operation is qualified. The permission-gated `signalVerdict` field cannot be promised to every player. The inspected ticket resource does not expose a quarantine reason. Preparation, follow-up and a closed ticket do not themselves grant an unlock.

Keep ticket claiming separate from set claiming. Refresh the supported assignee and status, and link to the official ticket for claim actions. Show a claim warning or expiry countdown only when a qualified source supplies the necessary state. The public ticket's `updatedAt` cannot reconstruct the server timer. Retain conflicts between older comment-based claim guidance and current server behavior under #13.

### Subscriptions and local watches

Provide official subscription, email preference and Daily Digest destinations for the relevant subject. RA subjects include forum topics, user/game walls, achievements, leaderboards, game tickets, game achievement changes, screenshot decisions and set releases. Keep local source-observation watches separately labeled, with the existing opt-in, quiet, spoiler, account and deduplication rules. A local watch does not subscribe the account, mirror official unread state or provide an RA message inbox. Internal website controllers and legacy preference bits do not establish a supported public notification contract.

### Awards and event participation

Retain sourced game, event, playtest, contribution and other site award categories, preserving their supplied identity, date, order, visibility, tier, image and official destination. Honor profile visibility; a broader global feed cannot be used to reconstruct hidden awards. Render unavailable fields honestly. Game milestone counters continue to count their own Beaten, Completed and Mastered meanings; other profile awards do not inflate them. Use the existing artwork owner and privacy rules.

An official event definition and its window, a pinned personal goal, an observed qualifying game unlock and an RA-confirmed event award are distinct records. Show eligibility, tier requirements and any required manual submission or enrollment action only when supported by the event's dated source. Some events can recognize progress automatically; others require user action. A local checklist or ordinary game unlock feed cannot establish enrollment, complete event progress or an event award. Keep ended, upcoming and unavailable event states explicit. Supported event awards may enter history, and opted-in notifications can report sourced changes without claiming submission or acceptance.

### Current progress, retained credit and resets

Reconcile current published requirements, current unlocks, account point totals and retained award history from their own sources. RA may retain credit for demoted achievements, so a current set total cannot replace historical earned credit or explain every profile adjustment. Preserve source dates and incomplete-history labels. Prefer qualified upstream achievement-set-version snapshots for revision comparisons; sparse snapshots cannot establish every past definition or change.

Reconcile each response within its confirmed account, game/set, mode and visibility scope. A complete canonical profile-award list establishes which awards may be displayed; an absent award can reflect hiding or a superseded tier and does not by itself establish lost earned credit. Update the permitted display without reconstructing hidden awards on another surface. Confirm changed or removed current unlocks and earned credit only through a complete source authoritative for that underlying state. Attribute a reset only when its cause is evidenced. Failed, partial or stale reads cannot prove a removal or reset. Preserve private notes and permitted, separately labeled local history, but never replay a cache or Encore result to restore removed official credit. Existing offline outcome reconciliation remains in force.

Studio revision packets preserve original and proposed achievement IDs, source/destination game and set context, equivalence rationale, prerequisites and evidence. Distinguish unchanged identity, changed concept, rescore, reauthoring, merge and a proposed transfer of earned credit. Keep equivalent IDs where current policy requires them. Export a clear old-ID to new-ID mapping when requesting a transfer. A local packet cannot move earners, award achievements, reset progress or authenticate approval. Player-side reconciliation remains with #12 and history under #35.

### Reported time and local sessions

Label supported RA-reported cumulative playtime and elapsed time-to-beat/completion with their source, capture and account/game/set scope. Keep them separate from locally measured session duration, community medians, presence and unlock timestamps. Do not add overlapping totals or derive missing elapsed time from unlock dates. Null or unavailable fields remain unavailable. An upstream duration does not establish that RAbbitDen independently measured it or can import a privileged RA session-investigation timeline.

### Official and local recaps

Keep RAbbitDen's personal recap and export independent of RA's Annual Recap. Offer a verified official destination when available, with its source and year. The inspected public API does not establish a native Annual Recap import contract. An unavailable official recap leaves the local authoring workflow usable and cannot become a fabricated import, award history or parity claim.
