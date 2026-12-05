---
version: 1
slug: catalog-browser
primary_target: dist/catalog-browser.js
related_targets: [dist/catalog-browser.css, dist/catalog-game.js, dist/catalog-game.css, dist/navigation.js, dist/app.js]
---

# Discover, Library and the shared game page

Mode: Operate. Rework the browsing structure inside the existing RetroAchievements charcoal, gold and blue visual system. The user explicitly chose the RA directory and game page as functional references, with RabbitDen's play, preparation, protection, planning and set workflows retained.

## Direction contract

THESIS: One searchable catalog and one canonical game identity. Discover browses all games; Library is a personal collection of those games. Opening a game never adds it to Library.

OWN-WORLD: Inherit DESIGN.md, system typography, dark neutral surfaces, gold primary actions, blue focus and links, existing contained game artwork and compact native controls. No identity replacement.

STORY: Find a game with familiar RA filters, compare set information, open its RA-ID page, and independently choose whether to save it or prepare a playable copy. Progress, set membership and local readiness are distinct.

FIRST VIEWPORT: A short heading, compact local navigation and one search/tool row lead directly to games. At 390 × 844, Discover and Library show at least one complete game entry; full filters disclose inline and applied constraints remain removable beside results. Library leads with recognizable games, personal progress and specific state-aware play actions. The game page gives personal progress priority, uses a compact phone section selector and set-details disclosure, and brings its first achievement into the initial viewport.

FORM: Code-led extension of incumbent seed dda2a989; the user-pinned directory specifies the composition. Signature interaction: the same RA-ID page survives Add/Remove Library, and Back restores the exact filter, sort and page state.

Iteration direction: apply NN/g progressive disclosure and recognition guidance, Baymard applied-filter research, Apple action-label guidance, Android adaptive-layout guidance and W3C reflow/focus/target guidance. Keep the existing identity and complete catalog capabilities. Details and rationale are recorded in `docs/CATALOG-UX-REFERENCES.md`. No new visual-world or system-token decision is being made. Motion remains limited to existing state transitions with reduced-motion support.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

Data boundary: finite sample catalog, saved local interactions and dated sourced metadata. API-supported reads, local derivations and official web handoffs remain distinguishable. No credentials, live profile mutation, downloads of games, or claims of native file operations.

## Completed implementation

Recorded December 4, 2026 after the catalog usability iteration and its F1 narrow-toolbar correction. This is an ordinary extension of the incumbent system; `DESIGN.md` and `.impeccable/design.json` remain unchanged. The completed source, rather than the initial direction text alone, establishes the details below. The earlier catalog rework remains historical evidence; the current review record is linked under Completion evidence.

### Catalog and membership

- `RACatalog` combines the existing player catalog, retained removed entries, and three additional source-identified games, deduplicated by RA ID. The catalog remains finite; “All games” describes this preview's catalog scope and has a separate full-catalog RA link.
- Discover defaults to Base Sets Only, Has achievements: Yes, Most played descending, List, and achievement/point/player columns. Library defaults to both achievement/no-set games, Recently played descending, List, and personal progress. Recent play uses successful local demo initialization history with numeric timestamps. A shelf URL without an explicit sort retains that shelf's authored Library order. Per-scope saved view and column preferences may replace their initial presentation.
- Search matches titles, alternate titles, system text, RA IDs, and authored subset titles. Search, a named Filters button with an applied count, and View remain visible. All eight filter fields share one inline panel: system, game type, set type, achievement availability, progress, readiness, Library/collection, and additional-set role. System and game type support multiple values; systems are searchable. Choices update results immediately. Removable active-filter chips remain outside the panel; Clear filters preserves sort, direction, page size, columns, and view.
- The Filters button exposes its expanded state and controlled panel. Close filters returns focus to that button. Show games/sets closes the panel without discarding choices, focuses the result count, and brings that count into view. View retains List/Grid, column selection, and random choice from the complete filtered result. Sorting stays beside results, with pagination below them.
- `gameHref()` and navigation formatting use the numeric RA ID. Membership is independent from browsing and local availability. In library opens the existing native dialog with explicit Remove from library and Keep in library actions, including the distinction from RA Want to Play. Removal retains the entity and personal/file records; re-adding returns to the same page. Undo is visible. Browser-storage failure is reported as visit-only state rather than saved success.
- Library rows place sample progress and the next useful action beside the game. The shared action resolves file availability first, then retains the runtime owner's readiness and action. Labels name the task, including Add a game file, Review patch, Choose a version, Check game file, Set up emulator, and Restore connection. Play/continuation remains conditional on existing runtime readiness; Library membership does not establish it. The captured retained demo state required restoration for several games; a ready state was not manufactured for review.
- Filter/sort/page values round-trip in the URL. The stored browse origin/URL and visit-local scroll map support returning to the preceding catalog context. Shelf, Archive, copy organization, and earlier discovery destinations remain in their existing owners.

### Shared game page

The game header has contained art, title, system/year/type, official source, membership, and the applicable preparation/launch action. The six desktop primary sections are Achievements, Leaderboards, Community, About, Play plan, and Sets & Files. More exposes Progress & awards and Help & reports. At 600px and below, one labeled native section selector retains all eight destinations. Existing bodies for planning, files, progress, and help are reused rather than given another state owner.

