# Creator Studio: research and authoring workflow

Research checked on **1 December 2026**. This document connects official RetroAchievements guidance to the next Creator Studio iteration. It separates documented requirements from proposed product behavior. The iteration described here is a browser prototype; the implementation and tests determine which proposed interactions are delivered.

## Direction

Creator Studio should help a developer move from a considered set plan to a reviewable body of work: achievement concepts, memory evidence, logic, presentation, tests, Rich Presence, leaderboards, and a review package. Its strongest role is organizing the evidence and making gaps understandable. A saved project, successful fixture, or clean structure check does not confer a game claim, developer role, official review approval, or publication.

The proposed workflow is **Plan → Build → Test → Review → Release handoff → Maintain**. People can move between these stages as findings change the plan. A first-time developer needs a guided route; an experienced developer needs quick access to the same artifacts and clear visibility into unfinished work. Neither should lose the distinction between a draft, an externally approved plan, a tested implementation, and published content.

The next iteration therefore prioritizes a real editable plan, a deliberately limited frame-trace editor, searchable memory notes, repeatable illustrative fixtures, Rich Presence and leaderboard examples, and an exportable review package. Review and community gates stay visible. Native emulator access, live account permissions, official runtime equivalence, and remote publication remain separate integration work.

## 1. Current terminology and source precedence

RAIntegration **1.5.0**, released on 24 November, changes its labels from Core/Unofficial to **Promoted/Unpromoted**, Softcore to **Casual**, and Code Note to **Memory Note**. It also introduces unpromoted leaderboards. These are verified toolkit changes; older documentation and website surfaces still use other terms. The Studio should use the new labels with a short legacy alias where it helps someone follow a linked guide. Do not claim every RA surface has already changed. [S01]

**Core remains a logic-group name.** The asset-category rename does not change Core/Alt condition structure, and “published/unpublished” can still describe server availability or local changes. [S33]

Several concepts need separate fields:

| Concept | Meaning in the Studio model |
| --- | --- |
| Local project | Data saved in this browser or exported from it |
| Claim | A reservation recorded by the official RA claim system |
| Review stage | The state of planning, readiness review, and code review |
| Publication state | Local, Unpromoted, or Promoted, with evidence of any remote state |
| Set type | Base, Bonus, Challenge, Specialty, or Exclusive |
| Achievement type | Standard, Progression, Win Condition, or Missable |
| Design category | An organizing label such as exploration or skill challenge |

This separation is a product recommendation. It prevents a planning label such as “challenge” from becoming an official achievement type, or a local workflow status from suggesting remote publication.

Use the detailed policy page when an introductory guide uses shorthand. For example, the specific ticket rules distinguish **unaddressed** tickets from open tickets awaiting requested information. The detailed junior rules identify a newer plan-feedback channel than the introductory onboarding overview. Link to current guidance rather than embedding every channel or exception into permanent interface copy. [S02, S03, S04]

## 2. Establish eligibility, game identity, and claim context

The Junior Developer Program requires a sufficiently established RA account, including three months of account age and 3,000 points, verified RA Discord membership, and compliance with the stated restrictions. Juniors have three separate reviewer approvals: set plan, readiness, and code review. Substantial plan changes need renewed approval. Junior asset work requires an active claim even when local, and juniors cannot work on subsets, collaborations, or others' revisions. Additional console and hack restrictions apply. [S02]

Claims are the official reservation mechanism. The ordinary allowance is four for full developers and one for juniors, with defined exceptions. Claims normally last three months; extensions need progress reporting. A collaboration attaches to its primary claim, inherits its expiration, and depends on the primary claimant for completion or extension. Completing a claim has a real notification effect, including email to requesting users. [S03]

**Proposed experience:** begin a project with a game identity, system, intended set type, author role, and claim evidence. Treat unknown identity as unknown. A user-entered game title is useful organization but does not prove a linked game ID or compatible hash. Include links to the game page, forum, supported hashes, and current claim information. Record when externally supplied information was last checked.

