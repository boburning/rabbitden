# ADR 0002: Local data, evidence, and reversible operations

- Date: 2026-12-02
- Status: Implementation baseline
- Related decisions: D06, D09, D10, A03, A09

## Decision

Use SQLite/SQLx with versioned migrations for local library, plans, projects, and operation metadata. Keep original game/save bytes untouched; prepared artifacts have separate locations and provenance. Source revisions, observations, user intent, local drafts, and official results are distinct data types or explicit states.

A generic SHA-256 digest belongs to file integrity/inventory. RA identity requires the system-specific algorithm and an authoritative match. An entry can be present without being recognized, recognized without being eligible, and eligible without its current emulator session being initialized. Keep those dimensions separate.

Future write operations use a prepare/review/apply/verify record and conflict-aware recovery. Retain missing records and prior receipts when needed for diagnosis; do not silently erase history. Importing shared content does not inherit trusted review, caches, current runtime state, or identity approval. Migration failures surface visibly rather than replacing a database with an empty one.

Separate a catalog game, set, local copy, prepared copy/lineage, emulator installation/profile, ordinary save/memory card, emulator save state, and account/session. A shared RA game ID does not authorize two copies to share a save directory. Save states retain emulator/core/build compatibility; preparation and updates coordinate with running sessions. Local backup/restore/export precedes broad cross-device save synchronization.

Distinguish replaceable imported cache from user work such as notes, shelves, projects, preferences, and operation history. Before durable external builds, define migration backup triggers, failure recovery, readable schema-version ranges, and export/restore paths. Rolling back an application binary does not make it compatible with a newer database. The initial migration and refusal to reset corrupt/newer stores are useful F0 evidence, not a demonstrated production upgrade/rollback workflow.

The operation record supports the user's established automation policy. Routine authorized preparation and batches do not require a new prompt for every game. Ask when meaningful intent changes or the operation exceeds that policy, while preserving the same integrity and recovery checks.

## Evidence rules

Requested mode is not observed mode. Connected is not authenticated. Emulator activity is not an initialized RA runtime. Local queued awards are not server-confirmed unlocks. Reconnection does not imply successful synchronization. A reduced queue count cannot certify acceptance of every item. Offline proxy outcomes remain Casual, including after reconnecting.

Plans, test fixtures, native observations, and human/official reviews retain revision and environment context. Relevant edits stale affected evidence while preserving history. Readiness and completion are derived from those records; a view render cannot create evidence.

## Consequences

The model is more explicit than a single `ready` flag, but failures and recovery stay understandable. This prevents convenient UI defaults from quietly asserting compatibility, awards, or publication. Read-only inventory is the first tractable proof of this model; broader operation journals and evidence workflows are planned, not already implemented.

## Sources

- [Game identification](https://docs.retroachievements.org/developer-docs/game-identification.html)
- [Hardcore requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)
- [Preserved proxy integration evidence](../../research/prototype/RAOFFLINEPROXY-INTEGRATION.md)
