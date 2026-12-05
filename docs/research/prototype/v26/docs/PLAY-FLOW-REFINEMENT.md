# A clearer path to play

## Direction contract

THESIS: Let players choose a game or achievement set, understand exactly what will launch, and resolve only the missing prerequisite.

OWN-WORLD: Preserve the RetroAchievements charcoal, gold and blue system, existing artwork, native controls, and achievement emphasis. This is an Operate refinement of the current prototype.

STORY: Open Library and see games immediately. Browse a meaningful set without changing the saved session. Intentionally play that set or continue the current setup. Prepare a separate copy only when required, with the original and save treatment clear.

FIRST VIEWPORT: A compact Library toolbar gives games priority. Game actions identify their target and known readiness. A short session summary remains beside the action at narrow widths; file management and technical evidence appear when needed.

FORM: Code-led refinement of the incumbent Operate world, seed `dda2a989`. Existing routes and components, with explicit set actions, shared launch checks, progressive disclosure and normal focus/scroll behavior. No new visual identity or real ROM operations.

FINISH: Focused behavioral checks, one combined desktop/narrow review with a bounded correction pass, one detector run, independent finish and documentation review, then publication to the existing private Site.

## Approved scope

- Consolidate Library filtering while retaining all filters and clear active choices.
- Separate viewed-set context from the next launch and give each an explicit action.
- Show known offline, mode, save, emulator and set blockers before launch.
- Use concrete, clearly illustrative set examples instead of every role on every game.
- Ask for source input only when missing, mismatched or ambiguous; retain full provenance details.
- Reserve repair actions for diagnosed problems; keep updates and healthy-copy management secondary.
- Preserve Base awards, original copies, version-specific saves, exact Continue and simulation boundaries.

## Implemented experience

### Library

The collection appears below a compact shelf and filter toolbar. **Filters** contains category/readiness, system, grid/list/focus view, game types, set scope and milestones. Sort stays beside the disclosure. Active filters have individual removal controls; Clear all resets refinements and search while preserving the selected shelf and sort. Games with overlapping types appear once.

The existing classifications remain independent of achievement-set relationships: Retail, Hack, Homebrew, Prototype, Unlicensed and Demo describe the game; Base and the available additional-set roles describe achievement experiences. A homebrew demo can retain both game-type labels. An additional set remains attached to its game rather than becoming a duplicate Library entry.

### Choosing a set and playing

The catalogue now uses a small number of concrete, explicitly authored examples per game. Most entries have only Base. Sonic demonstrates special stages, a no-shield challenge, an illustrative custom flight mod and a historical patched route. Chrono Trigger demonstrates side quests and a standalone boss gauntlet. The linked Pokédex example demonstrates shared progress across two games. These are prototype examples, not official catalogue claims.

**View achievements** changes the browsing context. **Play this set** intentionally chooses that target and its required dependencies:

| Target | Deliberate launch selection | Copy expectation |
| --- | --- | --- |
| Base | Base | Supported current game copy |
| Bonus | Base + Bonus | Same supported copy; no patch solely for the role |
| Challenge | Base + Challenge | Same supported copy; the written run rules apply |
| Specialty | Base + Specialty | The concrete example states whether alternate content is needed |
| Exclusive | Exclusive alone | Its own compatible copy in the standalone example |
| Legacy | Legacy alone | The exact historical sample patch in the legacy example |

The game header labels the viewed set. When it is outside the saved setup, the header offers its target action and separately names the current setup. Sets & Files puts the next-session summary before the catalogue and owns its primary action. File management and technical support remain available through **Manage files & versions**.

### Readiness and continuation

Library cards, game actions, set previews and the session summary share launch-readiness checks. The visible action names a known file, emulator, environment, set, save or connection remedy before launch. Offline play displays its effective Casual mode separately from the user's direct-play default. A missing required copy is surfaced before offline connection recovery; pending connection restoration still prevents a new launch.

**Continue** requires an actual recorded sample session and a matching verified checkpoint, selected sets, copy, mode, emulator and profile. A fresh or unverified save does not imply continuation. The active session retains its captured set selection when next-session preferences change.

### Preparation, repair and updates

Preparation starts with the intended outcome, original-copy preservation and save treatment. A unique known-good source is selected automatically; **Change source** remains available. Missing or mismatched input requires resolution. Save alternatives and recipe/checksum/RA-identity evidence are secondary disclosures.

Healthy copies offer **Manage copy**. Diagnosed faults use **Locate file**, **Rebuild copy** or **Choose matching file**, as applicable. Rebuild is offered only with recorded recipe lineage. Same-version rebuilds and relinks preserve copy identity, version and save context. Unknown imported lineage stays unknown.

Updates create a separate prepared version and retain the current selection until **Use updated copy** is chosen. Separate versions start with separate save profiles by default. An optional in-game-save copy remains subject to review; save states do not transfer. New prepared filenames use concrete target titles, while existing filenames are preserved.

At phone widths, the preparation dialog keeps its heading and actions visible while long details scroll.

### Progress and preservation

Base awards are independent of additional-set progress. Shared sample sets use one identity rather than duplicate collection credit. Removed illustrative entries retain prior progress and notes. An unavailable viewed example displays an explicit Base fallback notice; an unavailable launch selection stays blocked until the player deliberately chooses an available target.

## Suggested review path

1. Open Library and use Filters to combine game types and set scope. Close the disclosure and remove a filter chip.
2. Open Sonic → Sets & Files. Browse an additional set and compare **Viewing** with **Current setup**.
3. Choose a set that needs a separate copy. Inspect the outcome and save treatment, then expand Change source or verification details only if needed.
4. Use Manage files & versions to compare healthy management, a diagnosed fault and an update. The browser's sample scenarios expose these states without touching a real file.
5. Start and end a simulated session, then confirm that Continue follows its exact recorded setup.

## Verification and boundaries

The [verification record](../.impeccable/review/play-flow-refinement/verification.md) records desktop and 390px responsive captures, retained filter behavior, target selection, known blockers, preparation, a confirmed two-set sample launch and matching continuation. The final focused checks passed 61 Node test cases, 12 offline-harness cases and 48 launcher-harness cases. All 10 changed JavaScript files passed syntax checks. One Impeccable detector run returned 17 advisories and zero primary findings; its [disposition](../.impeccable/review/play-flow-refinement/detector-disposition.md) distinguishes the small correction from incumbent observations.

The [documentation record](../.impeccable/review/play-flow-refinement/documentation.md) preserves the established visual system and source boundaries. The fresh [finish review](../.impeccable/review/play-flow-refinement/finish-review.md) identified one guidance inconsistency. After its correction and two recaptures, the [final verdict](../.impeccable/review/play-flow-refinement/verdict.md) returned **ship at the scored-fix scope**, with nothing remaining. Publication is a separate Sites operation.

This remains an interactive prototype. It does not patch real ROMs, open an emulator, transfer save bytes or award official achievements. Phone evidence uses a responsive browser iframe, not a physical-device test. The layout and behavioral checks do not establish a measured usability-study result.