The claim card should answer one practical question: “What needs to happen before I can work on this set?” It can display an existing claim or prepare the information for the official workflow. It should not reserve a game by changing a local badge. Experienced developers may hide introductory explanation while retaining the source and state details.

For a first project, the onboarding guide recommends a game with a modest request audience and encourages deep familiarity with its content. The Studio can help a novice choose a manageable scope, but familiarity, community feedback, and eventual graduation are human assessments. [S05]

## 3. Plan the player experience before building conditions

A useful plan explains what a player will do, why the moment matters, and how it fits the whole game. The official design guide favors meaningful completion events, memorable discoveries, optional content, and creative challenges. Tiny repetitive milestones should be grouped where appropriate; spoiler handling and knowledge of the game's mechanics matter. [S06]

Set balance guidance is explicitly advisory. It promotes variety, a reasonable progression in difficulty, and mastery attainable by a skilled player making a dedicated effort. It does not prescribe a fixed achievement count or mandatory percentage distribution. Repetitive grinding and lengthy easy setups ending in severe failure can create frustration without adding meaningful skill. [S07]

Scoring has no set-total point cap. Suggested tiers are 0–5, 10, 25, 50, and 100, interpreted through difficulty, significance, effort, similar-achievement spread, and game length. Point suggestions should remain editable; a mathematical formula cannot establish the correct score. [S08]

The current RATools validator accepts the discrete values **0, 1, 2, 3, 4, 5, 10, 25, 50, and 100**. The Studio's point selector follows that allowed-value list; the appropriate choice within it still needs design judgment. [S37]

**Proposed plan row:** concept, concise player requirement, gameplay section, restrictions, proposed points, estimated effort, official type if known, design category, implementation confidence, and open questions. Group rows by chapters, modes, or themes. Keep discarded ideas available as drafts without counting them as completed achievements.

A coverage view should make omissions easy to discuss: the ending is absent, one mode dominates, five concepts reward the same action, or several difficult requirements depend on the same long setup. Present these as useful observations. Do not turn an arbitrary “balance score” into a release gate.

### Design review prompts

The current Unwelcome Concepts policy restricts purposeless free rewards or failure, redundant unlocks, excessive grind/randomness, extended perfection requirements, required glitches or multiplayer in base sets, opaque secrets, and requirements too cumbersome to communicate. Exceptions are contextual and may require approval. Additional restrictions cannot be hidden in comments or an external guide. [S09]

A proposed warning should therefore ask for the missing rationale: What unique experience does this reward? How much progress is lost on failure? Can a single player perform it? Can all earning requirements fit in the description? Does it depend mainly on luck? Let a developer record an applicable exception and source. Avoid automatically declaring every difficult or random challenge invalid.

### Progression, winning, and missability

Official beaten status requires **all Progression achievements and any Win Condition**, when those groups exist. Appropriate typing is required for base sets; subsets must not receive Progression/Win typing. Optional content, higher difficulties, and intended skippable routes generally do not qualify as Progression. Some games legitimately use progression-only completion. [S10]

Missable is recommended, especially in long games, rather than a universal release requirement. The old `[m]` title suffix should be replaced by the type field. The set must cover completion where applicable, with exceptions such as endless score games. [S11]

**Proposed experience:** show the developer's “beaten route” and ask them to verify it. A missing Win row is a question, not automatically an error. Keep route reasoning alongside the typing choice so a reviewer can understand non-linear games and alternate endings.

### Subsets are a separate design decision

Subset design must preserve the quality of the base set and have a coherent purpose. It is not a destination for discarded, unstable, or poorly balanced concepts. Most proposals require Set Design approval before claiming; designated retail-game archetypes are pre-approved. Authorship can also determine whether a revision vote is needed. [S12]

Technical types describe loading relationships. Bonus accompanies the base according to preferences; Challenge is opt-in; Specialty uses a patch with compatible base/bonus content; Exclusive runs alone. Hash compatibility also affects resolution. The documentation lists Base plus four subset types despite an inconsistent count in its introduction. [S13]

## 4. Investigate memory and document evidence