`#game/228` is the same destination from Discover or Library. `?set=legacy` and other available set IDs preserve browsed-set identity through game-section links and the phone selector. A direct URL without `set` restores Base; an unavailable set falls back to Base with a notice. Browsing a set does not alter next-session launch selection. Personal sample progress now precedes the set chooser and achievement list. Its current count, Hardcore/Casual viewing mode, and retained award remain distinct; an award does not assert completion in the currently viewed mode. Catalog totals and dated source information are available in Set details. Super Mario World's dated catalog count is 89; its authored achievement rows remain a six-example preview with a full-set RA link. Additional sets retain their own counts and progress.

Achievement search and All, Locked, Earned, and Working on controls stay near the list. A Filters disclosure holds sorting, type, Missable only, goal/Casual status, and deliberate requirement reveal. Its count and removable active summary expose relevant nondefault choices. Requirements disclosure, Working on, notes, and the existing achievement inspector keep their prior owners. Resetting achievement filters restores the search focus; opening an objective focuses the existing inspector heading.

Unavailable numeric and string game routes now complete the existing recovery view. The shared `isFocusActive()` condition keeps the new catalog's visible desktop sidebar and opened phone drawer interactive even when older storage contains `view: 'focus'`; a closed phone drawer remains inert.

### Visual implementation

Both catalog stylesheets consume existing semantic color variables and introduce no literal hex palette. The system sans, 32px desktop/28px phone heading, 20px section heading, 16px body/title, 14px controls, and 12px metadata continue the incumbent hierarchy. Local 13px compact labels remain surface details, not a new normative type token. Radii use the existing 4/6/7/8/12px values. Resting rows use dividers and tonal surfaces; contained covers remain the imagery. Catalog current links use blue underlines; desktop game sections retain a gold current underline. These local treatments do not replace the shared sidebar selection system. Primary controls retain gold, while catalog and game focus use the existing blue outline.

Desktop comparison rows become labeled stacked game rows at 600px; the disclosed filter form moves through four/two/one-column arrangements. Phone Library uses the shorter Library heading and compact shelf/management controls. At 360px and below, its result count/context occupy one line and a full-width sort field shares the next line with the 44px direction control; the F1 correction reflows the controls rather than hiding overflow. The game information sidebar follows the achievement list on smaller screens, with the phone section selector and compact progress region preserving room for objectives. Important catalog, filter, membership, and game actions retain approximately 44px controls.

On Discover, Library, and game routes at 600px and below, an accessible global-search button replaces the idle topbar input. Activating it expands and focuses the existing input; the existing Done flow finishes searching and restores the Library heading. Local catalog search remains directly visible. Visible focus, native labeled controls, written state, and sample/source qualifiers remain part of the implementation. These are recorded source and bounded browser observations, not a comprehensive accessibility certification.

### Data, API, and artwork boundary

See [the API contract](../../docs/RETROACHIEVEMENTS-CATALOG-API.md) for the dated official-source audit. The build does not authenticate, fetch live account records, or mutate an RA account. Structured game tags, exact core-set mastery denominators, complete contributor/gallery context, and public write operations remain API gaps or RA handoffs. Unknown snapshot fields remain absent; illustrative fixture metrics are labeled. Source-hosted RA cover URLs are referenced in `dist/catalog-browser.js`; the two exact title/in-game screenshot URLs and source-page provenance are recorded in [the game-page rationale](../../docs/CATALOG-GAME-DESIGN.md). No new shipping raster was created by this iteration, and existing asset files remain unchanged. Review JPEGs are browser evidence outside `dist`, not deployed artwork.

## Completion evidence

[Current review packet](../review/catalog-usability/packet.md) · [verification](../../docs/reviews/catalog-usability/verification.md) · [finish review](../../docs/reviews/catalog-usability/finish-review.md) · [final verdict](../../docs/reviews/catalog-usability/finish-verdict.md) · [documentation comparison](../../docs/reviews/catalog-usability/documentation.md).

The supplied verification records 39 passing focused tests, both catalog JavaScript syntax checks, and a clear diff check. The browser checks cover live Subsets filtering, closing the panel with usable focus, removable chips, explicit membership options and Escape focus return, mobile global search/Done, and retained Legacy-set navigation. The tests cover route recovery, membership/Undo, filter restoration and clearing, progress/award semantics, runtime action authority, numeric recent-play history, and authored shelf order. This documenter compared source and records; it did not rerun those checks.

The packet provides six desktop/phone/filter captures. Phone evidence uses 390 × 844 and 320 × 844 responsive iframe viewports, with 375px and 305px app content after scrollbars. The supplied measurements record the F1 Library correction at 305px client/scroll width, a 225px sort selector and a 44px direction control; the first Library row ends at 750px above fixed navigation. The 390px Library remains 375px client/scroll width, with its first row ending at 675px. The other two routes measure equal client/scroll widths at both sizes. These are browser observations, not physical-device validation or measured task-time gains.

The final reviewer reopened all six current required captures and returned **ship for the full requested catalog-usability iteration**: F1 resolved, with no material regressions or remaining findings. At 390 × 844, the reviewed captures show two complete Discover entries, one complete Library entry, and the first game achievement title and description above fixed navigation. The verdict supersedes an earlier recapture entry: the canonical 390px image and its fresh-path duplicate were byte-identical and subsequently displayed completely; OCR and pixel checks supported an image-presentation inconsistency rather than missing content in the saved raster. No UI source changed after the F1 correction.

This acceptance covers the six supplied viewport/state captures, sampled source, and supplied behavioral verification. The prior [catalog-rework verdict](../../docs/reviews/catalog-rework/finish-verdict.md) applies only to its earlier F1/F2 scope. Known stale sidecar/buildPath context directives remain report-only and were not repaired. Whole-product validation, API/native execution, comprehensive assistive-technology testing, user-study outcomes, and publication remain outside this evidence.
