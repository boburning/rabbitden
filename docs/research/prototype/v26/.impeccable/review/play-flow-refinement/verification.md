# Play-flow refinement verification

## Scope and capture method

The approved UX critique is preserved at `.impeccable/critique/2026-12-04T23-53-52Z__dist-index-html.md`. This is a code-led Operate extension of seed `dda2a989`, not a new visual direction. `docs/PLAY-FLOW-REFINEMENT.md` records the contract. No new artwork was generated.

The managed Sites preview served the current static source. The connected Browser plugin was unavailable in the preceding review, so the authorized cloud-browser fallback was used. Desktop captures preserve the browser viewport as returned by the capture API (1348 × 926 for the final Library and Sets & Files views; dimensions are retained in each image). Phone captures are crops of a 390 × 844 responsive iframe, with a 375px application area when a vertical scrollbar is present. These are browser layout checks, not physical-device tests. Viewport captures are not full-page claims; the lower filter capture intentionally shows the scrolled lower half.

## Observed behavior

- Library's first card starts at approximately y=454 and its first title at y=650 in the final desktop check, including the persisted offline companion notice. The approved critique's comparable desktop review placed covers around y=728–736 and titles near y=931. This is layout evidence, not a usability-study outcome.
- One Filters disclosure exposes category, platform, display, all six game-type choices, set scope, and milestones. Selecting Hack produces a removable Hack chip and two matching games. Closing Filters preserves the chip; removing it restores the collection without changing its shelf.
- Viewing Sonic's Tails flight adventure leaves the current session selection unchanged. The header distinguishes the viewed target action from the explicitly labeled current setup. Selecting a target intentionally updates its dependencies.
- The Sets & Files route has one primary session action before the catalogue. Repeated header launch/progress content was removed from this route. On the phone layout the session action remains visible before the catalogue.
- A missing Legacy copy is described precisely before connection recovery, even with the offline companion active. The effective Casual mode and separate Hardcore launch default remain visible.
- Known-source preparation leads with the separate-copy outcome, preservation of the original and the save treatment. Source choice, save alternatives and verification details are disclosures. The corrected phone dialog keeps Cancel and Prepare copy visible while the body scrolls.
- A prepared Sonic target followed Restore direct play → Restore & play. Session details reported Hardcore confirmed and exactly Base + Tails flight adventure loaded. Ending the session changed the current exact setup's action to Continue. This was entirely simulated.
- Explicit set navigation returned focus to the destination heading and the top of the route. Within-view filtering retained its control focus.
- Root scrollWidth matched clientWidth at 1348px on desktop and 375px in the checked phone Sets & Files and preparation states. The inspected console excerpt contained browser-extension metadata errors, not application errors; this was not a comprehensive log audit.

## Bounded corrections

The combined review identified the mobile preparation footer, duplicate launch emphasis in Sets & Files, repeated role wording in newly prepared filenames, singular set-count grammar, and prerequisite specificity. These were corrected and the affected views were recaptured. Existing prepared filenames are deliberately preserved; new copies use concrete target titles.

## Behavioral checks

- 61 Node test cases pass across Home, achievement continuity, Library filters, game workspaces and achievement focus. The combined Node runner reports 62, because it also wraps the separate offline harness.
- The offline harness passes all 12 internal cases.
- The launcher harness passes all 48 internal cases, including seven new shared-readiness cases and the later incompatible-copy-before-offline assertion.
- The game-workspace suite passed again after the precise blocked-set reason correction.
- All 10 changed JavaScript files passed syntax checks. The late runtime change was checked again; final whitespace validation is clean.
- The preparation implementer additionally ran 13 focused VM check groups for source defaults, save preservation, exact reconstruction, deferred updates and result handoff. Those temporary scripts were not retained; the report is implementation evidence, not a new committed test suite.

The saved logs are `docs/reviews/play-flow-refinement/behavior.log`, `launcher.log` and `workspace-final.log`.

## Mechanical review and limits

One detector run returned 17 advisories and zero primary findings. `detector-disposition.md` records the 12px simulation-label correction and the incumbent/local findings. No second detector was run. DESIGN.md, its sidecar and the artwork provenance manifest retain their established system.

No real ROM patching, emulator launch, save transfer, account linking or official RetroAchievements award occurs in these prototype flows. Physical devices, comprehensive assistive-technology testing, every theme and production service integrations are outside this pass. Independent finish review and publication are recorded separately.

## Independent review correction

The fresh review returned **fix** for one wording inconsistency: viewing guidance named Play when Set up could be the actual action, and the catalogue introduction did not qualify Base dependencies. The two strings now use action-neutral viewing guidance and state that Base is included only when required. The same desktop set-view and catalogue capture paths were replaced with post-fix evidence. A verdict review scores this bounded correction separately. No behavior changed; syntax and whitespace checks passed.

The independent [final verdict](verdict.md) scores the guidance fix resolved and returns **ship at the scored-fix scope**, with nothing remaining.
