# Iteration 13 — choosing, keeping, and replaying games

## Outcome

This iteration implements the complete approved feature list as connected visual previews. It extends the existing RetroAchievements-inspired charcoal, gold, and blue launcher. Existing emulator, offline-proxy, community, guide, travel-pack, play-along, and Creator Studio workspaces remain available.

## Where the additions live

| Experience | Prototype route | Delivered interaction |
| --- | --- | --- |
| Recommendations | `#discover/for-you` | Deal five, previous deal, goal/mode/time/system/readiness controls, explanation, tuning, hide/restore, Play next |
| Before you commit | `#discover/compare` | Compare up to three games, beat/complete/master median examples, separate sample counts, preparation and readiness |
| Smart shelves | `#discover/shelves` | Name and edit rule sets, inspect live matches, save locally, delete/undo, deal from a shelf |
| Hubs and series | `#discover/series` | Release-order atlas, library/system/entry-type filters, scoped personal journeys, separate editions and subset concepts |
| Want to Play | `#discover/wishlist` | Read-only import example grouped by readiness, refresh feedback, local queue, no-set watches, official handoff |
| Archive | `#library/archive` | Archive/restore/undo with preserved history, reason and effects preview; hide suggestions independently |
| Copy organizer | `#library/copies` | Local/RomM/travel copies, preferred copy per device, identity review, related editions and existing disc workflow |
| Find achievements | `#achievements/find` | Cross-library search, saved queries, grid/list, filters, tip/comment/report indicators, deliberate reveals |
| History | `#achievements/history` | Month/year/custom range, selected-day stories, recorded-session context and recap highlights |
| Memories | `#achievements/memories` | Favorites, image viewer, zoom, notes, sample capture, local image import and share-card preview |
| My recap | `#achievements/recap` | Year/period highlights, personal title and note, quiet numbers, preview and text export |
| Point history | `#achievements/points` | Running example ledger, earned points, retained historical credit, adjustments and set changes |
| Encore | `#play/replay` | Replay profile, separate play mode, offline scenario, distinct replays/new awards, reconnect and review |
| Handheld | `#play/handheld` | Alternate shell, shelf, preparation, session, discovery, memories, keyboard focus and phone navigation |
| Comfort and blind play | Handheld Comfort and Settings | Device presentation, glyphs, text size, density, contrast, reduced motion, global blind preference |

## Connections between views

Archive membership affects the active library, Home continuation, game suggestions, collection pickers, surprise action, discovery, achievement finder, and handheld shelf. Earned history, notes, plans, saves and explicit manual shelf membership remain available. Hiding a recommendation is a separate local preference.

Blind first playthrough covers unearned objective titles and preparation details in the new achievement views, discovery, game goals, play plans, friend comparisons, notification previews, guides and companion summaries. Deliberate reveals remain possible. Enabling blind mode closes previous plan/guide disclosures; earned progress counters remain visible.

The handheld preparation screen reads the per-device preferred copy from the organizer. Its session preview reflects the chosen replay mode, Encore preference, sample connection state and next-session note. Discover and Memories use the same shared workspaces inside the handheld shell.

Encore receipts separate three concepts: an already-earned objective triggered again, a new sample award waiting for reconnection, and a new sample award confirmed in the preview. The offline scenario uses Casual/Softcore and explains that choice. It does not reset account history or generate official points.

## What the prototype demonstrates

Navigation and browser-local preferences, rule editing, archiving, selection, filters, notes, reveal controls and illustrative state transitions work. Imported images are held in the open page; a reload drops their image data. Existing reference artwork and a gameplay scene provide the starter memories, and are labeled accordingly. The recap text export is a local file.

Catalog statistics, median times, sample counts, guide assessments, history, point changes, readiness, file locations, imported wishlist records, captures and runtime observations are authored examples. They do not certify compatibility, elapsed playtime, difficulty, official awards or account state. Median time is shown as a population statistic and never as remaining time. Ports, editions and subsets keep distinct identities. The new views do not install emulators, transfer saves, patch ROMs, sign in, submit awards, publish guides or mutate RetroAchievements. The existing native helper is unchanged and was not revalidated in this iteration.

## Evidence and boundaries

The approved recommendation set was based on prior bounded primary-source and community research; this implementation did not perform another exhaustive documentation crawl. Source links in the workspaces lead to the official progression API, Want to Play API, hub guidelines, point-retention explanation, RetroArch achievement settings and the historical closed RAOfflineProxy Encore issue.

Verification uses JavaScript syntax checks, a desktop and 390 × 844 responsive browser review, representative visible sample actions and one static Impeccable detector pass. No unit tests or backend implementation were added. The independent finish review and design comparison are stored with this iteration's evidence. Device presentation is a browser prototype; physical Android, Steam Deck, gamepad and emulator behavior is outside this verification.

Detailed workstream notes: [Discovery](ITERATION-13-DISCOVERY.md), [History](ITERATION-13-HISTORY.md), [Library](ITERATION-13-LIBRARY.md), [Design comparison](ITERATION-13-DESIGN-COMPARISON.md).

## Finish result

The independent reviewer returned **ship at F1–F4 fix-list scope** after scoring all four material corrections resolved: phone Comfort containment, content-first phone Discovery/History, documented field boundaries, and title-led headers. Eleven refreshed captures were inspected for that verdict; it is not a second whole-surface review. The final design comparison confirms preservation of the incumbent design authority and all artwork.
