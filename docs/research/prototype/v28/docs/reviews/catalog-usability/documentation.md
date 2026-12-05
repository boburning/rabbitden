# Catalog usability — documentation comparison

Recorded December 4, 2026. Scope: Discover, Library, the shared game header/achievement controls, and the compact global-search entry on those routes. This is a fresh delegated Impeccable documenter pass using the shipped `reference/document.md` and documenter role guidance. The context launcher had already run in this session and was not repeated.

## Authority and comparison sources

This is an ordinary extension of the incumbent RetroAchievements charcoal/gold/blue Operate world. There is no approved identity replacement or system-token change. The completed source establishes implementation facts; [the surface direction](../../../.impeccable/surfaces/catalog-browser.md) and [UX reference review](../../CATALOG-UX-REFERENCES.md) explain the intended task and rationale. Research applications are product decisions, not measured usability outcomes.

Compared `dist/catalog-browser.js`, `dist/catalog-browser.css`, `dist/catalog-game.js`, `dist/catalog-game.css`, and the mobile search trigger in `dist/index.html` with `PRODUCT.md`, `DESIGN.md`, and `.impeccable/design.json`. Read the [review packet](../../../.impeccable/review/catalog-usability/packet.md), [verification](verification.md), and current [finish verdict](finish-verdict.md). Source checks covered defaults, filters, membership, action authority, route/set continuity, progress semantics, component styling, and responsive rules. This pass did not interact with the browser, rerun tests/detector, or independently judge the supplied screenshots.

## Recorded product behavior

| Area | Completed source evidence | Documentation consequence |
| --- | --- | --- |
| Catalog entry | Search, Filters with an applied count, and View precede results. All eight facets share the inline panel; system search and multiple system/type selection remain. | Replaced the older four-visible-facets/More filters description. |
| Filter feedback | Results update immediately. Chips remain visible outside the panel; Close filters focuses the trigger and Show games/sets focuses the results count. Reset retains sort, direction, page size, columns, and view. | Recorded live disclosure behavior and retained browsing choices without implying a separate Apply step. |
| Library continuation | Default sort is Recently played descending, using numeric successful demo-play timestamps; the default optional column is personal progress. Shelf routes without an explicit sort retain authored Library order. | Replaced the older default Library-order description and recorded the two corrected ordering cases. |
| Membership and next action | In library opens the shared native dialog with explicit removal. `primaryAction()` checks membership/file availability and then retains runtime readiness/action, using concrete recovery labels. | Kept saving separate from preparation and launch; retained the entity, progress, notes, file records, and Undo. No ready state is inferred from a saved label. |
| Game hierarchy | Sample personal progress precedes set selection. Set details holds dated catalog metrics. Desktop has six main sections plus two in More; the phone selector exposes all eight. | Recorded progressive disclosure while preserving current-set, mode, award-history, and next-session selection boundaries. |
| Achievement controls | Search and All/Locked/Earned/Working on remain near the list. Sort, type, missable, goal/Casual status, and reveal controls share Filters. The existing core owns progress, inspector, requirements, and Working on state. | Recorded the compact presentation without creating another state owner. |
| Mobile search | `dist/index.html` adds one labeled button. Catalog CSS shows it on the three target routes when the topbar is idle at 600px and below; the handler focuses the existing input. | Recorded reuse of the established search/Done flow, rather than a separate search implementation. |

Canonical numeric RA-ID routes, preserved filter/sort/page URLs, per-scope browser-local view/column preferences, set identity through section navigation, and unavailable-route recovery remain part of the earlier catalog implementation. The iteration does not turn sample profile state, authored achievements/subsets, local file records, or dated catalog snapshots into authenticated live data. [The API contract](../../RETROACHIEVEMENTS-CATALOG-API.md) remains the authority for read support, derivations, gaps, and official RA handoffs.

## Comparison with the incumbent visual system

