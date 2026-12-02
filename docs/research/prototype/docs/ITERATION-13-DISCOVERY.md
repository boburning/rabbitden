# Iteration 13 — Discovery additions

## Surfaces

- `#discover/for-you`: goal/mode/time/system/readiness controls, a five-card game deal, previous deals, per-game reasons, a commitment brief, and recommendation preferences. Device, excluded hub, beaten state, Want to Play membership and unknown estimates are explicit controls. Hidden suggestions can be restored.
- `#discover/compare`: up to three games, separate beat/complete/master median examples with sample counts, challenge and preparation context, missable assessment, current progress and readiness. Preparation can be deliberately revealed under the global blind-playthrough preference.
- `#discover/shelves`: saved local rule shelves, editable name/rules, live match previews, deletion/undo and a direct deal-from-shelf action. These are independent from manual Library shelves and do not acquire play-along provenance.
- `#discover/series`: two series/publisher-style examples and an exploration collection, release-order rows, system/library/entry-type filters and editable personal journey scope. Distinct edition and subset-concept examples remain separate entries.
- `#discover/wishlist`: an illustrative read-only RA Want to Play snapshot, grouped by local readiness, with sample refresh, local Play next controls, no-set watching and official site/API handoffs.
- `#discover/catalog`: the incumbent RAPlayer catalog, including existing development watches and session chooser.

## Integration

`RADiscoveryStudio` exports `render`, `handle`, `input`, `change`, `applyNavigation`, `navigation`, `gamePanel`, `libraryPanel`, `reset`, `smartShelves`, `isRecommendationHidden` and `metric`.

Actions use `discovery-`. The module consumes root's existing hooks and calls `RALibraryTools.isArchived`, `isHidden` and `isBlind` when available. Archived and recommendation-hidden entries leave discovery matches; deliberately selected comparisons remain available. `gamePanel` and `libraryPanel` provide compact entry points.

State is stored under `ra-hub-discovery-v13`. Rule changes, comparison choices, hidden suggestions, saved smart shelves, personal series scope and sample refresh labels survive reload. Deal history and editor drafts last for the page visit. Local Play next writes use the incumbent app owner and persistence. No native state or official data changes.

## Data boundaries

All medians, sample counts and guide assessments are authored illustrative values. API links document their intended shape, not the origin of the example values. Medians are never remaining-time predictions. Unknown data stays unknown. Challenge descriptions and missable examples are separate editorial assessments, not difficulty inferred from rarity.

The Want to Play panel does not connect an account or fetch a real list. The official read endpoint supports the account itself or mutual followers; no official write capability is claimed. The profile handoff uses the official site root rather than an invented signed-in username URL.

Hub membership, local device availability and the subset concept are illustrative. The atlas is not a complete official hub mirror, and personal journey completion is not an official award. All imagery reuses existing locally sourced game artwork with its existing provenance.

## Verification

`node --check dist/discovery-studio.js` passed. Root owns the shared desktop/mobile visual review and interaction verification. No tests, backend work or browser automation were added by this workstream.
