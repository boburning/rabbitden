# Iteration 14 — documentation and design comparison

Date: 2026-12-02. Comparison base: `0d7062ed93f470021770f7da64f068aeb4dbac10` (current HEAD when reviewed).

## Scope and authority

This is the documentation review for the bounded cleanup and polish described in [the iteration-14 surface brief](../../surfaces/iteration-14.md). The comparison uses [PRODUCT.md](../../../PRODUCT.md), [DESIGN.md](../../../DESIGN.md), [the design sidecar](../../design.json), the current implementation diff, and Impeccable's `reference/document.md` guidance. The reviewed implementation files are `app.js`, `collections.js/css`, `home.js`, `journey.js/css`, `library-tools.js/css`, `discovery-studio.js/css`, `enhancements.css`, `play-experience.css`, and `player-history.js/css` under `dist/`.

The user requested refinement of the existing prototype. Incumbent seed `dda2a989`, the RetroAchievements reference, and the established charcoal, gold, blue, system-type, authentic-artwork language remain the design authority. This source review found no systematic change that warrants regenerating the token specification or its sidecar. Both files are preserved byte-for-byte. Surface-specific spacing and presentation choices below remain local to their task; they do not establish new global rules.

## Comparison and disposition

| Area | Incumbent design commitment | Iteration-14 change and disposition |
| --- | --- | --- |
| Library hierarchy | Games and their artwork remain legible within compact, task-focused navigation; secondary detail can be disclosed. | The two management introductions become one **Organize library** disclosure. Archive, copy management, and Smart shelves retain direct actions. The disclosure's open state is retained across the page's rerender. This is a hierarchy refinement within the existing flat workspace. |
| Manual shelves | Counts stay beside their category, sample fixtures stay labeled, and controls remain reachable on narrow screens. | Desktop shelf buttons become a horizontal chip row with active-game counts, written accessible count labels, selected state, and a gold focus outline. At 600px and below, a labeled native shelf selector replaces that row beside **New shelf**. Its options retain the same active counts and visible **Sample** qualifiers. The selector invokes the existing shelf-selection handler and restores focus after rerender; names, membership, creation, and selected-shelf organization retain their existing owners. |
| Responsive collection controls | A compact task region exposes detail on demand while retaining the next action. | At 600px and below, **Filters & view** discloses the existing system, sort, and grid/list/focus controls. Its summary states the selected system and view, and its `aria-expanded` state matches the visible controls. The open state survives rerenders within the loaded page. Desktop keeps its existing controls directly visible. This is a responsive presentation change, with no new filter or view feature. |
| Collection focus and search | Focus view is a collection presentation, and navigation retains a clear parent destination. | Focus styling, sidebar inertness, Escape handling, and card-arrow handling now apply only to the collection view. Archive and Manage copies keep normal navigation. Global search leaves either tool for the collection results. Breadcrumbs and document titles name these subviews. |
| Achievement destinations | Every current destination keeps its textual identity and visible selected state. | A shared six-destination row serves **Overview**, **Find goals**, **History**, **Memories**, **My recap**, and **Point history**. It replaces the separate History-family row and its unused styles, applies `aria-current`, and supplies matching subview breadcrumbs and document titles. Existing destinations and content owners remain intact. |
| Home identity and state | A game hero combines identifiable art, written readiness, mode-specific confirmed sample progress, and a meaningful next action. Requested mode is distinct from observed session state. | The leading continuation consumes the existing Home model for the featured game, readiness, progress, and primary action. Its progressbar exposes the corresponding accessible values. The launch-default note states that runtime confirmation occurs at launch. One applicable current-work prompt can appear above the hero; the detailed overview retains the rest of its existing content. This corrects presentation ownership without adding progress or readiness authority. |
| Home choice and phone hierarchy | The featured game remains changeable, and compact layouts preserve the next action. | **Change game** opens the existing Home chooser from Home or Play, focuses its current selection, and scrolls that chooser into view with the existing reduced-motion preferences respected. Selecting a game preserves the expanded overview. At 600px and below, Home uses a compact 112px artwork region, contained cover art for non-Chrono games, and full-width actions. These presentation changes raise the primary action without creating another game-selection owner. |
| Home preview honesty | Illustrative scenarios remain identifiable as examples. | Session-check, run-planner, checkpoint, briefing, and device-handoff previews receive local example wording. Game-specific planning links use the featured game's existing plan route. Non-Chrono cover art is contained; Chrono retains its existing scene asset. |
| Comparison and discovery | Ordinary fields and clear spacing support dense comparison. | Desktop comparison fields receive minimum widths, discovery explanation/preparation selectors regain their intended specificity, and adjacent primary/secondary action groups receive separation. These are local layout corrections using the incumbent controls and breakpoints. |
| Phone shortcut row | Compact navigation retains access to every labeled destination. | Home's existing workspace shortcuts use one horizontally scrollable row at 600px and below, with 44px minimum-height links. This replaces their taller phone arrangement and leaves the destinations unchanged. |
| History and Archive labels | Counts and form labels explain their meaning in words. | The month calendar adds **Counts show entries** beside the day-selection instruction. The Archive reason's **optional** qualifier stays in the label line. No history, award, or archive authority is added. |

The compact Library and shared achievement navigation reuse the existing color roles and system font. The selected shelf-count tint is a local warm state treatment; it does not create a second palette. The changes retain tonal surfaces and borders without adding resting-panel shadows. They preserve contained game art and use existing gold focus treatments. The specification's **Status Is Written**, **Actual Data**, and **Flat Workspace** rules therefore remain applicable without amendment.

