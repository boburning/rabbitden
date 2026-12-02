# RADen CLI

The shell command is lowercase `raden`; `rabbitden` is the full-name binary. Both call the same implementation and core. No `rden` or `rad` executable is installed.

## Commands

```sh
cargo run -p raden-cli --bin raden -- scan /path/to/games
cargo run -p raden-cli --bin raden -- library --json
cargo run -p raden-cli --bin raden -- doctor --json
```

`scan` fingerprints regular files and persists the results. `library` reads the saved snapshot. `doctor` reports the database location and implemented capabilities without creating a data directory or database. Doctor does not prove that a native platform build works, that an emulator is installed, or that an existing database is healthy.

`--data-dir /path/to/state` overrides the directory that contains `library.sqlite3`. The option and `--json` are global and can appear before or after the subcommand. The default is the shared core's platform application-data path, so CLI and desktop use the same local library.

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
