# RetroAchievements catalog and game-page API contract

Research date: December 4, 2026 (America/New_York).

This document records the data contract behind the Discover, Library, and shared game-page prototype. The prototype uses explicitly identified sample data. It does not authenticate to RetroAchievements, fetch live account data, or write to an RA account.

## Evidence and scope

The comparison covers [the RA games directory](https://retroachievements.org/games) and [Super Mario World, game 228](https://retroachievements.org/game/228). The deployed site's footer identified RAWeb commit [`d4ebd0ee6f210d675ce9742002a5bd4ede0d247e`](https://github.com/RetroAchievements/RAWeb/commit/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e), committed December 3, 2026. API and query behavior below was checked against that commit, not inferred from third-party wrappers.

Primary API evidence:

- [Official V2 OpenAPI specification, pinned to deployed source](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/public/openapi/v2.json).
- [Public API route declarations](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/app/Api/RouteServiceProvider.php).
- [V2 game schema](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/app/Api/V2/Games/GameSchema.php) and [game response](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/app/Api/V2/Games/GameResource.php).
- [V2 achievement-set response](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/app/Api/V2/AchievementSets/AchievementSetResource.php).
- [Directory query and filter semantics](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/app/Platform/Concerns/BuildsGameListQueries.php).
- [Official V1 documentation](https://api-docs.retroachievements.org/).

No authenticated live API response was obtained during this design task. This is a contract and source audit. Future integration must qualify real responses, pagination, account visibility, missing values, and API errors.

## Product identity

Each RA game keeps its RA numeric ID as its canonical identity. The game page is `/game/228` whether entered from Discover, Library, Home, or an external link. Adding or removing Library membership never changes that URL. Game titles and future title changes do not define identity.

Keep three distinct pieces of state:

1. **Catalog identity:** the RA game and its achievement sets; always browsable without adding it.
2. **RabbitDen Library membership:** the user's saved selection in RabbitDen, controlled by Add to Library / Remove from Library.
3. **Local availability:** file detection, verified RA hash, emulator configuration, launch readiness, and repair state.

An RA progress record does not prove the user has a local file, and an Add to Library action does not acquire a file or enroll the game in RA's Want to Play list. Imported RA Want to Play entries must retain their provenance. Subsets retain their own set IDs and progress; they do not silently merge into base-set totals.

## API version and authorization

The current V2 base URL is `https://api.retroachievements.org/v2`. It follows JSON:API; request `Accept: application/vnd.api+json`. The specification supports `X-API-Key` authentication or OAuth with `data:read` for ordinary public data. Pagination defaults to 50; source validation permits page sizes from 1 through 100. These are service page limits, not a limit on the user's catalog. Follow all pages.

Every exposed V2 route in the audited public specification is read-only. There is no public mutation for Want to Play membership, comments, set requests, voting, or ticket submission. Those actions need a clearly labeled link to RetroAchievements, or a separately designed RabbitDen-local feature with no claim of RA synchronization.

V2 personal game lists require OAuth `game-lists:read`; an API key alone is insufficient for that V2 relationship. V1 [GetUserWantToPlayList](https://api-docs.retroachievements.org/v1/get-user-want-to-play-list.html) remains a documented read option for oneself or mutual followers, subject to the service's visibility policy. It does not provide a write endpoint.

V1 is in [permanent maintenance mode](https://github.com/RetroAchievements/RAWeb/blob/d4ebd0ee6f210d675ce9742002a5bd4ede0d247e/public/API/CODE_FREEZE.md). Prefer V2 for the new catalog and use V1 only for necessary fields or simpler supported reads. Do not make a new hand-written wrapper layer merely for names that an existing client already supplies.

## Directory controls and data feasibility

The RA directory has title search, system multi-select, set type, game type multi-select, achievement availability, progress filters for signed-in users, column controls, sortable data, pagination, and a random-game action respecting filters. The initial RA directory uses Base Sets Only, Has Achievements: Yes, and Players descending.

| Directory feature | Available data / endpoint | Implementation boundary |
| --- | --- | --- |
| Search by title | V2 `/games` supplies `title` and `sortTitle`; V1 `API_GetGameList.php` supplies `Title` | V2 has no title-search filter on the games index. Search a complete cached/indexed catalog; do not filter only the currently fetched page and present it as the full result. |
| Systems | V2 `/systems`; `/games?filter[systemId]=3` | The game index exposes one `systemId` filter. Multi-system selection requires a cached index or merged paginated queries. |
| Base sets / subsets / all sets | `/games?include=achievementSets`; set `types` contains `{gameId,type}`; V1 list and `ParentGameID` preserve legacy backing identities | V2's games index intentionally excludes titles containing `[Subset -`. Build subset browsing from the related sets; V1 catalog data can resolve legacy backing game IDs. Never assume the plain V2 game index includes every subset record. |
| Retail / Hack / Homebrew / Prototype / Unlicensed / Demo | RAWeb stores structured game tags | **Exact parity is currently blocked by public API coverage.** The website queries Spatie tags of type `game`; Retail means no game-type tags. Public V2 game fields do not expose those tags. Title-prefix classification is only provisional and must not be presented as authoritative RA taxonomy. Prototype fixtures explicitly model known types. Production needs an upstream tag field, another approved authoritative source, or a labeled RA handoff. |
| Has achievements: Yes / No / Both | `achievementsPublished`; V1 list optionally `f=1` | Can be filtered exactly over cached data. No corresponding V2 games-index server filter. |
| Progress / achievement awards | `/users/{user}/player-games`, `/users/{user}/player-achievement-sets`, `/users/{user}/awards`; V1 completion progress and awards | Join by game and set ID. The site's award filters use retained awards, which remain after revisions. Current percentage alone cannot reproduce them. |
| Title ordering | V2 `sort=sortTitle` | Use RA's sort title rather than stripping articles or tags with a new heuristic. |
| System ordering | Related system names | Cached sort, with stable title and ID tie breakers. |
| Achievements / points / players / release date | V2 sorts `achievementsPublished`, `pointsTotal`, `playersTotal`, `releasedAt` | Direct server sorting is supported; cached composites can reproduce filtered combinations. Respect release granularity and null values. |
| RetroRatio | `pointsWeighted / pointsTotal` | Derived cached sort; handle zero points explicitly. RetroRatio is not a review rating. |
| Beat percentage | `timesBeatenHardcore / playersHardcore` | Derived cached sort. Display unknown/not applicable when denominator is zero. This follows the website's hardcore-based directory metric. |
| Time to beat | `medianTimeToBeatHardcoreSeconds` and `timesBeatenHardcore` | Cached sort; the site suppresses the estimate until at least five beats. Describe it as a median, not a guaranteed play time. |
| Mastery count and time | Core set `timesMastered`, `medianTimeToMasterSeconds` | Available from included achievement sets. The website uses a five-mastery threshold for its time estimate. |
| Mastery percentage | Website divides core-set masteries by core-set hardcore players | **Exact percentage is not exposed by the public contract.** V2 AchievementSet omits set player counts. Do not substitute the game's player count. Show supported mastery count/median and link to RA for the website percentage. |
| Last updated | V1 list `DateModified`; V1 extended `Updated` fallback | The website uses max achievement `modified_at`, falling back to game `updated_at`. The V1 list's achievement timestamp matches the main portion; the V2 set `updatedAt` is not an equivalent substitute. |
| Leaderboard count | V2 `/leaderboards?filter[gameId]=228` total | Site counts non-hidden leaderboards. V1 list `NumLeaderboards` counts all, so it is not exact for this column. Use V2's visible index totals. |
| Claimed | V2 `/achievement-set-claims` or `/games/{id}/achievement-set-claims` | Join active/in-review claims by game ID; cache the shared claim inventory. |
| Tickets | V2 `/tickets`, `/games/{id}/tickets`; V1 ticket stats | Read support exists and visibility depends on account policy. The site's directory Tickets column is developer-only; do not show restricted details to ordinary users. |
| Random game | Cached filtered catalog | Select from the entire filtered result, not just a visible page. Disabled/empty state when no matches. |
| RabbitDen Ready to play / Needs setup / Saved filters | RabbitDen state | These are launcher additions. Do not imply RA supplied local file or emulator readiness. |

### Progress filter semantics

The website's internal values are `unstarted`, `unfinished`, `gte_beaten_softcore`, `gte_beaten_hardcore`, `eq_beaten_softcore`, `eq_beaten_hardcore`, `gte_completed`, `eq_completed`, `eq_mastered`, `revised`, and `neq_mastered`.

- None means no unlocked achievements **and** no retained beaten/completion/mastery award.
- Some (No Awards) means some unlocks in either mode and no retained award. Switching the displayed progress mode does not make Casual-only progress count as None.
- Exact award filters exclude higher award tiers; “at least” filters include higher awards according to the website's award order.
- Missing New Achievements means a retained completion/mastery award exists but the corresponding current completion percentage is below 100%.
- At least Beaten (Hardcore) includes a Hardcore beaten award, Casual completion, and Hardcore mastery.
- The website's `neq_mastered` option is labeled Not Yet Completed or Not Yet Mastered according to the preferred mode, but the deployed query excludes any retained completion/mastery award, irrespective of tier. A separate RabbitDen filter for “not mastered in Hardcore, including Casual completions” is a product addition and must not be described as the exact RA filter.

The V2 convenience `awardKind` filters are useful but are not a complete replacement for this joined UI logic. Preserve both current completion and historical earned awards.

## Shared game-page information and actions

| Surface | Supported source | Notes |
| --- | --- | --- |
| Game title, console, badge, box art, title image, screenshot, release | `/games/{id}?include=system` | Preserve stable RA ID and exact official names. Honor unknown release precision. |
| Publisher, original developer, genre and guide | V1 [GetGameExtended](https://api-docs.retroachievements.org/v1/get-game-extended.html) | `Publisher`, `Developer`, `Genre`, and `GuideURL` are not game attributes in V2. Empty values remain unknown rather than invented. |
| Official game and forum links | V2 game `links.webUrl`, optional `links.forumTopic`; V1 `ForumTopicID` fallback | Prefer supplied canonical links. V2 exposes the forum URL as a resource link even though it does not expose `ForumTopicID` as an attribute. |
| Players, earned points, RetroPoints, beat counts and median | V2 game fields | Keep RA score/achievement information prominent. Distinguish global community statistics from the user's progress. |
| Set selector, set totals, completion/mastery counts and median | `/games/{id}?include=achievementSets` | Actual API type values include `core`, `bonus`, `challenge`, `specialty`, `exclusive`, and transition `will_be_*` values. UI may use Base Set while preserving the exact value internally. |
| Achievement rows | `/achievements?filter[gameId]={id}&include=achievementSet,developer` | Title, description, points, weighted points, badge/locked badge, type, display order, created/modified dates, and author relation are available. `filter[state]` supports promoted/unpromoted; `filter[type]` supports achievement types. |
| Achievement rarity | V2 `unlockPercentage`, `unlockHardcorePercentage`, `unlocksTotal`, `unlocksHardcore` | Prefer provided percentages. V1 deprecated `NumDistinctPlayersHardcore` equals total players and is unsuitable as a hardcore denominator. |
| Unlocked/locked and earn dates | `/users/{user}/player-achievements?filter[gameId]={id}`; V1 [GetGameInfoAndUserProgress](https://api-docs.retroachievements.org/v1/get-game-info-and-user-progress.html) | V1 `a=1` adds highest award. Use current account/ULID; user names are mutable. |
| Game beaten, set completed/mastered, playtime | V2 player-games and player-achievement-sets; user awards | Games are beaten; sets are completed/mastered. Do not merge base and subset progress or turn an old mastery into no award after a revision. |
| Set changes | `/achievement-set-versions?filter[achievementSetId]={id}` | Useful for revisions and refresh; not a substitute for a complete human-readable website changelog. |
| Unlock distribution | `/games/{id}/achievement-distribution`; V1 [distribution endpoint](https://api-docs.retroachievements.org/v1/get-achievement-distribution.html) | V2 returns promoted/unpromoted hardcore/casual histograms in `meta`. It is requester-sensitive for unranked users and based on per-game counters, so it does not provide the missing core-set mastery denominator. |
| Median times along progression | V2 achievement median fields; V1 [GetGameProgression](https://api-docs.retroachievements.org/v1/get-game-progression.html) | V1 includes sample counts for beat/complete/master and achievement medians. Do not fabricate estimates when values are null or evidence is insufficient. |
| Top achievers and recent masters | V1 [GetGameRankAndScore](https://api-docs.retroachievements.org/v1/get-game-rank-and-score.html); V2 `/user-awards?filter[gameId]={id}` | V1 is a top-achiever/latest-master subset, not arbitrary full leaderboard pagination. V2 awards can supply recent earned awards. |
| Competition leaderboards | `/leaderboards?filter[gameId]={id}`, `/leaderboards/{id}/entries`, `/users/{user}/leaderboard-entries` | Scores, formatted score information and ranks are supported. Keep these distinct from achievement completion rankings. |
| Comments | `/games/{id}/comments?include=author`; V1 [GetComments](https://api-docs.retroachievements.org/v1/get-comments.html) | Reading and paging are supported. Post/reply opens RA. Render user text safely. |
| Supported files / patch links | `/games/{id}/hashes`; V1 [GetGameHashes](https://api-docs.retroachievements.org/v1/get-game-hashes.html) | V2 returns `raMd5`, name, compatibility, labels, optional patch URL, timestamps. Compatibility is checked against local hashing, not inferred from filename. |
| Safe patch/repair | RabbitDen local workflow plus supported hash evidence | A patch URL is not a complete source/target recipe. Verify required input and resulting RA hash; preserve originals and make explicit which game/set the output targets. Never assume all subsets need patching. |
| Hubs and series browsing | `/hubs`, `/hubs/{id}/games`, `/hubs/{id}/links` | Hub lists are supported. There is no direct game-to-hubs relationship in V2; reverse membership requires indexing known hubs. Similar Games hubs are explicitly excluded from the ordinary hub index. |
| Set request, issue report, forum, contribution, comment posting, RA Want to Play edits | RetroAchievements web links | Public API does not offer these writes. Handoff labels must identify RA as the destination. |
| Ratings / reviews | No current supported game-rating API | `API_GetGameRating.php` returns HTTP 410; source states the rating feature was removed. Do not invent RA star ratings or a review score. |
| Full contributor/maintainer credits | Achievement developer relation is only partial | V2's achievement schema still has a TODO for active maintainer. Author union is not the same as full set credits. Link to RA where complete credit information is not available. |

## Practical fetch plan

1. Cache systems and the paginated catalog with compact fieldsets. Acquire all required records before claiming exact global counts/search/filtering. Refresh on a reasonable cadence and retain a visible freshness state.
2. Resolve one game by numeric ID. Fetch game/system/set metadata first; request achievements and signed-in progress separately. Lazy-load community comments, leaderboards, hashes, tickets, and charts when their sections are opened.
3. Reuse the same normalized game entity in Discover, Library, Home, and the detail page. Merge user state by stable IDs instead of duplicating game objects per route.
4. Cache public metadata independently from account-specific progress. Clear or partition account data on account switches; keep API credentials out of shipped prototype assets and URLs.
5. Cache claims and catalog-enrichment data across cards instead of issuing per-row request bursts. Respect rate limiting, cancellation, `Retry-After`, and the official [API usage guidance](https://api-docs.retroachievements.org/).
6. Leave unsupported fields absent or explain their RA destination at the point of use. Do not present fabricated zeroes, invisible page-limited searches, or apparent successful RA writes.

## Upstream requirements for exact parity

To achieve full in-app parity without scraping website sessions, request these additions to the public V2 contract:

- Structured game tags (the authoritative Retail/Hack/Homebrew/Prototype/Unlicensed/Demo classification) and corresponding filters.
- Core/subset player totals and hardcore totals, or a published mastery-percentage attribute with documented denominator.
- Catalog title search, achievement-availability, set-kind, and composable multi-system filtering, ideally with the site's sortable aggregate fields.
- Direct game-to-hub and Similar Games relations if the complete website recommendation/hub context must be reproduced.
- Separately authorized write APIs if comment posting or Want to Play updates are to occur inside RabbitDen.

These are API capability gaps, not reasons to duplicate RA's database or silently scrape signed-in pages. The prototype may demonstrate the intended complete interface using labeled fixtures while production offers supported reads and explicit RA handoffs.