Memory notes are shared knowledge for future developers and maintainers. They should explain address meaning, size, significant values, bits, and pointer relationships. Hexadecimal values need clear notation. Full developers may contribute notes beyond their own claims; juniors are limited to their claimed game and cannot overwrite or delete others' notes. The Memory Inspector is the primary creation context. [S14]

The junior rules distinguish publishing notes from learning: juniors may practice RAM digging on an unclaimed game, but must not publish its memory notes. Their achievement, leaderboard, and Rich Presence asset work still requires an active claim. [S02]

The official tooling workflow involves observing memory, narrowing searches as gameplay changes, bookmarking useful findings, and checking those findings in context. An address can look plausible while representing a menu, demo, cached data, or a different object at another time. Searching a browser's fixture table is educational; it is not equivalent to inspecting a running console game. [S15]

Search history needs its own vocabulary: **Initial** is the starting snapshot and **Last** is the previous filter snapshot. Neither means the Delta operand's previous emulated frame. A bookmark label is local organization, while a shared memory note documents the address for other developers. [S15, S30]

**Proposed notes workspace:** provide address/label search, size, endianness, value meanings, role, source, and a hypothesis/verified distinction. Link each condition to its supporting note. Display the games, hashes, or environments in which it was observed. Preserve the author's language and expose a diff before replacing shared information.

The most valuable assistance is often a focused question: “This comparison uses value 4, but the note documents only 0–3.” That is an inspectable gap. It does not require claiming to understand the entire game's memory layout. Notes without current references may still be valuable and should not be discarded as unused code.

The prototype's example addresses should be conspicuously illustrative. A trace associated with a familiar game name must not quietly become evidence that those addresses work in that game. A future import path should preserve original source, version, and authorship, and resolve conflicts explicitly.

## 5. Build logic with a visible runtime boundary

Achievement logic is evaluated over successive game frames. The official toolkit includes current, previous-frame and prior values; memory sizes; hit accumulation; resets; pauses; alternative groups; chains; arithmetic; indirect addressing; measured progress; and trigger state. The authoring overview is a map of these features, not proof that a simplified browser evaluator implements them. [S16]

The planned trace editor should teach the relationship between **previous value, current value, accumulated state, and result**. Each trace step should show which rows are true, whether a reset or pause occurred, what state changed, and why an illustrative achievement did or did not trigger. The supported subset must be listed next to the editor and in the export.

The agreed educational subset covers byte-addressed integer reads using **Mem, Delta, Prior, or Value**, six comparisons, **Core/Alt** groups, **Standard, PauseIf, ResetIf, Trigger**, hit targets, and one no-hit **Measured >= positive constant** condition. Bit/nibble and supported multibyte integer sizes can be inspected explicitly. Missing bytes are errors. Pointers, arithmetic, floats, BCD, inverted memory, Recall, raw native syntax, multiple measurements, and other flags are rejected rather than approximated. This is a planned implementation contract, not the full RA language.

Delta tracks the previous frame; Prior retains the previous distinct value. Hit targets count qualifying frames unless a transition makes the condition event-like. Core/Alts express Core AND any complete Alt. A ResetIf clears hits across groups; PauseIf operates on its group and does not freeze memory history. These distinctions deserve visible examples because an apparently reasonable simplification can change the challenge. [S30, S31, S32]

For unsupported semantics, display “Not evaluated by this prototype.” Do not silently approximate an advanced flag, discard an alternate group, or substitute equality for an unsupported operation. The developer should be able to keep an advanced design note and continue editing the plan without receiving a fabricated passing result.

**Proposed fixtures:** a clean completion, damage during a challenge, a retry after failure, attract/demo playback, a loaded completed save, a menu transition, and a deliberate unsupported-feature case. These are repeatable examples with explicit starting state and expected result. They are not recorded emulator traces unless they actually came from an emulator and retain that provenance.

Support a fresh-state reset and step-by-step replay. Editing the logic should invalidate results from the previous logic revision. Editing a note may require review of dependent logic even when the trace bytes are unchanged. This is a product design choice to preserve the meaning of test evidence.

