# Iteration 13 — design comparison

Source comparison recorded on December 2, 2026. Scope: the `dist` browser prototype and the approved Discovery, personal history, Library, and play presentation extensions.

## Decision

**Preserve `DESIGN.md` and `.impeccable/design.json`.** This is an ordinary extension of the established prototype, as specified by the [iteration direction contract](../.impeccable/surfaces/iteration-13.md). The new surfaces continue the charcoal workspace, warm gold emphasis, blue links, system type, authentic artwork, flat task regions, and explicit sample-state language. They do not establish a new visual identity or require replacement design primitives.

The incumbent [design specification](../DESIGN.md) remains normative; its [sidecar](../.impeccable/design.json) remains the existing extension and component record. Neither file was edited or regenerated. The surface compositions and comfort settings described below are implementation details of this iteration, not additions to the global design contract. Preserving these files also avoids converting older documentation drift or component-local variations into new authority merely to make the implementation appear uniform.

This document records a source and provenance comparison, including the narrow correction recheck described below. It does not issue a visual shipping verdict or establish that publication occurred. Final desktop and 390px verification, the separate finish-review verdict, and publication are tracked by the integration owner.

## Evidence checked

- Read the Impeccable `reference/document.md` guidance and the iteration-13 direction contract. Compared the relevant product constraints in [PRODUCT.md](../PRODUCT.md), the design specification, the sidecar's narrative, breakpoints, motion and component examples, and the incumbent shared stylesheet.
- Inspected the rendering, action, state and style patterns of [Discovery Studio](../dist/discovery-studio.js), [player history](../dist/player-history.js), [Library tools](../dist/library-tools.js), and [play experience](../dist/play-experience.js), together with their corresponding CSS files.
- Checked entry loading and integration in `index.html`, `app.js`, `navigation.js`, `commands.js`, `game.js`, `home.js`, `journey.js`, `collections.js`, `play-hub.js`, `play-plan.js`, `community.js`, `notification-studio.js`, and `play-guides.js`.
- Read the workstream records for [Discovery](ITERATION-13-DISCOVERY.md), [history](ITERATION-13-HISTORY.md), and [Library](ITERATION-13-LIBRARY.md), plus the [preceding documentation comparison](../.impeccable/review/audit-v12/documentation.md). Workstream descriptions were compared with source rather than treated as visual verification.
- Compared the unchanged authority files with Git `HEAD`, read the existing [artwork manifest](../dist/assets/asset-sources.json) and [logo provenance sidecar](../dist/assets/ra-logo.webp.json), and compared each of the twelve shipped raster files with its recorded file hash.
- Rechecked the three corrections reported by the integration owner after the independent finish review: handheld comfort-field containment, exact incumbent input-color fallbacks, and Library return-action placement. This follow-up inspected only the relevant CSS and header source and confirmed that the design authority files still have no diff.
- Rechecked the subsequent mobile-arrival corrections in Discovery and History, including their disclosure handlers and accessible expanded/controlled-region attributes, and the removal of the Discovery briefing's visible eyebrow. This further pass was limited to the affected source and styles; the design authority and artwork manifest still have no diff.

No browser, detector, unit test, syntax-check run, or image-rendering cycle was performed by this documentation pass. No implementation, native, backend, or existing design file was modified. The only authored file is this comparison.

## Surface comparison

