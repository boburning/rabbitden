# RetroAchievements Hub — documentation iteration 6

## Review scope and evidence

This iteration reviewed the full text of **all 132 Markdown documents** under the official RetroAchievements documentation tree. The source snapshot is commit [`6baeb57192906fcb18e84c7fae398dbfca0ff86d`](https://github.com/RetroAchievements/docs/tree/6baeb57192906fcb18e84c7fae398dbfca0ff86d), reviewed December 1, 2026.

| Source collection | Documents |
| --- | ---: |
| General documentation | 22 |
| Guidelines | 29 |
| Developer documentation | 67 |
| Documentation homepage | 1 |
| Draft / WIP pages | 7 |
| Orphaned pages | 6 |
| **Total** | **132** |

The complete source corpus contains **989,554 bytes**. Every local source file was checked against its official Git blob hash; all 132 paths and hashes matched. Navigation configuration was also read to identify drafts, excluded pages and dated references. This claim covers full text, not just headings or search snippets. It does not include every linked external tool, video, emulator manual, or text embedded in every image.

The machine-readable [coverage ledger](RA-DOCUMENTATION-COVERAGE.json) contains a record for each document: exact source URL and revision, blob hash and byte count, complete-read status, paraphrased rules, v5 coverage, baseline gaps, and the delivered v6 workflow with its remaining boundary. The baseline fields intentionally retain what was missing before this iteration. They should not be interpreted as an unresolved v6 issue list. The ledger and the app's documentation catalogue can be rebuilt with `python scripts/build-documentation-catalog.py` using the committed verified records. Supplying the original review directory additionally rechecks the raw source hashes.

## What changed

### Documentation becomes a working part of the launcher

A new **Documentation** workspace (`#documentation`) and command-palette entry provide searchable access to all 132 reviewed documents. **Find a guide** searches rule notes as well as titles. Area filters separate player, creator, policy and reference material. The default collection contains 119 main documentation pages; seven drafts and six orphaned pages form the separate 13-page collection. Saved guides persist locally.

A selected guide provides practical takeaways, its authoritative source, the exact reviewed revision, an iteration-specific implementation note, and a relevant workspace action. Four starting paths cover playing, creating, seeking support and contributing. Account recovery stays on the official site. The review page explains the source boundary and provides the complete coverage export.

Dated DevJam and DevQuest material remains useful reference material; the Hub does not infer that an event is open from a stale “Current” heading. WIP and orphaned pages do not establish current policy. The incomplete setup guide is identified as incomplete.

### Set quality covers the player experience and revision plan

Creator Studio now has eleven sections, including **Set quality**, organized around three tasks:

- **Coverage:** map required game content, routes and endings to actual draft achievement IDs; expose unmapped content and broken references; organize version, language, save-slot and asset testing observations.
- **Content review:** record a goal's purpose, difficulty, effort and scoring rationale independently of official achievement typing; review writing, unwelcome concepts, subset design and source-sensitive risks.
- **Change plan:** preserve original IDs and before/after intent, authors and consultation, ticket treatment and award implications; freeze a local review snapshot so material edits stale the recorded review.

The teaching project deliberately includes incomplete coverage to make the mapping workflow visible. A mapped goal is not evidence that the underlying game has been tested. Recorded native observations and external votes remain self-reported. Cloning a Hub project remaps draft IDs and resets trust rather than inheriting authority.

### Logic lab makes fragile assumptions observable

Test bench now separates **Project test cases** from **Logic lab & native plan**. Six lessons provide concrete interactions:

| Lesson | Working interaction | Limit |
| --- | --- | --- |
| Memory, Delta and Prior | Edit a byte sequence and step through the current, previous-frame and previous-different values | Synthetic values with an explicit zero-history starting convention |
| Two events in one frame | Compare changed-frame counts with known increments, including a modulo-100 wrap | Assumes a known collection counter; spending, resets and loads require separate protection |
| Frames and seconds | Change 50 / 60 / 75 Hz and the target duration; compare frame targets and centisecond display | The game's real clock still needs native observation |
| Pointer translation | Enter PSP, GameCube, Wii or PS2 pointers and offsets; inspect masks, endian size and documented RAM ranges | Does not discover pointers or read memory |
| Runtime requirements | Compare a supplied version against 35 documented feature-history entries | Does not detect an installed runtime or validate its memory map |
| Native test plan | Select concrete success and failure cases, add game-specific notes, and export identity, environment and revision | Inclusion in a plan never means a test passed |

The original limited evaluator remains bounded. Advanced native semantics such as accumulator chains, AddAddress, Remember/Recall and complex measured patterns are not silently approximated as full native validation.

### Review and maintenance preserve the meaning of evidence

Plan approval now uses the intended scope and outline, while readiness and code review use tested implementation content. A logic-only edit can leave the same plan decision current while invalidating implementation evidence. A material outline change invalidates plan approval. Older approval observations require reconfirmation when their old fingerprints cannot prove what scope was reviewed.

The junior request preparer checks current plan approval, seven elapsed UTC calendar days, an unpublished achievement page, the set-plan thread, AutoCR loaded by Game ID and reviewed, a testing explanation, and treatment of ignored findings. Editing an AutoCR URL invalidates its associated acknowledgments. Incomplete requests can still be copied or downloaded, with the missing items included.

Maintenance cases can link observations to before-fix reproduction, false-trigger prevention and legitimate completion. Preparing a **Fixed** handoff requires an asset identity, reported core and hash, preserved original and proposed definitions, reproduction of the original problem, and current negative and success observations. Removing observations or changing the proposal makes the handoff stale. Synthetic examples cannot satisfy a real case's evidence requirements.

### Media review records provenance and authority

Assets & credits adds source type, AI involvement, capture context, approval route and approval source. Findings distinguish generated-from-scratch art, external fan art, artwork from another port, reused media, SteamGridDB attribution and banner replacement authority. Replacing or removing an image clears the previous provenance and review observations.

These controls organize human review. They do not establish ownership, authorize a replacement or automatically judge artistic suitability.

### Rich Presence compares contexts

The bounded Rich Presence preview now compares title, menu, gameplay and ending fixtures. It identifies a valid but static display, distinguishes static logic from insufficient fixture variation, and prompts privacy review for character-data macros. Native validation remains separate. The fixtures are teaching contexts and cannot establish that a real game exposes those values at those addresses.

### Player help and compatibility testing become usable handoffs

Game **Help → Prepare manual unlock request** now collects official achievement URLs or IDs, an explicitly selected Casual or Hardcore mode, bug versus network cause, applicable ticket, proof links, achievement type, and a description of the earned result. It checks challenge-video coverage and the documented network-only screenshot case, validates plain public URLs, and requires the author to review the supplied links. More than three achievements receive a comma-separated ID list in the draft.

The tool does not infer official IDs from fictional sample achievements. It can preview and download an incomplete local request and explains the outstanding requirements. It does not submit a message, create a ticket, verify the evidence or award an achievement.

Sets & Files expands player compatibility testing with patch source, rationale, candidate category, completion/mastery goal and commitment to the maintainer's requirements. A request remains separate from the fictional approved assignment. Cosmetic changes are excluded from this program. Changes to the request or tested setup stale the corresponding local observations.

### Corrections to existing examples and labels

- The sample FFVII RetroArch configuration uses **Beetle PSX HW**. Standalone DuckStation remains distinct from the retired libretro core; PCSX ReARMed is not presented as an achievement-supported core.
- **Completed** uses Casual-inclusive progress; **Mastered** uses Hardcore progress, independent of the current browsing mode.
- A session with no confirmed mode reads **Mode not confirmed**. It cannot silently fall back to a Casual award or a known-mode save record.
- “Without using a guide” restrictions were removed from authored examples because that restriction is neither the documented player rule nor a reliable memory-observable condition.
- The region sample requires defeating a guardian; the optional-route sample requires acquiring a hidden cache. Entry-only and completed-save cases demonstrate why location or stored possession is insufficient.
- Muted and Untracked profile descriptions have distinct conduct, activity and statistics implications, with official guidance and team contact preserved.

## Source conflicts and judgment calls

The review did not turn every example into a validator. Dedicated current policy takes precedence over an old tutorial's achievement-design suggestion. The feature-version table takes precedence over stale future-release notices in individual logic guides. Dedicated junior rules provide the pathway when an older guide names a different channel. Event-specific rules remain scoped to that event.

Image guidance and upload limits can differ by purpose or implementation; the Hub does not invent one universal upload limit from conflicting pages. Cosmetic hash routes for developers are not conflated with the separate player compatibility-testing program. Current console/core guidance and real native testing take precedence over a dated memory-map anecdote.

These judgments are visible in Documentation → Review & source notes and in the individual review records. The official source remains authoritative.

## Scope retained from earlier iterations

The launcher still includes library discovery and progress, per-game sets and file identities, compatible-copy repair planning, save provenance, launch preflight, pending-award reconciliation, the RAOfflineProxy companion concept, native-source inspection, memory notes, synthetic achievement scenarios, leaderboards and local exports.

This iteration extends the existing web prototype. It does not create a native macOS, Linux, Windows or Android binary. Actual filesystem scanning, platform-specific hashing and patch execution, emulator setup and memory access, secure account integration, proxy execution, awards, claims and publication remain integration work. No real account credentials or official writes were used in the review.

## Verification

The [verification record](../.impeccable/review/audit-v6/verification.md) and [full test output](../.impeccable/review/audit-v6/test-output.txt) record 131 passing Node test-runner entries. Later focused runs passed 25 quality/documentation entries, then 11 documentation/Logic lab entries after the final markup-only correction. Static checks covered all 18 `dist/` JavaScript files, local HTML references and whitespace. These counts describe execution evidence, not the separate 14 teaching fixtures.

The independent [finish review](../.impeccable/review/audit-v6/finish-review.md) inspected all [22 captures](../.impeccable/review/audit-v6/screenshots.json) and requested one fix: move Documentation metadata after its titles. The [final verdict](../.impeccable/review/audit-v6/finish-verdict.md) confirms D1 resolved and **ship at fix-list scope** after three refreshed Documentation captures, without repeating a whole-site review. The one detector run produced 69 advisory findings and no non-advisory findings. `DESIGN.md` and its sidecar remained unchanged.

Desktop and 390-pixel responsive layouts, source-to-workspace navigation, local drafts, stale-state behavior and domain regressions are the relevant gates. Mobile evidence comes from an iframe, not a physical device. These checks do not claim native emulator compliance, live RetroAchievements access or official approval. This record describes prepared source; it does not record publication.
