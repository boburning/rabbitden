# Game types, sets and preparation

## Direction contract

THESIS: Keep the game, its achievement sets and its playable copies distinct while making the next useful action obvious.

OWN-WORLD: Extend the established RetroAchievements charcoal, gold and blue interface. Retain the achievement-focused hierarchy, compact navigation, system typography and existing artwork. Use a typographic placeholder when a genuine game image is unavailable.

STORY: Find any kind of game, inspect an additional set, choose what to play together, and prepare or repair only the missing prerequisite. A successful preparation leaves a separate, reusable copy and a readable receipt. Updates preserve the current version and save context.

FIRST VIEWPORT: Library exposes combinable game types and an independent set scope. Game pages keep Base progress prominent and expose additional sets without burying them in setup. Sets & Files connects session choices to eligible copies. Preparation leads with target, source match, result and one next action; technical provenance is disclosed on demand.

FORM: A code-led Operate extension of the incumbent design. All compatibility, fingerprints, patching, copy operations and emulator outcomes remain explicitly simulated. This iteration adds no runtime service or real ROM operation.

FINISH: Review the connected desktop and narrow layouts, exercise success and blocked paths, run focused source validation and the Impeccable detector, then receive an independent finish and documentation review before publication.

## Acceptance scope

- Retail, Hack, Homebrew, Prototype, Unlicensed and Demo are game classifications, with combinations supported.
- Base, Bonus, Challenge, Specialty, Exclusive and legacy states describe achievement-set relationships. Viewing a set does not select it for play.
- Base progress and recorded mastery retain their scope. Additional sets have independent progress.
- Preparation checks existing copies and configuration before proposing a patch, and checks a recipe's exact source revision.
- Repair restores the selected target; updating creates a separate version. Neither operation silently replaces the original or transfers save states.
- The prototype distinguishes requested, eligible and simulated loaded sets, and preserves the selected copy and session context.

## Implemented experience

### Find a game, then choose its sets

Library and Discover offer combinable game-type filters and a separate achievement-set scope. A Homebrew + Demo game remains one game. Unclassified metadata stays unclassified. Searching a set title can reveal its parent game and provide a direct action to view that set.

Game pages expose additional sets in the overview, the achievement browser, and Sets & Files. The six set roles are Base, Bonus, Challenge, Specialty, Exclusive, and Legacy. Set browsing changes the viewed progress and achievement list; the separate “Include in next session” controls govern launch selection. Specialty requires Base, Challenge is opt-in, and Exclusive/Legacy use their separate configurations. Bonus is not implicitly added by selecting Specialty.

Base awards and totals remain scoped to Base. Additional sets keep independent progress, including the illustrative shared “Pokédex discoveries” set shown for Crystal and Radical Red. Its shared key deduplicates the sample set rather than copying progress into two unrelated records.

### Prepare, repair, or update a specific copy

Preparation begins with the selected target and checks whether an existing copy or session configuration can satisfy it. Modern Bonus and Challenge examples need a selection change, not a patch. A patch recipe requires its exact sample source revision; a mismatch disables preparation and explains the needed input. Technical file fingerprints and recipe provenance sit in a disclosure below the decision.

Preparation creates a separate reusable copy. Repeating the operation reuses it. Imported copies can be playable with unknown lineage, but the prototype does not invent a recipe to rebuild them. A relink changes the location while preserving copy identity; a known prepared copy can be rebuilt at the same version. Updates prepare a separate version and leave the working copy selected until the player explicitly switches.

Save context is per copy. New outputs default to a fresh save; the optional in-game-save copy stays review-pending. Save-state transfer is not offered. Repair of the same prepared artifact retains its existing save profile. Receipts record the sample input, recipe/output, action, and save treatment.

### Launch and continue the chosen setup

Requested, eligible, and simulated loaded sets are displayed as different states. Any blocked requested set prevents launch. Session history captures copy ID, version, set selection, emulator, mode, and save checkpoint. “Continue this setup” restores that recorded configuration rather than silently choosing a newly prepared version. A missing previous copy leads to “Review last setup.”

Simulated achievement credit is applied to the selected loaded set. Exclusive-set credit cannot increment Base progress. The existing offline companion remains explicitly Base-only; additional or unscoped stale pending records are retained for review, not credited to Base.

## Example walkthroughs

| Example | What to try | Expected result |
| --- | --- | --- |
| Library | Select Homebrew and Demo together | Mega Man X appears once with both classifications; Gran Turismo 2000 remains a separate Demo. |
| Sonic the Hedgehog 2 | View Extra discoveries, then open Sets & Files | Bonus progress is separate from the mastered Base set; viewing did not select Bonus for play. |
| Sonic the Hedgehog 2 | Include Bonus and Challenge | Both reuse the compatible copy, with no unnecessary patch. |
| Pokémon Unbound | Review preparation with the wrong source revision | Preparation is blocked until the matching sample source is selected. |
| Pokémon Unbound | Prepare, then prepare the same target again | A separate copy is created once and subsequently reused. |
| Pokémon Radical Red | Prepare the available update | The new version appears alongside the working copy; the working copy stays selected. |
| Repair queue | Review ready actions and input exceptions | Repairs and updates remain separate, with blocked cases requiring the missing input. |

## Visual system and assets

The extension retains the established system font, charcoal surfaces, gold primary actions, blue links/focus, existing navigation, and original artwork. New games without a genuine local cover use a readable title/system fallback. No new raster artwork was introduced. Dense set information uses separated rows and progressive disclosures; the narrow layout stacks the session summary and copy actions.

## Verification

- Root browser review covered desktop Library filtering, independent set browsing/selection, wrong-revision blocking, successful preparation, side-by-side update, and narrow Library, set rows, and Repair queue.
- The 390px iframe review produced a 375px content viewport with equal client and scroll widths on the checked routes; this verifies CSS responsiveness, not physical-device behavior.
- Existing focused regression files passed 49 top-level Node test entries with zero failures. The launcher and offline entries also run their existing internal assertion collections. See `reviews/game-types-sets/regression-tests.txt`.
- Changed JavaScript modules passed `node --check`; `git diff --check` passed.
- Impeccable detector ran once on changed UI targets. It returned advisory findings only. New stylesheet type sizes were aligned to the documented type ramp, including increasing provenance code from 11px to 13px. The remaining advisory findings concern incumbent border/shadow treatment and existing game palette/type literals. The raw report is `reviews/game-types-sets/impeccable-detect.json`.
- The independent review found an oversized no-artwork cover fallback in the desktop game header. Its width and flex basis now match the existing cover footprint, with a narrower container rule; the reviewer verifies this correction separately from the initial review.
- Independent visual finish and documentation reviews are recorded beside the detector report.

## Prototype boundary

All copies, revisions, fingerprints, preparation operations, repair outcomes, emulator sessions, and unlocks are local simulations. The example game identities are catalog fixtures; the additional set catalog, progress, and patch recipes are explicitly illustrative. This prototype neither patches ROM bytes nor validates real emulator compatibility, save portability, or current RetroAchievements eligibility. Browser-local sample state is not a runtime service or durable account database.