| Extension | Relationship to the approved direction | Incumbent system carried forward |
| --- | --- | --- |
| Discovery: `#discover/for-you`, `/compare`, `/shelves`, `/series`, `/wishlist`, `/catalog` | A constrained deal supplies up to five matching candidates, written reasons, and a selected-game commitment brief. Comparisons separate the selected finish goal, illustrative median, sample size, preparation and readiness. Saved rules, personal series scope and the Want to Play snapshot provide connected next steps. | Contained covers remain the principal visual identifiers. Gold locates the chosen candidate and primary action; green/blue readiness remains written. Ordinary labeled fields and flat ruled sections organize the comparison and rule editor. The original catalog remains available. |
| Personal history: `#achievements/history`, `/memories`, `/recap`, `/points` | A selected calendar date opens the corresponding story. Memory and recap views put player-selected moments before aggregate statistics. Point entries explain the difference between a historical award and the current set. | Gold selection, blue source links, thin dividers and system type continue the workspace language. The calendar and day panel are neighboring task regions. Existing covers and the labeled Chrono Trigger reference scene supply imagery. The source retains explicit example-history labels and separates recorded session minutes from unlock dates. |
| Library organization and achievement browsing: `#library/archive`, `/copies`, `#achievements/find`, and the existing game achievement tab | Archiving, hiding suggestions, preferred device copies, candidate grouping, grid/list achievement browsing, saved searches and deliberate spoiler disclosure support a manageable personal collection. | The archive and copy organizers reuse list/detail workbenches. The achievement browser preserves the existing objective source, earned-state calculation, pin owner and note/checklist inspector. Written preservation summaries, Undo, selected-state borders, contained covers and ordinary controls make the effect of a choice inspectable. |
| Handheld presentation and Encore: `#play/handheld`, `#play/replay`, Settings and existing play/offline entries | Handheld presentation gives the selected game more room, exposes a simple navigation strip, and supplies keyboard focus movement and reachable actions. Encore distinguishes account history, a trigger in this run, and a new sample award that still needs confirmation. | The dedicated shell continues the same charcoal/gold identity and existing artwork. Enlarged covers and a stronger gold focus ring adapt the existing focus-view idea. Replay uses flat rows, written outcomes, separate counts and a subdued pending region rather than a new celebration or progress model. |

The Discovery source places the reason and commitment brief immediately after the deal, with its own identity/facts layout. It does not encode a permanent side rail beside all five cards. The final mobile correction reduces the controls before the first candidate through a **Refine this deal** disclosure, while comparison remains in the navigation. The contract's five-candidate and adjacent-briefing intent should still be assessed from the final rendered viewport, not assumed from this source comparison.

## Shared visual and interaction rules

### Palette, type and depth

Discovery uses the existing named CSS colors throughout. History likewise uses the shared text, surface, line, gold, blue and semantic colors, with a few local image-backdrop and field fallbacks. Library tools contain additional component-local charcoal, border, metadata and state tints. Those variations remain local; this pass does not promote them into a second palette or replace the established color values.

The new styles inherit the existing system sans serif. Technical copy/file data keeps the monospace treatment. The body and routine controls remain close to the documented 16px/14px roles, while 13px metadata, 32px page headings, and the larger handheld title are surface-specific variations. The documented 30px headline and 12px metadata primitives were not rewritten to match every new selector.

Resting regions remain separated mainly by borders and tonal changes. No new floating-panel shadow system was found. The Library stylesheet's inset outline is a selected/control detail, not ambient elevation. Memory dialogs use the existing dialog mechanism. These decisions preserve **The Flat Workspace Rule**.

The optional stronger-contrast preference overrides the existing text, muted and line roles through a body class. It is a reversible presentation setting, not a replacement default identity. Text-size and density selectors affect the implemented reading preview and handheld content; their existence should not be read as a universal application typography audit.

### Status, controls and disclosure

The additions maintain **The Status Is Written Rule**: readiness, selected archive effect, available copy, replayed objective, pending new award, recorded session, point adjustment and local save boundaries are described in text. Icons and semantic color support those descriptions. Encore's replay count, new pending count and confirmed-preview count remain distinct in both the row and receipt rendering.

Controls reuse the shared button/icon helpers and ordinary labeled fields. Selection commonly uses `aria-pressed` or `aria-current`. Discovery and history preserve the 2px gold focus outline; Library tools use its existing-style 3px offset; the handheld surface intentionally uses a 3px gold outline with a 4px offset. These are source observations, not a claim of complete keyboard or accessibility validation.

Discovery's short cover response and the calendar's selection transition are state-driven. Local reduced-motion rules supplement the existing global reduced-motion rule. The handheld preference also supplies an immediate no-motion class. No motion review was performed from this documentation pass.

The global blind-playthrough preference is consumed by the new rendering modules and several existing objective surfaces. The inspected integration covers the game browser and compact goals, community comparison, notification preview, guide reader and play-plan disclosure owner. Per-surface deliberate reveals remain distinct from earned progress. This comparison does not claim blanket spoiler coverage of every historical screen, download or title; the integration owner's final review owns that behavioral boundary.

