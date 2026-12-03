# First-slice implementation map

This map points to the current code owners rather than duplicating their implementation. Verification and remaining work are in [IMPLEMENTATION-STATUS.md](../IMPLEMENTATION-STATUS.md).

| Concern | Source of truth |
| --- | --- |
| Shared Rust API and capability availability | [`crates/rabbitden-core/src/lib.rs`](../../crates/rabbitden-core/src/lib.rs) |
| Domain models, JSON casing, TypeScript derivation | [`model.rs`](../../crates/rabbitden-core/src/model.rs) |
| Read-only traversal/fingerprinting and scan issues | [`scanner.rs`](../../crates/rabbitden-core/src/scanner.rs) |
| SQLite connection, migrations, snapshots and scan commit | [`store.rs`](../../crates/rabbitden-core/src/store.rs) |
| Initial persisted schema | [`0001_local_inventory.sql`](../../crates/rabbitden-core/migrations/0001_local_inventory.sql) |
| Checked SQLx queries and offline schema workflow | [`store.rs`](../../crates/rabbitden-core/src/store.rs), [`scripts/sqlx.ts`](../../scripts/sqlx.ts), [tool provisioning](../../tooling/sqlx-cli/provisioning.json) |
| Domain errors | [`error.rs`](../../crates/rabbitden-core/src/error.rs) |
| Exact scanner guarantees and limits | [core README](../../crates/rabbitden-core/README.md) |
| `raden`/`rabbitden` parsing, JSON/text and exit codes | [`crates/raden-cli/src/lib.rs`](../../crates/raden-cli/src/lib.rs) and [CLI README](../../crates/raden-cli/README.md) |
| Native IPC and managed shared-core state | [`apps/desktop/src-tauri/src/lib.rs`](../../apps/desktop/src-tauri/src/lib.rs) |
| Native capability grants | [`capabilities/default.json`](../../apps/desktop/src-tauri/capabilities/default.json) |
| Generated frontend domain contract | [`packages/contracts/src/index.ts`](../../packages/contracts/src/index.ts) |
| Generated native command bindings | [`packages/contracts/src/native.ts`](../../packages/contracts/src/native.ts) |
| Contract generation/drift check | [`export_contracts.rs`](../../crates/rabbitden-core/examples/export_contracts.rs) |
| Native command binding generation/drift check | [`export_bindings.rs`](../../apps/desktop/src-tauri/examples/export_bindings.rs), using the native shell's command registry |
| Focused core/CLI workflows | [core tests](../../crates/rabbitden-core/tests/library_workflow.rs), [CLI tests](../../crates/raden-cli/tests/command_workflow.rs) |
| Native registry, argument/error, and retry workflows | [MockRuntime IPC tests](../../apps/desktop/src-tauri/src/tests.rs) |
| Frontend client/environment/error boundary | [`application-client.ts`](../../apps/desktop/src/lib/application-client.ts), [`native.ts`](../../apps/desktop/src/lib/native.ts), [`errors.ts`](../../apps/desktop/src/lib/errors.ts) |
| Query keys, reads, mutations, and invalidation | [`library-queries.ts`](../../apps/desktop/src/lib/library-queries.ts) |
| File-based routes and search validation | [`router.tsx`](../../apps/desktop/src/router.tsx), [library route](../../apps/desktop/src/routes/library.tsx), [`library-search.ts`](../../apps/desktop/src/lib/library-search.ts), [generated route tree](../../apps/desktop/src/routeTree.gen.ts) |
| Repository-owned shadcn/Base UI controls | [component provenance](../../apps/desktop/src/components/ui/provenance.json), [Sheet](../../apps/desktop/src/components/ui/sheet.tsx) |
| Typed fixture-client screen scenarios | [scenario definitions](../../apps/desktop/src/scenarios/library-scenarios.ts), [Library stories](../../apps/desktop/src/scenarios/Library.stories.tsx) |

## Public path

`Library::open(path).await` owns the SQLite connection and migrations. The desktop uses `library_overview` for counts, `library_page` for file entries, and `library_report` for the report associated with its displayed revision. RADen shares these queries where applicable and retains `snapshot().await` for an explicit full read. `scan(path).await` inventories a selected root and persists a report. Both CLI and native shell use `LibraryLocation::Channel(channel).open().await` to resolve and check default paths before opening the workspace.

The native commands include `get_library_overview`, `get_library_page`, `get_library_report`, `scan_library` (frontend argument `rootPath`), `get_scan_jobs`, `cancel_scan`, `retry_scan`, and `get_capabilities`. Their values serialize with camelCase fields and snake_case enums. Capability flags describe implemented features. Runtime session observations need the richer records described in the architecture.

Shared TypeScript types are generated from Rust models through **Specta**, replacing the initial `ts-rs` bootstrap divergence. The optional `bindings` feature keeps Specta out of normal core/CLI dependency graphs. The native shell's `command_builder` registers the same commands and progress event for Tauri dispatch and **tauri-specta** binding generation. Commands expose typed result objects. The central frontend client turns expected tagged errors into `ApplicationError` and distinguishes transport errors. The standalone core exporter can run without a desktop shell. The native exporter has a separate compilation gate. The workspace manifest and lockfile pin the compatible versions.

Run `npm run contracts:generate` to update domain declarations, and use the exporter's `--check` mode to detect drift. `npm run contracts:native` and `npm run check:native-contracts` generate/check native command bindings from the real registry. The current [verification record](../verification/2026-12-02-bootstrap.json) states which exporters actually ran. JSON sizes/counts use the documented exact-number boundary rather than silently losing integer precision. Do not hand-edit generated declarations or create a UI-specific replacement model.

## What scanning establishes

It establishes a filesystem observation and local whole-file fingerprint. It does not classify a game system, match an RA game, validate a patch, or authorize launch/earning. Every initial compatibility value is `not_checked`. Rehashing confirms unchanged content rather than trusting only timestamps. A complete scan can retain absent earlier entries as missing; partial scans retain explicit issues and do not mark unseen entries missing. Read the core README for concurrent scan, memory, path, and symlink limitations before relying on this for future write operations.

## What is still absent

Live metadata/authentication, rcheevos integration, emulator launch/configuration, patch/save operations, source providers, runtime observation, proxy control, creator runtime/tooling, and Android storage integration remain future tracks. The current source layout makes those boundaries possible; it is not evidence that they have been implemented.
