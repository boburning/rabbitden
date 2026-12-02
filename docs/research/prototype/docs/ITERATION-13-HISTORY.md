# Iteration 13: personal history and memories

## Delivered surface

`dist/player-history.js` and `dist/player-history.css` extend the incumbent charcoal, gold and blue workspace. They reuse existing sourced game artwork and the Chrono Trigger reference scene. No new raster assets, external writes, native capture, unit tests, or API requests were added.

The module exports `window.RAPlayerHistory` with `render`, `handle`, `input`, `change`, `applyNavigation`, `navigation`, `entryPanel`, and `reset`. Click actions use `history-`; input/change controls use `data-history-*`. All existing app helper arguments follow the community module convention.

## Routing and integration

- Load the CSS and JS before app.js.
- Route `#achievements/history`, `/memories`, `/recap`, and `/points` through the module. The base `#achievements` remains the existing progress overview.
- Optional history date IDs are accepted as `#achievements/history/YYYY-MM-DD`. Selecting a calendar day navigates to that date.
- `entryPanel(h)` provides a compact, illustrated entry for the existing progress and trophy views.
- Route module `handle`, `input`, `change` calls before the existing generic handlers.
- Include `reset()` in the current Reset demo operation, which reloads the app afterward.
- Spoiler decisions read `window.RALibraryTools.isBlind()` when available. Authored spoiler moments remain hidden by default; in blind mode, achievement titles also start hidden. Explicit one-moment reveals are held only in memory.

## History

The sample history contains distinct unlock, recorded-session, milestone, and return entries. Month cells open a selected-day panel; year months open their month; a date-range list supports custom periods. Day filtering, recap hearts, game links, a platform breakdown and source context are included. The recorded-duration sum uses only records explicitly containing session minutes. Unlock timestamps are not converted into play time.

## Memories and recap

The gallery contains a labeled reference scene and artwork-reference memories, with favorites, notes, covered story moments, a fit/zoom viewer, previous/next controls, and private share-card previews. The sample capture path adds an example entry. Actual image import creates a browser-local object URL and begins unassigned; the player can explicitly associate it with a game. Imported images remain in the open page only. No image is uploaded or stored in localStorage.

The recap supports 2025/2026 example periods, highlight choices, a personal title and note, a quiet-statistics preference, a navigable recap preview, and a plain-text notes download. Empty selection shows a useful prompt. Downloads do not publish to any account.

A RetroArch automatic-screenshot preference is a labeled profile preview only. It does not configure an emulator.

## Point changes

An illustrative Hardcore ledger separately presents earned, retained historical, revision and adjustment entries. Its arithmetic is 1,184 opening + 45 earned + 15 retained - 5 adjusted = 1,239. These example totals are independent of the prototype's current account summary. Selection exposes before/after values, the reason, and impact on current completion. Source links cover the official November 2026 retention announcement and release. No complete official adjustment-feed capability is claimed.

## State and validation

Period choices, recap highlights, memory notes, favorites, capture-preview preference, and the added sample memory use `ra-hub-player-history-v1` in browser storage. All imported image object URLs and deliberate spoiler reveals stay in the current page. Reset removes the storage key and revokes imported image URLs.

`node --check dist/player-history.js` passed. Browser and responsive review are owned by the root integration pass; this implementation did not run a separate screenshot cycle or detector.
