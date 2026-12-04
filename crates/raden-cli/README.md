# RADen CLI

The shell command is lowercase `raden`; `rabbitden` is the full-name binary. Both call the same implementation and core. No `rden` or `rad` executable is installed.

## Commands

```sh
cargo run -p raden-cli --bin raden -- scan /path/to/games
cargo run -p raden-cli --bin raden -- library-overview --json
cargo run -p raden-cli --bin raden -- library-page --page-size 50 --json
cargo run -p raden-cli --bin raden -- doctor --json
```

`scan` fingerprints regular files and persists the results. `library-overview` reads revisioned counts, folders and the last scan summary; `library-page` reads 1–200 indexed entries with optional root, availability and literal text filters. Its `nextCursor` continues the same scope and revision. A `library_changed` error means a new publication requires restarting at the first page. `library` remains an explicit full inventory export. `doctor` reports the database location and implemented capabilities without creating a data directory or database. Doctor does not prove that a native platform build works, that an emulator is installed, or that an existing database is healthy.

`--channel stable` and `--channel preview` select the same local libraries as their desktop builds. RADen defaults to stable. Run `raden --channel preview doctor --json` to see the preview data, configuration, and cache paths.

The default paths reject directory or file links that redirect channel storage. If you need to inspect a specific workspace, use its explicit path.

If a workspace uses a custom path, pass `--data-dir /path/to/state` to select the directory with `library.sqlite3`. Choose either `--data-dir` or `--channel`. These options and `--json` can appear before or after the subcommand.

The former bootstrap directory is `rabbitden` under the operating system's local application-data directory. The new channel defaults leave it in place. Use `--data-dir` with that directory to inspect its inventory. Workspace adoption and transfer are tracked in [#10](https://github.com/boburning/rabbitden/issues/10).

## Move a library folder

Use `raden refresh-root <root-id>` to rescan a registered folder at its saved location. The command stops if that path points elsewhere.

If a registered folder moves, run `raden library-overview --json` and find its ID in the corresponding `roots` item's `root.id`. Pass that ID and the replacement folder to `rebind`.

```sh
raden rebind <root-id> /path/to/moved/games --json
```

RADen scans the replacement and keeps the root ID and the IDs of its existing file entries. A missing file keeps its history. If another root uses the replacement, the directory changes during the operation, or the scan cannot finish, RADen keeps the previous binding.

## Replace an occupied workspace

An occupied workspace can be replaced after saving its current backup and reviewing the changes with `preview-replace`. Keep both backups to [review and undo the latest replacement](../../docs/DEVELOPMENT.md#undo-the-latest-occupied-replacement). See [the replacement commands and verification rules](../../docs/DEVELOPMENT.md#review-and-replace-an-occupied-workspace-with-raden).

## Scan attempts and saved diagnostics

`raden scan-jobs --json` reads one page of attempts, with 50 per page by default. Pass `nextCursor` to `--cursor` to read older attempts. The first page recovers an abandoned worker after it acquires the workspace lock. `cancel-scan <job-id>` requests cancellation before publication. `retry-scan <job-id>` creates a linked new attempt from the saved folder's beginning. Cancelled or interrupted work leaves the last published inventory intact.

If a rebind changed the location since a refresh attempt, start a new refresh with the registered root ID.

Scan reports contain `jobId`, `issueCount` and file counts, without an embedded issue array. Read retained details explicitly:

```sh
raden scan-issues <job-id> --page-size 50 --json
raden scan-issues <job-id> --page-size 50 --cursor '<nextCursor>' --json
```

The page size is 1–200. Details remain in observation order with typed codes; a cursor belongs to one attempt. Committed diagnostics survive failure, cancellation and process interruption. The command can also inspect a running job; re-read its first page to see later evidence. Use the same `--channel` or `--data-dir` as the original scan.

## Output and exit codes

| Code | Meaning                                                                                               |
| ---- | ----------------------------------------------------------------------------------------------------- |
| `0`  | Command completed; a scan traversal was complete.                                                     |
| `1`  | An application error prevented completion, such as an invalid root or database error.                 |
| `2`  | Command-line usage was invalid, as reported by Clap.                                                  |
| `3`  | A scan committed partial results and explicit issues. Unseen earlier entries were not marked missing. |

Successful `--json` commands emit one JSON value to stdout. Application errors also emit one JSON value there, shaped as `{"error":{"code":"...","message":"...","recordingCode":null}}`, with a failing exit code. If recording a failed scan also fails, `code` still identifies the original failure, `recordingCode` identifies the secondary failure, and the message contains both. Clap usage errors remain ordinary CLI diagnostics on stderr. Human-readable scan summaries point to saved diagnostics when present; `scan-issues` writes the requested details to stdout. Partial-scan notices and application errors use stderr.

Results contain local filesystem paths because they are the user's requested inventory. They are not automatically uploaded, logged to a service, or suitable as a redacted support bundle. No network access, credentials, or account is needed.

SHA-256 fingerprints are local inventory metadata. No command currently validates RA support, logs in, installs/launches an emulator, patches files, edits achievement sets, or submits awards.