## Product-truth correction

The initial compact-shelf diff removed the visible **Sample shelf** qualifier while retaining `example: true` on the initial fixtures. The documentation review reported the mismatch with the existing Product contract. **Resolved in source:** each fixture chip now shows **Sample**, and the responsive native selector includes **· Sample** in the corresponding option. Both derive the qualifier from the existing `example` flag, so the established edited-shelf behavior remains intact. This closes the documentation finding at source-review scope; responsive visual confirmation belongs to the separate browser record.

The redundant standalone discovery Library-entry renderer/export was removed after its entry points were consolidated under **Organize library**. Existing shared discovery styles and destinations remain available.

## Raster and provenance preservation

All 12 raster files under the shipping `dist/` tree were compared directly with their blobs at the comparison commit. Their complete file bytes are unchanged; no raster was added or removed. This preserves the embedded PNG provenance as well as image content. The existing manifest and WebP provenance sidecar were also compared directly and are unchanged. No provenance was rewritten, no image was generated, and no new rights or source verification is claimed.

| Shipping raster | SHA-256, identical to HEAD |
| --- | --- |
| `castlevania-sotn.png` | `1c60f06b0b321ad384df25c134f8e59c947bc6dd2260c0d4ccb312cac5e290e9` |
| `chrono-scene.png` | `7f7b72cb0353735303a898063f96a56ac384d749f41d590b2d151f64d22305eb` |
| `chrono-trigger.png` | `c55c37ea6c676ab2a67cf5cfe6971f17a1fe27f0144cd5ce0839afdfa0a3b217` |
| `donkey-kong-country.png` | `755764901dcbe267831b4a182b608571a2fad7163254e22937d14e80325b0b75` |
| `final-fantasy-vii.png` | `7a88f4adfd739373ad98a66e9353447f42c2aac80d244e4b740370dde9a98cf8` |
| `pokemon-crystal.png` | `74f90e94c1da18ac826f8a42941cbbf17c67bd034db2f2cc097f8eac4a011707` |
| `ra-logo.webp` | `d38eb50463611f717b30ba30c8bcfc056322ba6a7ac5642aaa6f80d607c1bd16` |
| `sonic-2.png` | `dcb5b5d803ccd7a74ef7f737cc156c934f49cf451cc0ba2f9380c87ae560e1fc` |
| `super-mario-world.png` | `466657dcd81010440c80381c12eaf15617e03258df911f3b6e5629565f33c8d0` |
| `super-metroid.png` | `28a071555b22cfdeb798d7d9c0e2f3c02bc26d0b4ad72ace1834a352d83be86b` |
| `zelda-alttp.png` | `64d4491ee2408d78492061bf39cf1ae8ade1cf2988ed64956f363bc12b03aff0` |
| `zelda-oot.png` | `c3f58a745b1a15c8f2e615931f99f53248ee5f69075714e7a4ae87e96cf97c3f` |

All raster paths in the table are under `dist/assets/`.

| Preserved authority or provenance file | SHA-256, identical to HEAD |
| --- | --- |
| `DESIGN.md` | `6f680093022bfd7f301e4104949d5eb06af94cf9a7e9ec34a1033f851b22d387` |
| `.impeccable/design.json` | `418a1b1526cd243cd9a07ade8f86f34cfef16bbadf79ab2dc58834c50be8683e` |
| `dist/assets/asset-sources.json` | `fb99aab573a093f0d3bb93c958da2e118873b15c934e2786dbc61b7f842fd8c3` |
| `dist/assets/ra-logo.webp.json` | `b47619db49e496dc530a4a987c55907f541395dca4a7f3a780ce9ba57da6ca0c` |

## Evidence boundary and disposition

This documenter reviewed the source changes and performed the byte/hash comparisons above. The saved [detector snapshot](detector.json) contains **127 advisory entries and zero primary findings**; it was read as supplied evidence and was not rerun. The implementation owner reports one detector pass. No browser, screenshot inspection, detector execution, unit-test suite, native helper, physical device, or live official service was run or independently validated by this documenter. Browser observations and the independent finish judgment are recorded separately by the implementation owner and finish reviewer; they are not inferred from this comparison.

The supplied [verification record](verification.md) documents **13 final captures** inspected by the implementation owner: eight desktop views, four 390 × 844 responsive iframe views with a 375px app area, and one 900px intermediate iframe with an 885px app area. Its bounded interaction checks cover Library organization, active shelf counts and selection, Filters & view, search from Archive/Copies, collection-only Focus behavior, shared achievement navigation, Home/Play game selection and progress, launch-review intent, discovery spacing, and the Archive label. The recorded Chrono phone state places its primary action at y=675–719 above the fixed dock; the second phone Home capture records contained Super Metroid artwork and its Casual offline launch action. Those are supplied observations for the named states, not physical-device validation or independently re-executed checks by this documenter.

Documentation disposition: **preserve the incumbent visual system and raster provenance; record the bounded behavior changes in PRODUCT.md.** This is a source-level design disposition, not a whole-application release verdict or evidence of publication. Historical evidence remains unchanged.

The subsequent [independent finish review](finish-review.md) opened all 13 final captures and returned **ship**, with no material fixes at iteration-14 cleanup scope. Its [final verdict](verdict.md) preserves that scope separately from this documentation comparison.
