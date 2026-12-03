# Retained workflow contracts

Recorded **2026-12-02** during the [conversation audit](CONVERSATION-AUDIT.md). These clauses promote consequential details from the prototype and recovered conversation into the implementation handoff. They supplement the [feature inventory](PRODUCT-SCOPE.md), [integration contracts](INTEGRATIONS.md), and [roadmap](ROADMAP.md). **They describe required behavior when the corresponding feature is implemented; they do not claim those features exist in F0.**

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
- Notification profiles name their game/device scope and inheritance. Define deterministic precedence before implementation; show the effective profile and why. A scoped editor or preview is not evidence that an emulator accepted the configuration.
- The game Overview retains source-attributed contributor roles and the official contributor handoff. Studio's credit editor does not replace player-visible credits.
- Readiness includes required BIOS/support files, save-format compatibility and unresolved save conflicts where the adapter can observe them. Missing or inaccessible prerequisites remain explicit. Do not distribute BIOS files or infer valid prerequisites from a game title.

Supported live-data follow-ons remain conditional: rarity/RetroPoints, official unlock dates, achievement comments/change history, and profile/system summaries. Show source, freshness, privacy and incomplete coverage; unavailable data stays unavailable. These were production follow-ons, not completed prototype data feeds or substitutes for the foundation milestone.