| System area | Observed implementation | Incumbent relationship |
| --- | --- | --- |
| Palette and state | Both catalog stylesheets use semantic variables for surfaces, text, controls, gold progress/actions, and blue links/focus. Neither adds a literal hex palette. | Preserves the shared theme authority and the Status Is Written Rule. |
| Typography | System sans; 32px desktop and 28px phone page headings, 20px section headings, 16px titles/body, 14px controls, and 12px metadata. Some compact labels remain 13px. | Continues the existing hierarchy. Compact labels remain surface details, not new normative tokens. |
| Shape and depth | Existing 4/6/7/8/12px radii, neutral dividers, flat tonal panels, contained cover art, and native controls. Catalog current links use blue underlines; desktop game tabs use gold. | Preserves the Flat Workspace Rule and existing local tab treatments. No shadow, decorative silhouette, or new imagery system was introduced. |
| Task hierarchy | Secondary filtering, catalog metrics, management, and specialized achievement choices disclose near their content; result identity, progress, and the next useful action remain prominent. | Extends the One Task Lead and Local Tools Rules through this surface's composition. |
| Responsive composition | Filter fields reflow from four to two to one column; at 600px tables become labeled stacked rows and game sections use a native selector. Library toolbar reflows again at 360px. | Preserves the shell while adapting the task. These local breakpoints remain source details, not new sidecar tokens. |
| Interaction | Important controls retain approximately 44px targets, native labeling, visible blue focus, current/pressed state, explicit progress mode, and reduced-motion rules. | Continues existing interaction guidance. Source inspection and bounded browser checks are not accessibility certification. |

`DESIGN.md` and `.impeccable/design.json` were preserved byte-for-byte. Their SHA-256 values at the start of this pass were respectively `50d7a8a3f6ec15dd06faafc8d2ffa4ef435951e2464025e8051a9fd5ac2a341f` and `b74c4f22aaf198b910587629de49e9e2e720306ae07ddb934e79f170b6d3753e`. No provisional surface choice was promoted to a global visual rule.

## Evidence and acceptance boundary

The supplied verification records 39 passing tests across the four focused catalog/semantics/recovery/navigation files, both catalog JavaScript syntax checks, and a clear diff check. Browser observations cover filtering and focus return, chip removal, membership options and Escape, mobile global search/Done, and Legacy-set continuity. The single detector run returned `[]`; it was not repeated for documentation.

The independent finish review identified F1: Library's result toolbar exceeded the 305px app content width in the 320px viewport. The CSS correction gives the count/context one row and sorting a separate row with its direction button. Supplied measurements after correction record clientWidth/scrollWidth 305/305 at 320px, with a 225px selector, a 44px direction button, and the first Library row ending at 750px above fixed navigation. At 390px, the Library remains 375/375 and its first row ends at 675px. Discover and game also record equal client/scroll widths at both sizes. These observations establish a bounded reflow check, not improved task completion time.

The packet lists six real-browser screenshots: desktop Discover, Library, and game; the three-route 390px and 320px composites; and opened catalog/game filter states. The final reviewer reopened all six and returned **ship for the full requested catalog-usability iteration**: F1 resolved, with no material regressions or remaining findings. Its 390 × 844 assessment confirms two complete Discover entries, one complete Library entry, and the first achievement title and description above fixed navigation. The verdict uses these captures, sampled source, and supplied behavioral verification; the reviewer did not rerun browser interactions or tests.

The final verdict supersedes the earlier recapture entry. The canonical 390px composite and its fresh-path duplicate are byte-identical and subsequently displayed completely; independent OCR and pixel checks supported an image-presentation inconsistency rather than missing regions in the saved raster. No UI source changed after the F1 correction. The earlier catalog-rework ship verdict remains confined to its earlier F1/F2 scope.

Phone evidence comes from 390 × 844 and 320 × 844 responsive iframes, with actual app widths of 375px and 305px after scrollbars. Physical-device, authenticated API/account, native emulator, comprehensive assistive-technology, and representative-player study validation remain outside this record. Prepared source review and publication are separate outcomes.

## Files and artwork

Updated only the completed-implementation/evidence portions of `.impeccable/surfaces/catalog-browser.md`, appended the dated current usability section to `PRODUCT.md`, and created this comparison. No UI, test, asset, design-system, or configuration file was edited by this pass.

No new shipping raster was created for this iteration. Existing covers and the exact externally hosted title/in-game screenshot references retain the provenance in [the game-page rationale](../../CATALOG-GAME-DESIGN.md). Review JPEGs are browser evidence under `.impeccable/review/catalog-usability/`, outside `dist`; they are not newly deployed artwork.

## Drift not canonized or repaired

Previously reported sidecar/buildPath staleness remains report-only, outside this ordinary extension's authority. No system-file rewrite or drift repair was performed. F1's prior overflow is a corrected defect, not a reusable layout rule; the final reviewer resolved its reflow and capture-evidence questions at this iteration's stated scope.
