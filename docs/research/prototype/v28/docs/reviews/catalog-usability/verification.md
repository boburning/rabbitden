# Catalog usability verification

Reviewed December 4, 2026. Scope: Discover, Library, shared game header and achievement controls.

## Behavioral checks

All 39 tests passed across `tests/catalog-browser.test.cjs`, `tests/catalog-semantics.test.cjs`, `tests/catalog-route-recovery.test.cjs`, and `tests/navigation.test.cjs`. Zero failures, cancellations, or skips. Both catalog JS syntax checks and `git diff --check` passed. A separate behavior agent performed the final run read-only.

The checks cover canonical RA-ID routes, recovery, Library membership and Undo, retention of progress/file records, filter restoration, filter clearing while preserving sort/view, exact and at-least progress semantics, subset state, retained awards, runtime readiness authority, numeric local play-history ordering, and authored shelf order. Two behavior defects were corrected during implementation: numeric timestamps parsed as date strings and an old global sort preference overriding a shelf's explicit order.

Browser checks in the managed preview verified an applied Subsets filter (12 sets across 7 games), closing filters with focus on the results count, visible removable chips, saved-game options without accidental removal, Escape focus return from that native dialog, mobile search expansion and Done, and Legacy-set identity retained through section navigation.

## Visual evidence

See `.impeccable/review/catalog-usability/packet.md` and its six screenshots. Real desktop and responsive iframe browser views were inspected in one batched pass, corrected as a batch, then captured for confirmation. 390 × 844 viewports show two complete Discover entries, one complete Library entry, and the first game achievement title and description. Actual app content width is 375px due the iframe scrollbar. All three measure clientWidth375/scrollWidth375 at that size.

The 320px confirmation revealed a material Library result-toolbar overflow (clientWidth305/scrollWidth324). The independent reviewer requested F1, and a CSS-only correction now puts Library sorting on its own line at widths up to360px. Recapture measured clientWidth305/scrollWidth305, a fully readable225px-wide Recently played selector, a44px direction button, and the first Library row ending at750px above fixed navigation. Discover and game measured305/305. The390px Library remained375/375 with its first row ending at675px. All six final screenshots were recaptured after this correction. The final reviewer verdict is recorded separately.

One Impeccable detector scan on the four changed catalog/game source files returned an empty findings array. No second detector is planned. No new artwork or raster assets ship in dist; review screenshots are browser evidence, outside deployed assets.

## Limits

This is a finite interactive prototype using local sample profile state, illustrative achievements/additional sets, and dated catalog snapshots. These checks do not establish live-account/API behavior, native emulator operation, exhaustive assistive-technology support, physical-device performance, or user-study outcomes. See `docs/RETROACHIEVEMENTS-CATALOG-API.md` for retained read support, derivations, missing public contracts, and official RA handoffs.