Production integration should rely on supported tooling and the canonical runtime, with documented feature/version compatibility. RA maintains a minimum-version guide precisely because feature availability varies across clients. A successful local demonstration cannot establish compatibility with every emulator or core. [S17, S18]

RATools offers a complementary script workflow: RAScript can organize definitions with helpers and generate local assets for emulator testing. Its native user files are not arbitrary project JSON. Current Linux guidance supports a CLI, while the graphical application is Windows-specific. The Studio may export drafts, but should call something compiled only after using a real compiler or proven equivalent. [S34, S35]

## 6. Complete presentation, Rich Presence, and leaderboards

Descriptions have a **255-character** limit and must explain the earning conditions clearly in English, with narrow allowances for in-game names. Consistent terminology, grammar, and readable prose help players understand restrictions in their emulator. Emojis are not allowed in achievement titles/descriptions. [S19]

New achievement badges must be unique across RA; titles must be distinct across sets on the same game page. Required game metadata, images, and dynamic Rich Presence are part of a complete set. All save slots and all languages contained in linked hashes must work unless Compliance grants an exception. [S11]

Badges are **64×64**, game icons **96×96**; PNG is recommended and background transparency should be avoided. Check readability at small display sizes. The art policy prohibits from-scratch AI-generated badges/icons, while the junior readiness page states the image-generator prohibition more broadly. The prototype should provide import, provenance, crop, and preview workflows using appropriate existing material. [S20]

**Proposed presentation checks:** live description count, empty-field detection, duplicate-title detection within the available scope, badge dimensions, and emulator-sized previews. State whether uniqueness was checked only in the current project. Image dimensions cannot prove acceptable provenance or good composition.

### Rich Presence

Rich Presence describes what someone is doing for viewers who may not know the game. Its scripts use lookups, formats, and conditional displays to turn memory values into concise factual text. Test menus and other contexts, and avoid exposing custom player-entered names. [S21, S09]

The proposed example editor should show a lookup table, a fallback, and several illustrative contexts with resulting text. Distinguish a template preview from a validated RP parser. Let authors attach the real script and test notes to the review package. Keep status useful at a glance instead of exposing every rapidly changing gameplay value.

The planned RP helper supports a bounded subset of lookups, selected integer formats, ordered conditional displays, direct integer reads, and simple comparisons. The first matching display applies, with a required fallback; unsupported syntax gets a diagnostic. A raw-text export remains a script draft. [S21]

### Leaderboards

A leaderboard has separate **Start, Cancel, Submit, and Value** definitions, plus formatting and ranking direction. Cancel has precedence over starting or submitting. After a cancellation/submission, Start must become false before a new attempt can start. [S22]

The prototype should demonstrate this lifecycle visibly and preserve these definitions separately. A timer preview needs declared units and frame-rate assumptions. Label a simulated submission as an example event, never as a recorded score. RAIntegration 1.5.0's unpromoted leaderboard support is another reason to keep publication state separate from authoring state. [S01]

The native runtime also waits to observe Start false before the first attempt. The planned playground takes start/cancel/submit booleans and a numeric value per frame; it demonstrates state changes without evaluating native leaderboard expressions or submitting scores. [S36]

## 7. Test the behaviors that can fail

The introductory guide demonstrates local activation and also explains why one successful trigger is insufficient: a simple score condition can trigger in demo mode. Local assets differ from reviewable uploaded assets and promoted public content. [S23]

The review-readiness guidance asks developers to exercise valid unlocks, failure conditions, unusual gameplay orders, save/password loads, save slots, and Rich Presence contexts. Protection must also preserve legitimate later earning. A loaded save should not grant achievements simply because historical completion data is already present. [S24]

**Proposed test evidence record:** artifact revision, game/hash, emulator/core/version, initial state, steps, expected outcome, observed outcome, tester, date, and attachment. An imported screenshot can support a claim but should not automatically mark every related case passed.

Organize testing by concrete risks. A damage-free boss challenge needs successful completion, damage and retry, leaving/re-entering the encounter, and state-loading checks. A collectible requirement needs acquisition context and loading an already-completed save. The fixture panel can illustrate why these cases matter; the real matrix remains incomplete until someone performs them in the relevant environment.

