# RADen CLI

The shell command is lowercase `raden`; `rabbitden` is the full-name binary. Both call the same implementation and core. No `rden` or `rad` executable is installed.

## Commands

```sh
cargo run -p raden-cli --bin raden -- scan /path/to/games
cargo run -p raden-cli --bin raden -- library --json
cargo run -p raden-cli --bin raden -- doctor --json
```

`scan` fingerprints regular files and persists the results. `library` reads the saved snapshot. `doctor` reports the database location and implemented capabilities without creating a data directory or database. Doctor does not prove that a native platform build works, that an emulator is installed, or that an existing database is healthy.

`--channel stable` and `--channel preview` select the same local libraries as their desktop builds. RADen defaults to stable. Run `raden --channel preview doctor --json` to see the preview data, configuration, and cache paths.

The default paths reject directory or file links that redirect channel storage. If you need to inspect a specific workspace, use its explicit path.

If a workspace uses a custom path, pass `--data-dir /path/to/state` to select the directory with `library.sqlite3`. Choose either `--data-dir` or `--channel`. These options and `--json` can appear before or after the subcommand.

The former bootstrap directory is `rabbitden` under the operating system's local application-data directory. The new channel defaults leave it in place. Use `--data-dir` with that directory to inspect its inventory. Workspace adoption and transfer are tracked in [#10](https://github.com/boburning/rabbitden/issues/10).

## Move a library folder

If a registered folder moves, run `raden library --json` and find its root ID in `roots`. Pass that ID and the replacement folder to `rebind`.

```sh
raden rebind <root-id> /path/to/moved/games --json
```

RADen scans the replacement and keeps the root ID and the IDs of its existing file entries. A missing file keeps its history. If another root uses the replacement, the directory changes during the operation, or the scan cannot finish, RADen keeps the previous binding.

## Output and exit codes

| Code | Meaning |
| --- | --- |
| `0` | Command completed; a scan traversal was complete. |
| `1` | An application error prevented completion, such as an invalid root or database error. |
| `2` | Command-line usage was invalid, as reported by Clap. |
| `3` | A scan committed partial results and explicit issues. Unseen earlier entries were not marked missing. |

Successful `--json` commands emit one JSON value to stdout. Application errors also emit one JSON value there, shaped as `{"error":{"code":"...","message":"..."}}`, with a failing exit code. Clap usage errors remain ordinary CLI diagnostics on stderr. Human-readable scan issues are written to stderr; normal human output goes to stdout.

Results contain local filesystem paths because they are the user's requested inventory. They are not automatically uploaded, logged to a service, or suitable as a redacted support bundle. No network access, credentials, or account is needed.

SHA-256 fingerprints are local inventory metadata. No command currently validates RA support, logs in, installs/launches an emulator, patches files, edits achievement sets, or submits awards.
