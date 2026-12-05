# Shared game page

Mode: Operate. This is an extension of the existing launcher palette and component system.

## Direction contract

THESIS: A game is a catalog destination before it is a local setup. Its achievement set is visible immediately; library membership is an independent choice.

OWN-WORLD: Keep the incumbent charcoal surfaces, gold primary action, blue links, system typography and contained game covers. Use compact rows and quiet dividers for comparison rather than repeated panels.

STORY: Find a game, inspect its set and requirements, decide whether to save it, then prepare a copy or keep a personal plan. Browsing and viewing another set never changes launch selection.

FIRST VIEWPORT: Cover and title with membership at the right; horizontal game sections; selected set and catalog totals; a separate compact sample-progress line; achievement search and meaningful rows beside game information. On phones the information sidebar follows the list.

FORM: Code-led extension of the user-pinned RetroAchievements world. Stable RA game ID routes are shared by Discover and Library. The signature interaction is adding/removing membership without changing the game page or discarding saved planning records.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Data boundary

Catalog totals supplied by `RACatalog.info` are separate from the existing authored sample progress. Super Mario World's dated official catalog total is 89; the root catalog aligns that fixture's progress denominator with this count while preserving earned values and existing award history. Personal progress and the small authored achievement list remain labeled prototype examples.

Achievement examples, rarity, leaderboard entries, comments and activity in this module are illustrative UI data. They are not a live RA response. Official links are read/write handoffs; no comment, Want to Play entry, ticket or request is submitted by this prototype. Public RA APIs can read the corresponding records, but public API write support is not implied.

Rarity and RetroPoints are distinct: the first is the fraction of eligible players with an unlock; the latter is a weighted point value. They are never used to claim time or difficulty. Retained awards remain distinct from progress in a changed set.

## Integration

`RACatalogGame.render(game, hooks, legacyHtml)` replaces the shared shell and primary catalog surfaces. Existing Play plan, Sets & Files, Progress and Help bodies remain in their current owners. The existing achievement inspector, spoiler disclosure, Working on list and notes are reused.

`applyNavigation(route, hooks)` receives every resolved game route and applies its selected set before the legacy body renders. `navigation(game)` returns the currently selected tab and optional `setId`. The root app routes this module's `handle`, `input` and `change` handlers before older handlers.

Game URLs use the shared RA game ID with an optional set query, for example `#game/228?set=legacy` or `#game/228/leaderboards?set=legacy`. Game section links preserve the selected set. A direct game URL without `set` opens Base, even if a different set was previously selected. Invalid or unavailable set IDs fall back to Base with an explanatory notice. Selecting a set updates the URL and browsing history without adding the game to the Library or changing the launch selection.

Primary tabs are Achievements (overview/achievements), Leaderboards, Community, About, Play plan and Sets & Files. More contains Progress & awards and Help. An official source link remains available on every page.

## Primary sources

- https://retroachievements.org/game/228
- https://retroachievements.org/game/228/hashes
- https://retroachievements.org/forums/topic/135
- https://api-docs.retroachievements.org/
- https://github.com/RetroAchievements/RAWeb/blob/d4ebd0e/public/openapi/v2.json

Public API mappings are recorded in the root catalog audit. The game page does not promise in-app access to web-only metadata, posting, gallery enumeration or the exact current mastery-rate denominator.

## Screenshot provenance

The About view embeds the exact title and in-game screenshot links exposed by the Super Mario World page on December 4, 2026. These are source-hosted assets; no raster was generated or copied into the project.

- Title: https://s3.retroachievements.org/game/screenshots/187/187906766/4b2234f841604dc897b2d62d2dd93de838170ed9/backfill-oelukiotmn49evgpGXW-thumbnail.png
- In-game: https://s3.retroachievements.org/game/screenshots/187/187906766/f7aceb87b518a3568a23111d1592ccfe9b817b49/f7aceb87b518a3568a23111d1592ccfe9b817b49-thumbnail.png

Both image URLs were opened through the source page. The full gallery remains an RA handoff. Leaderboard examples add both authored-order and title sort directions, both personal-rank directions, dated scores, a personal-standing summary, and Top scores/Around me views. Zero-board and no-set entries show a dedicated empty state.

## First browser-review corrections

Game navigation explicitly resets the incumbent sidebar `nav` flex direction and link treatments. Small-screen tabs wrap, keeping More's disclosure outside an overflow clipping region. A deliberate “Reveal requirements in this set” control writes the existing achievement-disclosure owner, including additional-set objectives, without changing the global Blind first playthrough preference. Turning it off restores the existing spoiler policy for those objectives.