Use precise status labels: **Not run**, **Observed pass**, **Observed fail**, **Needs retest**. Avoid a single green “Tested” badge that hides which version, hash, or scenario was exercised. The review package should export both passing evidence and unresolved cases.

## 8. Preflight and review are different activities

Junior readiness requests require AutoCR, explanations for intentionally ignored findings, an approved plan at least seven days old, a testing explanation, and links to the unpublished set, plan review, and AutoCR report. Readiness approval places work into the review process; it is not itself code-review approval. [S24, S25]

The proposed preflight separates five kinds of evidence:

| Lane | Examples | Appropriate output |
| --- | --- | --- |
| Deterministic checks | Required fields, length, local duplicates, dimensions, referenced-note coverage | Pass/fail with scope |
| Heuristic findings | Suspicious single-address logic, unexplained values, redundant conditions, apparent missing state reset | Inspect, explain, or resolve |
| Runtime evidence | Successful and failed attempts, loading, retries, hashes, slots, languages | Observed result tied to revision/environment |
| Human judgment | Fairness, scores, spoilers, route correctness, accurate notes, coherent subset | Named review and rationale |
| External authority | Claim, required approval/vote, real publication | Verified source or unverified status |

No aggregate score should collapse these lanes. Passing a static check cannot prove memory stability. A transition comparison cannot, by itself, prove save protection. A fixture cannot show compatibility with an untested hash. A local badge comparison cannot establish global uniqueness.

### Proposed review package

Export a versioned package containing project metadata, plan revision, achievement definitions, notes, presentation references, RP/leaderboard drafts, fixture results, real-test records, open findings, exception rationales, and official links. Include the evaluator's supported-feature statement and the evidence dates. Use a clearly identified prototype schema until an actual official exchange format is implemented and verified.

Offer a copyable review-request draft with the required evidence links and missing fields highlighted. Do not post it automatically. A human must review the draft, submit through the correct community workflow, and record the outcome. The package should make that work easier, not imply that export completed a review.

## 9. Release handoff and continuing maintenance

Full developers can select and promote assets through the official game management interface. Reordering, promotion, completing the claim, and announcing a release are separate actions. The documentation describes official tooling; it does not establish a browser API that this prototype can call. [S26]

**Proposed handoff:** show approved evidence and unresolved items, export the package, and open the relevant official page. Only label a remote asset Promoted when the state has actually been verified. Keep a release snapshot so later tickets can identify which logic and notes were in effect.

Ticket handling is ongoing development work. Reproduce with the reporter's core where possible, collect necessary context, retain old logic when repairing others' work, and verify both the unwanted and intended trigger paths. Explain the cause and fix. Closing a report requires investigation and a justified reason; active junior tickets are handled through Code Reviewers. [S04]

QA oversees stability, compatibility testing, and other quality issues, and can demote severely unstable or exploitable content. Maintainership is an externally approved responsibility transfer, not an automatic reward for editing code. Revisions, rescores, and icon changes have distinct community processes and exceptions. [S27, S28, S29]

The maintenance workspace should therefore start from a ticket's observed behavior, retain a before/after diff, link reproduction evidence, and prepare a clear resolution note. Keep routine repairs separate from broader redesign proposals. A generic “improve set” action must not silently rescore achievements or replace another author's intent.

## 10. Prototype acceptance criteria

The iteration is useful when a person can create a coherent plan, connect concepts to illustrative logic and notes, replay a trace, understand failures, and export an honest review package. The interface should make the next concrete action obvious without turning every page into a policy checklist.

The core acceptance criteria are:

- Editing and reloading preserve the project's chosen fields without claiming cross-device synchronization.
- Search connects memory notes to the conditions that use them.
- Trace replay explains each supported state change and rejects unsupported semantics visibly.
- Changed logic invalidates earlier fixture outcomes.
- RP and leaderboard examples retain their own authoring concepts and test states.
- Preflight distinguishes local facts, warnings, observed tests, and human decisions.
- Exports identify their schema, illustrative data, source links, limitations, and incomplete evidence.
- Claim, review, and publication labels never imply unperformed remote actions.

