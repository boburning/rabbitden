# Community research: player experience, iteration 8

Research date: December 1, 2026. The sample covers public RetroAchievements forum discussions, indexed Reddit discussions, current official documentation, and a community companion announcement. These are qualitative product signals. They do not establish the percentage of players who share a view or promise that a proposed integration is available.

## What this research changes

The most useful addition is a connected way to choose and plan a game: personal Library shelves, an explainable session chooser, a play plan, and a concise briefing before play. These expand the existing favorites, Play next, pinned goals, achievement notes, launch validation, and save history. Those existing features retain their own state and authority.

The Collections implementation in `dist/collections.js` provides named shelves with notes, manual member order, an inline game picker, rename, and reviewed removal with persistent undo. Game membership uses the existing local game IDs. Selecting a shelf intersects the current Library search and filters; the default sort uses the shelf's chosen order, while explicit title and progress sorts retain their order. It does not change favorites or Play next. The illustrated initial shelves are identified as sample shelves until the user edits them.

The Discover session chooser works from the local library or a selected shelf. Its choices cover continuing a journey or trying a different game, a session budget, setup readiness, unknown time estimates, and paused/satisfied play plans. Its reasons remain visible. Illustrative time ranges are explicitly editorial examples for a stopping point; they are neither measured activity nor time to mastery. Current in-game location is not detected. Optional play-plan summaries can improve ordering and exclude paused or satisfied plans. Runtime, offline, and emulator checks determine readiness through the existing Home readiness model; a recognized file alone is insufficient.

This document records the player research and Collections implementation scope. Root integration, broader iteration-8 features, browser verification, and publication have separate records.

## Findings and source register

### Personal collections and decision paralysis

On November 23, 2026, a player asks for a childhood-games checklist because a single Want to Play list has become overwhelming. An RA engineer says personalized lists are not supported yet and are intended eventually. This is reinforced by a January 28, 2026 request for personal lists of favorites, hidden gems, or short sets. The thread describes a manual checklist-URL workaround.

**Design implication:** named local shelves, visible purpose, adjustable order, a small choice set, and an explicit whole-library fallback. Local shelves should remain distinct from official Want to Play, set requests, and shared collections. Do not imply that shelf creation writes to RA.

Sources:

- [Personalized lists?](https://retroachievements.org/forums/topic/38514?comment=449789), November 23, 2026.
- [User created lists of games](https://retroachievements.org/forums/topic/34215?comment=384813), January 28, 2026.

### Missables need order and controllable disclosure

The August 9–11, 2024 Reddit discussion about missables contains different opinions on the value of difficult or numerous missables. Several comments nevertheless ask for chronological ordering, and one suggests stage-level awareness that avoids revealing later plot details. In the Super Mario RPG forum, a player supplies a tentative achievement order by earliest availability on May 4, 2026, edited August 13. A separate July 4–10, 2024 forum discussion describes plot spoilers encountered while inspecting achievement descriptions and asks for deliberate reveal controls.

**Design implication:** an optional, manually selected play-plan stage with ordered objectives and reveal controls can build on the existing missable filter. A route checklist records preparation; it cannot award achievements or infer the player's location. Creator-authored or community routes require source identity and revision context before a production implementation can rely on them.

Sources:

- [Missable Achievements](https://www.reddit.com/r/RetroAchievements/comments/1eodulx), August 9–11, 2024. Read through the search service's indexed discussion; a direct open was unavailable.
- [Super Mario RPG community ordering](https://retroachievements.org/forums/topic/259?comment=416170), May 4, 2026, edited August 13, 2026.
- [Spoilers in achievement descriptions](https://retroachievements.org/forums/topic/27147), July 4–10, 2024.

**Official constraint:** [Achievement Set Requirements](https://docs.retroachievements.org/guidelines/content/achievement-set-requirements.html), checked December 1, 2026, recommends Missable typing but does not require it. The absence of a missable flag cannot establish that a playthrough has no missables. The dedicated type, not a legacy title suffix, is the current data model described in the guidelines.

### Set-specific instructions are hard to find before a session

A November 14, 2026 feature request describes developer instructions buried in comments and forum threads and asks for them to appear in emulators. Examples include required arcade settings and a game's checkpoint behavior that affects whether accumulated progress survives a session.

**Design implication:** a source-linked briefing can separate required settings, recommended preparation, and optional tips. Acknowledging a briefing is a local planning action. It does not prove an emulator setting or a game checkpoint was actually observed. A future structured briefing should become stale when its source revision changes.

Source:

- [Developer's Notes (Feature Request)](https://retroachievements.org/forums/topic/38410), November 14, 2026.

This is a concrete recent request with specific examples, not evidence that every set has such instructions or that an official structured developer-notes API exists.

### Players need their own stopping point

An August 15, 2024 Reddit post describes nearly completed sets that the author does not want to revisit. Replies advise leaving them rather than forcing mastery. A March 2025 discussion similarly suggests taking a break or dropping a set when its challenges stop being enjoyable. An August 2026 official forum discussion describes changing appetite for long or demanding games.

**Design implication:** make Explore, Beat, Complete, Master, and selected personal objectives legitimate intentions. A plan can be active, paused, or satisfied for now without resetting progress. Suggestions should respect that choice and never reinterpret personal satisfaction as an official Beaten or Mastered award. This is a product preference, not a mental-health assessment.

Sources:

- [One or two achievements from mastery, but burnt out](https://www.reddit.com/r/RetroAchievements/comments/1esqb26), August 15, 2024. Indexed discussion; direct open unavailable.
- [RetroAchievements can make a favorite game less enjoyable](https://www.reddit.com/r/RetroAchievements/comments/1j5b8al/unpopular_opinion_retroachievements_while_fun_at/), March 2025. Indexed discussion.
- [I feel like I'm losing my passion for gaming](https://retroachievements.org/forums/topic/37242?comment=418783), August 2026.

### Session fit differs from mastery duration

An October 3, 2025 Reddit request asks for games suited to limited playing time. Replies distinguish short games, handheld games that accommodate brief sessions, and arcade games whose mastery may still be very demanding.

**Design implication:** ask how much time a player wants to spend now. Explain whether a suggestion matches known sample planning metadata, is already in progress, or has no estimate. A short session opportunity must not imply an easy or short mastery. Rarity and RetroRatio should not be converted into objective difficulty labels.

Source:

- [I have little time to play](https://www.reddit.com/r/RetroAchievements/comments/1nxf1jm), October 3–4, 2025. Indexed discussion; direct open unavailable.

The current prototype has no authoritative timing dataset. The shipped example ranges demonstrate the interaction and are labeled accordingly.

### A return-to-game notebook and focused companion view

A November 30, 2025 RetroArch Reddit announcement describes a desktop achievement overlay intended to avoid switching away from the game; a follow-up adds per-game notes. The CheevoDeck thread describes categorized tracked achievements, game notes, reminders, goal groups, guide access, and restoring the user's editing position.

**Design implication:** keep a concise current objective and return note near the next launch. A responsive browser companion can demonstrate this immediately. Native overlays, actual time detection, reminders while a browser is closed, and cross-device synchronization require separate integrations. Do not represent them as delivered by local browser storage.

Sources:

- [RetroAchievements Overlay](https://www.reddit.com/r/RetroArch/comments/1pa8an7/retroachievements_overlay/), November 30, 2025.
- [CheevoDeck community announcement](https://retroachievements.org/forums/topic/37433), original September 5, 2026; the retrieved announcement was edited November 26, 2026.

The latter is the author's description of their own tool, with community responses. It establishes a design precedent and claimed capabilities, not independent validation. The prototype does not claim these ideas are novel.

### Event goals should retain their context

On November 10, 2026, a player asks for easier recognition of achievements used in evergreen or memorial events; they want selected event objectives rather than necessarily mastering each game. A reply points to an existing setting for evergreen markers.

**Design implication:** personal goals can retain why a game was added and link to the official event. Do not assume an event remains active because its thread exists. Live eligibility, enrollment, dates, and awards require authoritative data and explicit integration. An event-aware feature is a future opportunity rather than a claim that RA lacks all event markers.

Source:

- [Feature: Achievements Present in Events](https://retroachievements.org/forums/topic/38351), November 10, 2026.

### Shared goals and comparison are discoverability opportunities

The “Can we add friends here?” thread begins December 3, 2024 and continues into 2026 with questions about following users and comparing progress. A moderator explains that these features already exist. The CheevoDeck announcement describes forwarding people to RA for social actions not exposed through its API integration.

**Design implication:** a future shared-game view can surface existing official destinations and explain their purpose. A prototype must identify invented people as sample characters and avoid claiming messages, follow changes, or shared progress were sent. This has more service dependency than local shelves and plans, so it is not the first implementation priority.

Sources:

- [Can we add friends here?](https://retroachievements.org/forums/topic/28961?comment=293237), beginning December 3, 2024, with later replies in 2025–2026.
- [CheevoDeck community announcement](https://retroachievements.org/forums/topic/37433), retrieved December 1, 2026.

## Implementation evidence

The Collections unit suite covers malformed storage, empty collections, stable identities, escaped user names and notes, intersection with existing filters, manual versus explicit sorting, duplicate and unknown member handling, persistent deletion undo, route callbacks, budget and unknown-time behavior, runtime readiness blockers, optional paused/satisfied plan integration, exact game destinations, and storage failure. Browser layout and interaction verification belongs to the iteration's combined review.

Local state is stored under `ra-hub-collections-v1`. Shelf names and notes are escaped at HTML boundaries. Imported or removed game IDs never create game records or grant readiness. Shelves can retain unavailable references so users can remove them deliberately. The module has no networking, credential handling, official account mutations, or telemetry.

## Research limits

- Public posts are a purposeful qualitative sample, not exhaustive community research or a vote count.
- Search-result snapshots can differ from refreshed forum pages. Exact dated topic URLs above are retained to make the evidence inspectable.
- Reddit evidence was obtained from indexed discussion text where direct fetches were unavailable; no private communities or signed-in content were accessed.
- No forum or Reddit message was posted. No community member was contacted.
- Only the official guideline cited above establishes a policy constraint. Other community comments are suggestions, experiences, or product claims.
