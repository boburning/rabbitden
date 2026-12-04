# Architecture

The shared Rust core is the application. The desktop shell and CLI are adapters over it. React renders domain results and gathers intent; it does not decide whether a file is compatible, a save is eligible, a patch succeeded, or an award was accepted.

## Boundaries

| Layer                         | Responsibilities                                                                                                           | Excludes                                                                        |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `rabbitden-core`              | Domain models, SQLite repositories/migrations, operations, scanning, evidence, integration policy, capability negotiation. | Tauri handles, React state, UI dialogs, direct assumptions about Android paths. |
| `raden` / full-name CLI       | Argument parsing, stable JSON/text presentation, exit codes, invoking the same operations.                                 | A second library scanner or different readiness logic.                          |
| Tauri shell                   | Native dialog/lifecycle/storage access, managed core state, typed IPC, platform adapters.                                  | A parallel domain model or generic remote-code/plugin execution.                |
| React frontend                | Accessible workspaces, query/filter/presentation state, clear pending/error/unknown states, explicit user intent.          | Credentials, secret-bearing URLs, independent official-state mutation.          |
| Android native adapter        | Storage Access Framework handles, permission/lifecycle behavior, intents, supported provider calls, background work.       | Emulating desktop process discovery or unrestricted filesystem permissions.     |
| External integration adapters | Translate one source's documented contract into a stable domain contract and preserve provenance.                          | Inferring capabilities from a brand name or inventing endpoints.                |

A monorepo keeps shared contracts, fixtures, migrations, and docs close to their consumers. Start with cohesive modules inside the core; extract additional crates only when an independent build/runtime boundary justifies it. Do not create a service or crate for every noun in the roadmap.

## F0 preparatory implementation slice

F0 opens a local SQLite database, inventories explicitly selected folders without modifying their files, streams fingerprints, persists results, and returns a snapshot to either CLI or desktop. All file compatibility begins as `not_checked`. File suffixes and titles are display hints only. Missing-file history and scan errors remain inspectable. Current APIs and verification belong to [implementation status](../IMPLEMENTATION-STATUS.md) and the code; the [bootstrap contract](../BOOTSTRAP-CONTRACT.md) describes the integration target. The original [F1 acceptance](../PLANNING-ADHERENCE.md#original-foundation-acceptance) remains open: real index/patch/emulator/reprocessing and player/recovery paths, events, and early native platform proof.

The desktop source lives under `apps/desktop`, the native shell under `apps/desktop/src-tauri`, and Rust clients under `crates`. Cargo default members keep core/CLI checks independent of GUI system packages. The web preview is a development/design surface and explicitly labels samples; it is not a browser-based native scanner.

## Data and operations

Persist domain state in SQLite with versioned migrations. Keep content files (originals, prepared outputs, optional captures, exported packages) outside the database and store explicit provenance/locations. Source paths are private local data. A generic file digest is a useful inventory fingerprint and integrity input, but [RA identification](https://docs.retroachievements.org/developer-docs/game-identification.html) is system-specific; the later adapter must use rcheevos and authoritative matching data.

Long work uses a core-owned operation with a stable identifier, phase, progress when measurable, cancellation policy, and result. Scan attempts persist independently of the caller and can retry from the beginning after interruption. Keep UI state separate from durable operation state. Future patch, save, and update operations need reviewed inputs, separate output paths, verification, an operation journal, and conflict-aware undo. An interrupted operation must remain distinguishable from completed work.

## Authority model

Keep separate records for:

1. Source assertions, with source/revision/time.
2. Local intent (selected file, set, account, mode, destination).
3. Local facts (files, fingerprints, installed executable/build).
4. Observations, with adapter/capability/session/sequence/freshness.
5. Verified remote results, with their actual response context.
6. Human review/approval, attributed and revision-bound.

This prevents a connected process from implying RA initialization, a planning checkbox from implying an award, or a clean local test from implying official release approval. See [ADR 0002](decisions/0002-local-data-and-evidence.md).

## Integration evolution

An adapter reports supported, unsupported, unknown, and stale capabilities separately. The central result records which adapter/version supplied the observation. Source metadata refresh can update catalog data without changing executable application code; adapter executable behavior still ships through reviewed application releases. Preserve raw source fields needed for forward compatibility without treating unknown fields as new permissions.

Use typed identifiers and explicit mappings for games, sets, systems, files, environments, projects, and source documents. Names alone cannot merge games, parallel releases, translations, or sets. Versioned imports create separate identities where trust cannot be inherited. See [INTEGRATIONS.md](../INTEGRATIONS.md).

## Security and privacy by design

Use Tauri capabilities narrowly. Native IPC accepts domain commands, not arbitrary shell strings. Network credentials belong in the native layer and protected OS storage; the frontend receives display identity and sanitized status only. No telemetry or mandatory cloud service. Logs and diagnostic exports exclude credentials and default to avoiding full paths/account identifiers; explicit local UI can still show the user's own selected path.

The optional native companion is an extension of the local trust boundary, not a reason to expose unrestricted localhost APIs. Its historical pairing/origin/expiry rules are preserved in [the companion reference](../research/prototype/native-companion/README.md). Browser preview mode must never probe a local service automatically.

## Platform and release shape

Desktop and Android share domain concepts and portable authoring. OS adapters advertise actual capabilities, so unsupported actions remain explainable without forking the entire product. Physical platform qualification, packaging, and exact emulator integration are separate from cross-compilation or responsive layout. The platform strategy is in [ADR 0004](decisions/0004-platform-delivery.md).