These criteria are design recommendations for this repository. They are not additional RetroAchievements submission rules. The eventual implementation should be checked against them and its actual capabilities documented in the README.

## Source inventory

All links below are official RetroAchievements documentation or official project sources. Older terminology is preserved in source titles.

| ID | Source | Used for |
| --- | --- | --- |
| S01 | [RAIntegration 1.5.0 release](https://github.com/RetroAchievements/RAIntegration/releases/tag/RAIntegration.1.5.0) | Current toolkit terminology; unpromoted leaderboards |
| S02 | [Junior Developer Program Rules](https://docs.retroachievements.org/developer-docs/jr-dev-rules.html) | Eligibility, scope, reviewer gates |
| S03 | [Claims System](https://docs.retroachievements.org/guidelines/developers/claims-system.html) | Reservation, limits, collaboration, expiry |
| S04 | [Handling Tickets](https://docs.retroachievements.org/guidelines/developers/handling-tickets.html) | Addressed status, reproduction, resolution |
| S05 | [How to Become an Achievement Developer](https://docs.retroachievements.org/developer-docs/how-to-become-an-achievement-developer.html) | Onboarding and first-set planning |
| S06 | [Achievement Design](https://docs.retroachievements.org/developer-docs/achievement-design.html) | Concept quality and variety |
| S07 | [Difficulty Scale and Balance](https://docs.retroachievements.org/developer-docs/difficulty-scale-and-balance.html) | Advisory balance guidance |
| S08 | [Achievement Scoring](https://docs.retroachievements.org/developer-docs/achievement-scoring.html) | Points guidance and absence of total cap |
| S09 | [Unwelcome Concepts](https://docs.retroachievements.org/guidelines/content/unwelcome-concepts.html) | Design exclusions and exceptions |
| S10 | [Progression and Win Condition Guidelines](https://docs.retroachievements.org/guidelines/content/progression-and-win-condition-guidelines.html) | Beaten route and typing |
| S11 | [Achievement Set Requirements](https://docs.retroachievements.org/guidelines/content/achievement-set-requirements.html) | Complete-set requirements and Missable advice |
| S12 | [Subset Design](https://docs.retroachievements.org/guidelines/content/subset_design.html) | Coherence, approval, revision relationship |
| S13 | [Multiset and Subset Types](https://docs.retroachievements.org/guidelines/content/subsets.html) | Set loading relationships |
| S14 | [Code Notes](https://docs.retroachievements.org/guidelines/content/code-notes.html) | Shared memory documentation |
| S15 | [Memory Inspector](https://docs.retroachievements.org/developer-docs/memory-inspector.html) | Memory investigation and search |
| S16 | [Achievement Development Overview](https://docs.retroachievements.org/developer-docs/achievement-development-overview.html) | Feature map; page is marked work in progress |
| S17 | [Minimum Required Versions](https://docs.retroachievements.org/developer-docs/minimum-required-versions-for-logic-features.html) | Client/feature compatibility |
| S18 | [Emulator Setup for Developers](https://docs.retroachievements.org/developer-docs/emulator-setup-for-developers.html) | Supported authoring setup |
| S19 | [Writing Policy](https://docs.retroachievements.org/guidelines/content/writing-policy.html) | Clear descriptions and text restrictions |
| S20 | [Banner, Badge, and Icon Guidelines](https://docs.retroachievements.org/guidelines/content/badge-and-icon-guidelines.html) | Image dimensions, readability, provenance |
| S21 | [Rich Presence](https://docs.retroachievements.org/developer-docs/rich-presence.html) | Lookups, formats, conditional displays |
| S22 | [Leaderboards](https://docs.retroachievements.org/developer-docs/leaderboards.html) | Lifecycle and value definition |
| S23 | [Getting Started](https://docs.retroachievements.org/developer-docs/getting-started-as-an-achievement-developer.html) | Local authoring and trigger testing |
| S24 | [Am I Ready for Code Review?](https://docs.retroachievements.org/developer-docs/am-i-ready-for-review.html) | Readiness evidence and testing |
| S25 | [AutoCR](https://retroachievements.github.io/AutoCR/) | Official linked automated review tool |
| S26 | [Welcome to the Dev Team](https://docs.retroachievements.org/developer-docs/developer-welcome.html) | Promotion and release handoff |
| S27 | [QA Team](https://docs.retroachievements.org/general/teams/qa-team.html) | Quality responsibilities and authority |
| S28 | [Maintainership](https://docs.retroachievements.org/guidelines/developers/maintainership.html) | Responsibility and credit transfer |
| S29 | [Achievement Set Revisions](https://docs.retroachievements.org/guidelines/content/achievement-set-revisions.html) | Standard changes, rescores, artwork processes |
| S30 | [Delta](https://docs.retroachievements.org/developer-docs/delta-values.html), [Prior](https://docs.retroachievements.org/developer-docs/prior-values.html) | Frame history versus last distinct values |
| S31 | [Hit Counts](https://docs.retroachievements.org/developer-docs/hit-counts.html), [Alt Groups](https://docs.retroachievements.org/developer-docs/alt-groups.html) | Persistent progress and group formula |
| S32 | [PauseIf](https://docs.retroachievements.org/developer-docs/flags/pauseif.html), [ResetIf](https://docs.retroachievements.org/developer-docs/flags/resetif.html) | Evaluation scope and resets |
| S33 | [RAIntegration TriggerViewModel](https://github.com/RetroAchievements/RAIntegration/blob/629fd08baaed1472a77daa436dbd72543d6d5e70/src/ui/viewmodels/TriggerViewModel.cpp) | Current Core/Alt group terminology |
| S34 | [RATools local-asset workflow](https://github.com/Jamiras/RATools/wiki/Dumping-Achievements-for-an-Existing-Game) | Script/local-file/emulator handoff |
| S35 | [RATools on Linux](https://github.com/Jamiras/RATools/wiki/Running-on-Linux) | CLI and graphical application scope |
| S36 | [rcheevos leaderboard runtime](https://github.com/RetroAchievements/rcheevos/blob/develop/src/runtime/rc_lboard.c) | Initial waiting and attempt lifecycle |
| S37 | [RATools allowed point values](https://github.com/Jamiras/RATools/blob/master/Source/Data/Achievement.cs), [achievement argument validation](https://github.com/Jamiras/RATools/blob/master/Source/Parser/Functions/AchievementFunction.cs) | Discrete values accepted by the current scripting tool |

Additional background: [RATools](https://docs.retroachievements.org/developer-docs/ratools.html), [Refactoring Requirements](https://docs.retroachievements.org/guidelines/developers/refactor-requirements.html), and [Developers Code of Conduct](https://docs.retroachievements.org/guidelines/developers/code-of-conduct.html). Refactoring's stricter conventions apply to that defined process; they should not be presented as universal formatting rules for every new set.


## Iteration 5 implementation status — 2026-12-01

This historical research remains the source-decision record; its earlier proposed workflow and Iteration 4 descriptions are not the current feature inventory. The finished private browser Site now has ten Creator Studio sections, including Native files, Review & release, Maintenance and Assets & credits. It imports supported one-game RACache bundles into separate local projects, preserves decoded original source text and native achievement IDs, shows upstream/local differences and note provenance, records revision-bound self-reported or synthetic native observations, and prepares local review/release/maintenance handoffs. Native proposals do not rewrite preserved original downloads. Hub clone import resets trusted review/evidence state.

The teaching evaluator, synthetic memory and bounded Rich Presence/leaderboard tools remain separate from native definitions. No native compiler/runtime, authenticated claim/role verification, shared-note upload, ticket closure or publication was added. Current routes, examples and format boundaries are in [README.md](README.md); the exact audit coverage and production follow-ons are in [AUDIT-IMPLEMENTATION.md](AUDIT-IMPLEMENTATION.md). The supplied build verification reports 80 Node runner entries containing 105 individual checks and an independent ship verdict for the browser prototype.
