# Iteration 13 — Library organization and achievement browsing

## Delivered surfaces

- Archive workspace with searchable active/archived lists, a selected-game effect preview, optional reason, explicit archive/restore, and Undo. The initial archive is empty. Existing game, award, plan, note, save, and manual-shelf data remains owned by its original module.
- A separate hidden-from-suggestions preference for an active game.
- Copy organizer with local, RomM, and Android source examples; per-device preferred copies; availability context; file lineage; Final Fantasy VII playlist members; candidate identity review; grouping versus separate edition; reversible choices.
- Game achievement browser with grid/list parity, query and status/type presets, deliberate objective reveal, pinning, and visible sample tips/comments/report counts.
- Cross-library achievement finder with system, earned/pinned state, type, points, and recognized-copy filters; named saved searches; illustrative player discussion; existing notes/checklist inspector.
- Blind first playthrough preference with a live example, exported for other modules to respect. Enabling it clears this module's local reveal choices.

## Integration API

`window.RALibraryTools` exports:

- `render(h, view)` and specialized `renderArchive`, `renderCopies`, `renderFinder`.
- `applyNavigation({view, id, gameId})`, `navigation()`; views are `archive`, `copies`, and `find`.
- `handle(action, element, h)`, `input(event, h)`, `change(event, h)`; action prefix `librarytools-`.
- `libraryPanel(h)`, `gameControl(game,h)`, `comfortPanel(h)` for existing entry points.
- `renderAchievements(game,h)` replaces the existing per-game achievement tab after its known-set guard. It uses the existing example achievement source and earned-state calculation.
- `achievementIndicators(game,achievement,h)` for other row presentations.
- `isArchived(id)`, `isHidden(id)`, `archivedCount(h)`, `isBlind()`, and `setBlind(value,h)`.
- `preferredCopy(gameId,device,h)` for contextual presentation; the returned object is explicitly a preview and does not change the native file/runtime owner. Device names normalize Windows, Linux/Steam Deck, Android and Mac.
- `reset()` clears the module's saved preferences.

The finder forwards its existing inspector note/checklist events to `RAGameWorkspaces`. Its close action clears the finder selection before the original workspace close handler runs. All other existing actions remain delegated to their original owners.

## Boundaries

All copy locations, availability and comparisons are illustrative. No file is read, copied, merged, patched or deleted. Grouping does not combine official progress or saves. Per-device preference only changes the displayed organizer selection.

The finder includes six authored objectives for each identified sample set, using current sample progress and its chosen Casual/Hardcore viewing mode. Points are not presented as difficulty. Community counts and comments are authored examples. A missing achievement-set identity does not acquire goals.

Archive hides items only from the launcher paths that consume `isArchived`; historical award/progress views intentionally retain them. Normal library and recommendation owners must apply this predicate at their entry points. Independent manual shelves remain intact.

## Existing visual system

The module extends the incumbent charcoal, gold, blue and written-state design. It reuses local cover artwork, the existing icon helper and inspector; no new raster assets or visual identity are introduced. Layouts adapt from a two-column archive/copy workbench and three-column achievement grid to a single reading column at phone widths. Body copy is 16px, routine controls 14px, secondary metadata 13px.

## Source context

- https://retroachievements.org/forums/topic/35361 — retaining earned history when hiding games.
- https://github.com/RetroAchievements/RAWeb/discussions/5357 — game achievement grid/list proposal.
- https://retroachievements.org/forums/topic/38339 — visibility of comments and guidance.
- https://docs.retroachievements.org/guidelines/content/games-with-parallel-releases.html — related releases and separate identities.

## Shared integration

- `game.js` delegates its identified achievement tab to the new browser, adds the commitment and archive/copy controls to Overview, excludes archived/hidden entries from suggested goals, and covers unearned compact-row names when blind mode is enabled.
- `community.js` covers all unearned comparison objectives when blind mode is enabled; its deliberate reveal checkbox remains available.
- `notification-studio.js` covers notification names/descriptions and substitutes the game cover for a scene while blind mode is enabled. The explicit earned-details control still reveals the selected example. Saved notification preferences stay intact beneath the global presentation preference.
- `play-guides.js` clears prior spoiler-level/editor disclosures when blind mode is enabled, covers unearned goal-order names until a deliberate Full spoilers selection, and preserves the reader's local reveal controls.
- `setBlind` invokes each module's `onBlindChange` adapter to close already-open disclosures when the preference becomes active.

This workstream ran JavaScript syntax checks only. Browser review and publication belong to the parent integration pass.