### Responsive composition

The new pages reuse the principle that task regions rearrange while the next action stays visible. Discovery reduces its five-column deal, then uses compact phone cards and wrapping controls. At 600px and below, its initial refinement fields move into a disclosure so the first game can appear sooner. History preserves a seven-column date grid while stacking the day story and reducing its gallery; at the same threshold, a **Change dates** control exposes period options and the aggregate summary on demand, leaving only a compact period selector before the calendar on arrival. Archive and copy workbenches become one reading column; the achievement grid progresses from three to two to one column. Replay rows retain separate written account/run states as the profile moves below.

The handheld surface hides the dense shell only on its dedicated route. At the mobile breakpoint its section navigation moves to the bottom; the ordinary shell gains a separate compact quick-navigation dock and corresponding content space. Full-game links and a desktop exit remain present. These layouts extend the established responsive behavior rather than imposing handheld composition on every page.

Some task breakpoints are new local values, including Discovery's 1230px adjustment, history's 1180px/1550px adjustments, and the Library workbench's 900px collapse. They remain task CSS. The sidecar's existing shell, game and Studio breakpoint record was not rewritten to treat every local threshold as a global primitive.

## Integration and state boundaries

All four new scripts load before `app.js`. New routes are parsed and formatted by the existing navigation owner. App action, input and change dispatch reaches the new owners before the generic handlers; Reset demo includes all four new state owners. The command palette and compact entry panels connect the additions to existing Library, game, progress, trophy, play, offline and Settings destinations.

Archive remains a local visibility choice. The inspected active-library, Home, recommendation, chooser and handheld paths consume the archive predicate. Historical progress and the underlying game records remain available. Hidden-from-suggestions is a separate preference, and a preferred copy is returned as an explicit preview without changing the native runtime/file owner. Existing pins, plans and manual shelves keep their original owners.

Discovery rules, history notes and choices, Library preferences, and play presentation/replay choices use browser-local state. Imported memory images use page-local object URLs; they are not uploaded or placed in persistent browser storage by this module. Temporary session/reconnection scenes do not establish a native launch or fresh runtime observation. Replay examples do not send awards or alter the account's actual progress. These distinctions are consistent with [PRODUCT.md](../PRODUCT.md) and the approved sample-interaction scope.

## Existing drift and current source observations

The following observations are recorded without rewriting the design authority or broadening this iteration into a cleanup:

1. **Historical game-tab description.** `DESIGN.md` still describes Overview, Achievements and Files & setup as the game page's three tabs. The pre-iteration `HEAD` navigation already includes Plan, Progress and Help as well. This mismatch predates iteration 13.
2. **Historical mode language.** Several design examples and sidecar snippets retain Softcore wording. The current product contract names the player-facing modes Casual and Hardcore, while preserving `softcore` as a legacy/technical value. These old examples were already present; this pass does not perform a vocabulary refresh. The new replay selector explicitly shows the Casual/Softcore alias and is not a third mode.
3. **Existing component-local variation.** The preceding documentation record already identifies local color/type/radius variations and the incumbent thin-border/wide-shadow observation. Those prior observations are context, not newly measured findings. No detector was run and no historical advisory count is presented as a current result.
4. **Design-token names versus runtime bindings — new consumers corrected.** The design frontmatter records `input-bg` and `input-line`, but the inspected incumbent CSS does not declare matching `--input-bg` or `--input-line` custom properties. The initial comparison identified new consumers without fallbacks. The source recheck confirms that Discovery fields now use `var(--input-bg,#181b1d)` and `var(--input-line,#4a5055)`, while the handheld note field uses `var(--input-bg,#181b1d)`. These are the exact existing design values. The implementation observation is resolved without changing the normative palette or treating frontmatter names as automatically declared CSS properties.

None of these observations authorizes a new visual world. Historical documentation drift remains recorded and unchanged; the current input-binding gap was resolved against the incumbent values.

## Narrow finish-review corrections

The integration owner reported three initial findings from the independent finish review and supplied their completed corrections. This documentation follow-up confirms the following in the current source:

| Reported finding | Correction verified in source | Disposition |
| --- | --- | --- |
| Comfort controls could exceed the narrow handheld reading area. | `play-experience.css` uses two `minmax(0,1fr)` tracks, applies `min-width:0` to the controls' children, contains selects with `width:100%;min-width:0`, and switches to one `minmax(0,1fr)` track at 480px and below. | Resolved in source. The final rendered width check belongs to the integration owner. |
| New fields relied on undeclared input-color custom properties. | Discovery field backgrounds and borders now supply the exact documented `#181b1d` and `#4a5055` fallbacks. The handheld session-note textarea also supplies the documented background fallback. | Resolved in source; no new tokens or design values added. |
| Archive, copies and achievement-finder return links preceded the main page heading. | Each header now begins with its `h1` and description. Explicit **Back to Library** or **Back to Achievements** actions occupy a separate heading-action region, aligned to the right on wide layouts and allowed to flow below on narrow layouts. | Resolved in source, preserving the existing rule that headings carry section identity. |

The final review subsequently requested that the initial phone views put the game or calendar earlier in the reading flow, and that the Discovery briefing use its game heading directly. The further source recheck confirms:

| Subsequent finding | Correction verified in source | Disposition |
| --- | --- | --- |
| Discovery's initial phone view placed too many controls before its first game. | At 600px and below, a **Refine this deal** button controls the collapsed filter region through `aria-expanded`, `aria-controls` and the `discovery-refine` handler. The duplicate heading comparison action is hidden while **Compare sets** remains in the navigation. Mobile deal actions are compact; a disabled Previous deal action is hidden, and the cover region is reduced to 170px. Refinement fields remain available when expanded and remain visible in the desktop layout. | Resolved in source. The first visible game and available control space remain subject to the integration owner's rendered confirmation. |
| History's period controls and aggregate summary delayed the calendar on phones. | At 600px and below, the selected period and **Change dates** action remain visible while period options and the summary are initially collapsed. `history-toggle-period` updates the expanded state; `aria-controls` identifies the retained options region. Month, year and date-range controls remain rendered and are exposed when expanded. The calendar itself remains outside the disclosure, and desktop period controls stay visible. | Resolved in source, preserving the date controls while prioritizing the calendar. Populated-cell visibility on arrival is a rendered-review observation, not a claim from this source-only pass. |
| The selected-game commitment brief carried an explanatory eyebrow above its game title. | `brief()` now renders the game title directly as its `h2`, with the main heading treatment. The visible **Before you commit** eyebrow and subordinate game-title `h3` are removed. The descriptive section `aria-label` and the brief's facts/actions remain. | Resolved in source, restoring the incumbent heading rule without changing design authority. |

These are scoped implementation corrections. They do not alter the preservation decision, require a design-system refresh, or establish a new global layout rule. No browser, tests or detector were run during these rechecks, and their source confirmation does not substitute for the finish reviewer's final rendered verdict.

## Artwork provenance and preservation

No new shipping raster asset was introduced. The inspected additions reuse the existing ten game covers, Chrono Trigger reference scene and RetroAchievements logo. The memories importer creates transient user-selected previews; those are not new bundled assets.

All twelve bundled raster files match the file hashes already recorded in `dist/assets/asset-sources.json`. That manifest retains source URLs, source pages and provenance records for every asset. PNG provenance is recorded as embedded text; the WebP logo retains its separate provenance JSON. The prior pixel-decode and provenance-embedding statements belong to the manifest's original verification; this pass performed file-hash comparison, not a fresh pixel-decode run. Reuse does not change the manifest's rights statement.

The following files are byte-for-byte unchanged from Git `HEAD` at this comparison:

| File | SHA-256 |
| --- | --- |
| `DESIGN.md` | `6f680093022bfd7f301e4104949d5eb06af94cf9a7e9ec34a1033f851b22d387` |
| `.impeccable/design.json` | `418a1b1526cd243cd9a07ade8f86f34cfef16bbadf79ab2dc58834c50be8683e` |
| `dist/assets/asset-sources.json` | `fb99aab573a093f0d3bb93c958da2e118873b15c934e2786dbc61b7f842fd8c3` |

The preservation decision is correct for this authorized extension. The initial three finish-review corrections and the subsequent mobile-arrival and briefing-heading corrections are confirmed in source. Final visual acceptance and publication remain separate evidence owned by the integration and finish-review passes.