Sources: [initial proposal](SOURCE-PROVENANCE.md#private-planning-sources), [player community iteration](research/prototype/docs/COMMUNITY-ITERATION-8.md), [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [library iteration](research/prototype/docs/ITERATION-13-LIBRARY.md), and [production follow-ons](research/prototype/AUDIT-IMPLEMENTATION.md).

## WF-04 — Spoiler transitions and set-change review

Related scope: **UX-03, DIS-07, PLAY-06, COM-02**.

Enabling global Blind immediately closes already-open spoiler disclosures across the local plan, guide reader/editor, discovery, friends, notifications and companion. Hidden text must not leak through accessible names or imagery. A fresh deliberate per-item reveal remains possible. Merely hiding future disclosures leaves already-open content exposed and does not satisfy this transition.

An imported plan starts with spoiler reveals and briefing acknowledgements cleared, while the previous local plan remains recoverable. Ordinary adoption of a newer guide revision preserves the user's existing local choices unless the global preference changes. Importing another workspace and updating a locally adopted guide are intentionally different operations.

Set-change review distinguishes **proposed** and **released** revisions, explains affected goals, permits local proposal following, and preserves the active personal plan while the user reviews a comparison. A proposal cannot alter the current run or become released metadata. Reveal titles deliberately under the same spoiler policy. Official set changes, guide revisions, personal plan adoption and point-history adjustments have distinct owners.

Sources: [iteration 12](research/prototype/docs/PROTOTYPE-ITERATION-12.md), [library disclosure fixes](research/prototype/docs/ITERATION-13-LIBRARY.md), [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), and [prototype product](research/prototype/PRODUCT.md).

## WF-05 — Companion and native capability boundaries

Related scope: **RUN-06/07, OFF-01/02, STU-12, UX-01**. The [integration contract](INTEGRATIONS.md) and [architecture trust boundary](architecture/README.md#security-and-privacy-by-design) remain authoritative.

Qualify player observations, overlay rendering, portable source editing/compiling, and live developer memory/control operations separately. Opening Studio or a companion cannot enable debugger/write/freeze/frame-advance facilities, change the emulator's mode, or certify a valid Hardcore session. A supported developer operation must respect the actual tool, authority and observed session constraints. Display preferences may suppress notifications; they do not silently disable runtime services required by the selected mode. Portable editing and supported read-only observation retain their independent capabilities.

Keep companion transport, runtime initialization/account/game/mode, network reachability and RA synchronization as separate observations. An explicit expired-login response can establish expiry; an ordinary transport failure cannot. A non-null/dummy game record or a matching filename does not establish identity. Source observation time and local receipt time differ, and a synchronization callback cannot renew an unrelated snapshot's freshness.

Game/account mismatch and restart requirements remain latched through disconnect, reconnect, re-pairing, reload and warning acknowledgement until the appropriate matching/new-session evidence clears them. Acknowledgement cannot delete unresolved evidence or confirm a pending award. Correlated terminal results need the relevant game/session and prior event context. A wrong-game observation must not write a checkpoint into the selected game's plan. The companion reads the existing personal plan owner rather than maintaining a second plan database.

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

Guides preserve attribution, source links, spoiler levels and immutable public revisions. New publication cannot silently move a pin. Explicit adoption preserves personal notes, checklists, journal history, plan status, finish goal, focus and existing local reveal choices, and retains the earlier plan. Import does not authenticate a source or inherit another user's review. This is already retained scope; it remains an acceptance rule when porting the prototype.

Collection participation pins a public revision and links to a personal shelf containing locally available members; missing members stay visible without becoming installed. Private Planned/Started/Satisfied/Skipping states belong to the participant. A public update must preserve the shelf's name, notes, personal order/additions and deliberate removals. It cannot resurrect a manually removed game; removing games absent from a newer shared list is a separate reconciliation choice.

Deleting a linked shelf preserves participation and offers shelf recreation. Divergent imported public history can become a separate copy. Public collection exchange excludes private participation, plans and shelf edits. No hosted community service is required for these file-based journeys.

Sources: [play hub](research/prototype/docs/PLAY-HUB-ITERATION-10.md), [prototype product](research/prototype/PRODUCT.md), [connected workspaces](research/prototype/docs/CONNECTED-WORKSPACES-ITERATION-7.md).

## WF-08 — Creator entry, learning and evidence

Related scope: **STU-01–19**. **RAbbitDen Studio** names the achievement-authoring area; “Creator Studio” remains a clear functional label.

### Entry and learning

Retain a source-linked newcomer/developer pathway and clearly distinguish illustrative practice from real-set work. The prototype's bounded learning concepts cover Memory/Delta/Prior, multiple events in one frame, clock conversion, pointer translation, feature-version comparison and native test planning. They may be integrated into the editor; a separate permanent lesson dashboard is not required. Connect goals to signals, conditions, observed results and a counterexample that should not earn.

Unsupported syntax and live-memory actions need an honest native handoff. A teaching model is not a production-equivalent evaluator. Local role selection cannot grant permission, reserve a game, publish notes, graduate a junior or complete retraining. Refresh role-specific restrictions and official routes from current sources. A historical suggestion for a complete recipe library, retraining portfolio or rollout coordinator is not automatically a new accepted product requirement.

### Distinct evidence

Keep deterministic checks, explainable heuristics, runtime observations, human review and official authority as separate result categories. They need not appear in five columns, but one green score cannot collapse them into “approved to release.” Rules carry scope/source revision and distinguish a hard constraint from a recommendation or an explanation/exception route.

Runtime evidence records the actual definition, initial state, hash, runtime, environment, expected/observed result and revision. Preserve pass/fail/not-run/unsupported/stale distinctly. Test valid earning alongside applicable false-trigger cases: demo/title/boot/reset/reload, completed saves/passwords, unusual order/retries, every scoped slot/language and relevant Rich Presence contexts. Preserve later legitimate earning after protection; a screenshot alone cannot mark a replay case passed.

Relevant scope, logic, source or environment changes stale dependent evidence. Plan-scope approval and implementation evidence have separate fingerprints: a logic-only edit need not erase an unchanged scope approval, while it can invalidate runtime/code review. Maintenance fixes require both false-trigger prevention and legitimate-completion evidence when applicable. Incomplete review/release packets remain exportable with open findings and truthful provenance. Publication, claim completion, announcements, authorship and maintainership changes stay separate official actions.

Sources: [Creator research](research/prototype/CREATOR-STUDIO-RESEARCH.md), [prototype product](research/prototype/PRODUCT.md), [connected workspaces](research/prototype/docs/CONNECTED-WORKSPACES-ITERATION-7.md), [later Creator previews](research/prototype/docs/PROTOTYPE-ITERATION-12.md), and the [pinned documentation ledger](research/prototype/docs/RA-DOCUMENTATION-COVERAGE.json).

## Applying these contracts

For each implementation slice, name the relevant scope IDs and contract clauses; record actual platform capabilities, normal/failure behavior and completion evidence in [implementation status](IMPLEMENTATION-STATUS.md). Use meaningful tests for the selected behavior and authority boundary. Do not add a test suite for every sentence or turn this document into an all-at-once release checklist.

If a new upstream policy or a better native design changes a clause, update the maintained contract and its source rationale in the same change. Preserve historical sources unchanged. The purpose is to avoid losing an agreed behavior, not to freeze a browser prototype's exact layout or every earlier suggestion.
