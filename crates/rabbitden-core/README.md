# RAbbitDen core

The framework-independent core currently implements a read-only filesystem inventory persisted in SQLite. Both the native shell and `raden` use this crate. It makes no network request, modifies no scanned source file, and does not identify games or establish RetroAchievements compatibility.

## Public API

```rust,ignore
let library = rabbitden_core::LibraryLocation::Channel(rabbitden_core::Channel::Stable)
    .open()
    .await?;
let before = library.snapshot().await?;
let report = library.scan("/path/to/games").await?;
let after = library.snapshot().await?;
let capabilities = rabbitden_core::capabilities();
```

`Library` is cloneable. Clones share the SQLx pool. One operating-system lock coordinates scan workers across processes in a workspace. Each channel has separate data, configuration, and cache paths under its application identifier. A caller can choose another database path explicitly. `database_path()` returns the canonical path of the opened database.

`snapshot()` returns one consistent SQLite read transaction: roots, indexed entries, and the latest committed scan report. JSON models use camelCase; enums use snake_case. The TypeScript contract is generated from the Rust models, rather than maintained independently:

```sh
cargo run --locked -p rabbitden-core --features bindings --example export_contracts
cargo run --locked -p rabbitden-core --features bindings --example export_contracts -- --check
```

The second command verifies the checked-in contract without modifying it. Core export enables Specta's type derivation only; command/function introspection is scoped to the desktop registry.

`library_page(request)` reads an indexed page of at most 200 entries. Use its cursor to continue with the same root and availability filters. Return to the first page after a new scan publishes.

## Scanning semantics

- Canonicalize the selected root and require an existing directory. An explicitly selected root symlink resolves to its target; subsequent traversal does not follow root or descendant symlinks.
- Include every regular file, regardless of extension. A suffix is stored as a hint only; it is not a console, format, or achievement-support determination. Directories, symlinks, and special files are not indexed as files.
- Exclude the library's SQLite database, its journal files, and the workspace lock files when they are under the selected root.
- Read files in a blocking worker, using a fixed-size buffer rather than loading a complete game into memory. SHA-256 is a local whole-file fingerprint and is never sent to RetroAchievements or represented as its identification hash.
- Rehash every file on every scan. An unchanged result means the digest matched an already-present entry, rather than merely matching the file's size and modification time.
- Detect changes in observed length and modification time during reading. Retain the original open handle and compare it with the current path reopened through the same no-follow checks using `same-file`. Report a replaced or changing file as an issue, not a successful fingerprint.
- Reject paths that cannot be represented faithfully as UTF-8. Issue display uses lossy text only for the error message; no lossy path becomes an inventory identity.
- A file size above the JSON contract's exact integer range is an explicit issue. This is a numeric-transport representation boundary, not an arbitrary ROM-size cap.

SQLite allocates a permanent identifier when a workspace first records a root or file entry. A root's canonical path and an entry's relative path locate the record during a scan. The identifiers stay the same across rescans and content changes. Identical files at two paths remain separate entries. Overlapping roots keep separate membership.

`rebind_root(id, replacement)` scans a replacement folder for an existing root. The operation keeps the root and entry identifiers and updates their locations in one transaction. If another root uses the replacement or its scan has issues, the previous root and its inventory stay in place.

## Persistence and failure handling

SQLx migrations define roots, entries, scan history, attempts, and staging. SQLite foreign keys and WAL are enabled. The core serializes migration discovery and application across processes. Unknown newer versions and invalid databases fail to open and retain their existing files.

The worker sends file observations through a bounded queue. SQLite stores up to 128 observations per staging transaction without changing the visible inventory. Publication updates the root, entries, missing statuses, scan report, and job state together. It clears the staged rows in the same transaction. WAL readers can keep reading the previous committed snapshot. The 30-second busy timeout applies to database contention.

`scan_jobs()` reports recent attempts and recovers an abandoned worker. `cancel_scan(id)` requests cancellation before publication. `retry_scan(id)` starts a new attempt from the beginning of the saved folder. Cancellation and restart recovery discard staged observations and preserve the last published inventory.

An entry absent from a **complete** traversal is marked missing and retained. Missing entries that reappear reuse their original identity and first-seen timestamp. A partial traversal commits successfully read files and its issues, but does not mark unseen earlier entries missing. The latest scan report's `complete` field and issues must remain visible alongside earlier file observations; an old presence record is not proof that the file still exists now.

## Current boundaries

Snapshots and scan issue reports still return complete arrays. [Issue #9](https://github.com/boburning/rabbitden/issues/9) tracks resumable traversal, desktop adoption of indexed pages, native progress events, and watcher-driven updates. Directory traversal memory and publication time still need broader scale qualification.

Symlink skipping and opened-handle comparisons protect ordinary traversal. `same-file` uses platform file identity, including Windows volume and file IDs. Ancestor replacement races and some filesystems remain outside those guarantees. Any later patch or emulator launch must revalidate the selected source.

Android storage-provider URIs and persisted SAF grants require a platform adapter; they are not interchangeable with this desktop path API. No Android runtime support is claimed by this slice.

Every entry's compatibility remains `not_checked`. RA hashing/matching, account synchronization, emulator launch, patching, Creator Studio runtime integration, and RAOfflineProxy are reported as unavailable until their adapters exist.
