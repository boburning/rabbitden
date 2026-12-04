# Verification — achievement identity

## Scope
Buildless static prototype, checked from the existing Site checkout. No dependencies added. This is sample data, not a connected RetroAchievements profile.

## Code and state checks
- Changed JavaScript parses under node --check; git diff --check passes.
- Route round trips preserve all five milestone filters and existing shelf/category scopes; invalid values normalize to All.
- Transient VM checks cover Sonic mastery, Zelda Casual-inclusive completion with unfinished Hardcore, Metroid Beaten with unfinished set, historical mastery after expanded totals, unavailable linked-set progress, and fixed sample account scores when changing progress mode.
- A separate semantic reviewer ran nine transient VM checks: historical award retention; current HC beat after recorded Casual; retained HC beat with only Casual current progress; no invented dates; unknown progression goals; linked-set isolation; rail current/history distinctions; immutable independent score snapshot. All passed. No test suite or test fixtures were added.

## Browser evidence
Desktop viewport: 1363 × 936. Mobile harness: 390 × 844, with 375px content after native scrollbar. Screenshot files show actual rendering; mobile images are cropped from the captured browser framebuffer to the iframe bounds. Desktop full-page captures begin at document top. Game title outlines are the application's existing keyboard/navigation focus indicator.

Checked Home, Library grid/list, Sonic Mastered, Zelda Completed, Super Metroid Beaten, and Achievements. Light theme was verified on Zelda's header and full milestone rail. All measured root scroll widths equal viewport widths.

Interactions verified:
- Completed Library filter returns Zelda and Sonic, and encodes milestone=completed in the route.
- Grid/list switches keep selected milestone filtering.
- Casual/Hardcore progress controls do not change the Hardcore launch default or sample account score.
- Super Metroid linked Challenge set shows progress unavailable and no borrowed base award; restored Base afterward.
- Satisfied-goal Browse achievements opens the Achievements tab with All selected, rather than an empty Remaining view.
- Home Continue playing appears at y716–756, above the mobile dock beginning at y765.

First inspection found inconsistent Library badge slots/list alignment and a mobile Home CTA below the dock. One correction batch aligned Library slots, restored the list grid, compacted the score band, removed the duplicate Home history link and hid the command-palette shortcut on narrow screens. Final confirmation screenshots are the files in this directory. No further build-thread visual defect hunt was performed.

## Detector
One detector run over the ten changed implementation files: 19 advisory findings, no non-advisory findings. New off-ramp typography and badge radius were normalized to incumbent design roles. Remaining literal-color warnings refer to existing game fixture colors, not new styling. The original detector output is retained; it was not rerun.

## Limits
This checks the prototype at the captured sizes and themes, not every device or a production RA integration. The Achievements list retains its existing all-account sample scope, including an archived game; the top milestone counters describe the active Library. Score and milestone counts are explicitly sample values. The temporary responsive harness was removed before publication.

## Concurrent-source integration check

Remote 20c8979 advanced the existing Home/runtime flow during this task. A normal merge preserves both it and this achievement extension. Two continuity template conflicts were resolved; app.js merged cleanly. The newer state-aware primary play action, actual local play history, direct-ready launch, mode/save review and View play plan remain intact.

`node --test tests/home-workspace.test.cjs tests/launcher-lifecycle.test.cjs` passed 18/18 Node test entries (17 Home tests plus a lifecycle wrapper covering 41 checks). Syntax and staged diff checks passed. No unmerged files remain.

New integration-home-desktop.jpg and integration-home-mobile.png show the merged Home. The current existing offline scenario correctly names its action Review offline setup. It remains at y716–756 above the dock at y765, with unchanged score, feature progress and recent milestones. A browser check of the merged Completed Library filter still returns Zelda and Sonic, with the score at 12,480. The temporary harness was removed again. The earlier 15 captures and review document the unchanged achievement presentation; these two addenda document the Home integration.
