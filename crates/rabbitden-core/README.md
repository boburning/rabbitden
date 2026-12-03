# RAbbitDen core

The framework-independent core currently implements a read-only filesystem inventory persisted in SQLite. Both the native shell and `raden` use this crate. It makes no network request, modifies no scanned source file, and does not identify games or establish RetroAchievements compatibility.

## Public API

```rust,ignore
let library = rabbitden_core::LibraryLocation::Channel(rabbitden_core::Channel::Stable)
    .open()
    .await?;
let before = library.library_overview().await?;
let report = library.scan("/path/to/games").await?;
let after = library.library_overview().await?;
let issues = library.scan_issues(rabbitden_core::ScanIssuePageRequest {
    job_id: report.job_id.clone(),
    page_size: 50,
    cursor: None,
}).await?;
let capabilities = rabbitden_core::capabilities();
```

`Library` is cloneable. Clones share the SQLx pool. One operating-system lock coordinates scan workers across processes in a workspace. Each channel has separate data, configuration, and cache paths under its application identifier. A caller can choose another database path explicitly. `database_path()` returns the canonical path of the opened database.

`library_overview()` reads roots, counts, revision, and the latest committed scan summary in one SQLite read transaction. `snapshot()` remains an explicit full inventory export for the CLI and tests; normal browsing uses overview and indexed pages. JSON models use camelCase; enums use snake_case. The TypeScript contract is generated from the Rust models, rather than maintained independently:

```sh
cargo run --locked -p rabbitden-core --features bindings --example export_contracts
cargo run --locked -p rabbitden-core --features bindings --example export_contracts -- --check
```

The second command verifies the checked-in contract without modifying it. Core export enables Specta's type derivation only; command/function introspection is scoped to the desktop registry.

`library_page(request)` reads an indexed page of at most 200 entries. Use its cursor to continue with the same root, availability, and search filters. Return to the first page after a new scan publishes.

`ScanReport` contains a `jobId`, exact `issueCount`, and scan counts, without an embedded diagnostic array. `scan_issues(request)` reads 1–200 persisted details per page for that job, including failed, cancelled, and interrupted attempts. The window bounds database work and response size; it never truncates stored evidence. Details have a typed `ScanIssueCode` and stable observation order. The opaque cursor is validated against its job and persisted sequence, so identical display paths remain separate observations. A running job can append details; refresh its first page to reconcile later evidence.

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

SQLx migrations define roots, entries, scan history, attempts, diagnostics, and staging. SQLite foreign keys and WAL are enabled. The core serializes migration discovery and application across processes. Existing JSON diagnostic arrays migrate into rows without resetting the workspace or removing scan history. Reports from before durable jobs receive completed attempts derived from their recorded totals. Unknown newer versions and invalid databases fail to open and retain their existing files.

The private scan operation owns the worker, staging, and publication; `Library` remains the public facade. The worker sends successful files and diagnostic observations through a queue of at most 128 observations. SQLite stores up to 128 observations per staging transaction without changing the visible inventory. The worker retains counts instead of an array of errors. Publication updates the root, entries, missing statuses, small scan report, and job state together. It clears the successful staged rows in the same transaction. WAL readers can keep reading the previous committed inventory. The 30-second busy timeout applies to database contention.

`scan_job_page()` reads saved attempts in pages. `scan_activity()` reads the latest attempt and publication, and recovers an abandoned worker. `cancel_scan(id)` requests cancellation before publication. `retry_scan(id)` starts a new attempt from the beginning of the saved folder. Cancellation and restart recovery discard successful staged files and preserve the last published inventory and committed diagnostic rows. An orderly cancellation also drains already observed diagnostics from the bounded queue before recording its terminal state. An abrupt process stop can preserve only the batches that committed before it stopped.

If recording a failed scan also fails, `Error::ScanFailureRecording` retains both typed errors. Its `code()` identifies the original operation failure and its display includes the recording failure, so storage trouble cannot replace the cause of the failed operation.

An entry absent from a **complete** traversal is marked missing and retained. Missing entries that reappear reuse their original identity and first-seen timestamp. A partial traversal publishes successfully read files and a report referencing its persisted issues, but does not mark unseen earlier entries missing. The latest scan report's `complete` field, issue count, and detail access must remain visible alongside earlier file observations; an old presence record is not proof that the file still exists now. `failedFiles` retains its existing diagnostic-count semantics, including directory and traversal issues; `issueCount` is the explicit total of those observations.

## Current boundaries

Explicit snapshots still return complete inventory arrays. [Issue #9](https://github.com/boburning/rabbitden/issues/9) tracks the remaining scalable-job work, including resumable traversal and watcher-driven updates. Directory traversal memory, publication time, and representative large-library performance still need broader qualification; bounded diagnostic transport alone does not establish a large-library performance claim.

Symlink skipping and opened-handle comparisons protect ordinary traversal. `same-file` uses platform file identity, including Windows volume and file IDs. Ancestor replacement races and some filesystems remain outside those guarantees. Any later patch or emulator launch must revalidate the selected source.

Android storage-provider URIs and persisted SAF grants require a platform adapter; they are not interchangeable with this desktop path API. No Android runtime support is claimed by this slice.

Every entry's compatibility remains `not_checked`. RA hashing/matching, account synchronization, emulator launch, patching, Creator Studio runtime integration, and RAOfflineProxy are reported as unavailable until their adapters exist.
