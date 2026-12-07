# RAbbitDen

A local-first RetroAchievements launcher and creator toolkit. The native app and **RADen** CLI share a Rust core. Run the CLI with **`raden`**.

RAbbitDen is in early development. The [published prototype](https://retroachievements-hub-concept.boburning.chatgpt.site/#home) shows the intended design and workflows. The [version 30 alignment record](docs/PROTOTYPE-ALIGNMENT.md) connects its current scope and remaining design gaps to implementation issues. The sections below describe the actual implementation; prototype behavior does not establish native functionality.

## Development and backlog

Development takes place in [boburning/rabbitden](https://github.com/boburning/rabbitden). [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) hold the live backlog, priorities, dependencies, and delivery evidence. The workflow is **Backlog → Ready → In progress → Review → Verification → Done**. Work is grouped by reusable capabilities and complete player/creator outcomes, with the existing 93 scope IDs retained for coverage.

The [scope-to-issue map](docs/SCOPE-ISSUES.json) links all 93 retained requirements to their delivery owners. The [F1 acceptance gate](https://github.com/boburning/rabbitden/issues/37) remains open.

Repository documents hold the durable decisions and contracts. The roadmap describes milestone acceptance; dated verification records describe what actually ran. New work and current status belong in GitHub, rather than a second Markdown task list. See [CONTRIBUTING.md](CONTRIBUTING.md) to begin and [SECURITY.md](SECURITY.md) for sensitive reports.

## Start here

- [Documentation index](docs/README.md): the maintained project map.
- [Domain glossary](GLOSSARY.md): official RetroAchievements terms and RAbbitDen's shared vocabulary.
- [Decision register](docs/DECISIONS.md): confirmed choices, implementation baseline, and unresolved decisions.
- [Dependency and scaling register](docs/DEPENDENCIES.md): selected tools, actual adoption, and required gates before larger workloads.
- [Planning adherence](docs/PLANNING-ADHERENCE.md): the authoritative earlier decisions, corrected omissions, and remaining original acceptance criteria.
- [Implementation status](docs/IMPLEMENTATION-STATUS.md): delivered behavior, verification, limitations, and next steps.
- [Product scope](docs/PRODUCT-SCOPE.md) and [roadmap](docs/ROADMAP.md): the complete feature direction, including Creator Studio, compatibility, patches, emulator setup, offline travel, guides, and collections.
- [Architecture](docs/architecture/README.md) and [development guide](docs/DEVELOPMENT.md): boundaries, commands, contracts, and contributor workflow.
- [Frontend guidance](docs/FRONTEND-GUIDANCE.md): Modern Web Guidance, compatibility policy, semantic controls, and the shared component owners.
- [Writing guidance](docs/WRITING-GUIDANCE.md): clear interface text, CLI help, and documentation using STE80 Humanizer.
- [Source provenance](docs/SOURCE-PROVENANCE.md): how the reviewed foundation and accepted planning requirements became this public source snapshot.

## F0: the preparatory implementation slice

The local inventory is a preparatory slice, **not completion of the original production foundation**. The original F1 milestone still includes a real system index, automatic patch discovery, an emulator integration, changed-upstream reprocessing, the complete player workflow, and early native platform checks. Its acceptance criteria remain visible in the planning audit and roadmap.

The shared core scans a selected directory without modifying its source files, computes streaming SHA-256 fingerprints, and stores inventory/history in SQLite. The desktop frontend and CLI read the same data model. Scans preserve missing-file history, report unreadable entries, and avoid following descendant symbolic links.

**A file fingerprint is not a RetroAchievements compatibility result.** Scanning records a SHA-256 fingerprint. A separate check can identify a selected NES/iNES copy using rcheevos and imported RetroAchievements captures. File details distinguishes a match in the captured supported-hash listing from an owning game found in the imported index. Those results do not establish supported achievement sets, emulator readiness, or award eligibility. File extensions and names do not establish identity. See the [selected-copy implementation](crates/rabbitden-core/src/store/ra_identity.rs) for its current scope.

The app includes a useful empty state, folder selection in the native shell, saved library search/filter/detail, and explicit unavailable-capability states. The browser frontend offers an explicitly selected sample mode for interface review; it has no native filesystem access and does not persist sample files into the real inventory.

## Run the CLI

Install the pinned Rust toolchain through [rustup](https://rustup.rs), then run from this repository:

```sh
cargo run -p raden-cli --bin raden -- --help
cargo run -p raden-cli --bin raden -- scan /path/to/games
cargo run -p raden-cli --bin raden -- scan-jobs --json
cargo run -p raden-cli --bin raden -- library --json
cargo run -p raden-cli --bin raden -- library-page --availability present --json
cargo run -p raden-cli --bin raden -- doctor --json
```

`--data-dir /path/to/local-data` selects an isolated database location. Without it, the app and CLI use the core's platform-specific local data directory. The full-name `rabbitden` binary calls the same command implementation.

While a scan runs, open another terminal and run `raden scan-jobs` for the same workspace. Copy the job ID to `raden cancel-scan <job-id>` to request cancellation. Read the job list again to see the outcome. Pass the returned cursor with `--cursor` to read older attempts. If a scan ends without saving its results, `raden retry-scan <job-id>` starts a new attempt from the beginning of the saved folder. The previous inventory stays available until a scan commits its results.

Use `raden library-overview --json` for folder and file counts without file details. Use `raden library-page --json` to read one page. Add `--query <fragment>` to find files by filename or relative path. Pass the returned `nextCursor` as `--cursor` to read the next page with the same filters. If a scan publishes between page requests, start again at the first page.

Use `raden refresh-root <root-id>` to rescan a saved folder. Find the ID in `raden library-overview --json`. If the folder moves, use `raden rebind <root-id> <new-path>` to scan the replacement under the same ID.

Use `raden reconcile --json` to recheck saved desktop folders one at a time even when no filesystem event was received. A saved folder that the OS reports as absent or unreadable keeps its last inventory while other folders are checked. The command reports how many folders were fully checked, partially checked, or failed, and returns exit code 3 if any folder was partial or failed. If an unmounted device leaves a readable empty directory at the same path, an ordinary refresh can record its entries as missing.

Use `raden backup-workspace /path/to/new-backup.sqlite3` to save a private copy of the workspace inventory and scan history. Choose an unused filename in an existing folder. Use `raden inspect-backup /path/to/new-backup.sqlite3 --json` to verify the file and read its format and inventory counts. This local backup contains the workspace's saved source paths.

To recover to a separate directory, first run `raden preview-restore <backup> <existing-directory>`. If the preview is ready, pass its fingerprint to `raden restore-workspace <backup> <existing-directory> --fingerprint <fingerprint>`. Open the result with `raden --data-dir <existing-directory> library`.

Use `raden diagnostics --include runtime,inventory,scan-jobs` to preview a redacted support report. Repeat the command with `--output <new-file> --fingerprint <fingerprint>` to save the reviewed report locally.

```sh
cargo build --locked -p raden-cli --release
```

No RA credential, remote service, emulator, ROM download, or game artwork is required to use this inventory slice.

## Run the interface

Install the [Vite+ CLI](https://viteplus.dev/guide#install-vp-globally) and open a new terminal. Vite+ manages the Node version in `.node-version` and the exact pnpm version in the root `packageManager` declaration. The root manifest defines the supported engine range; the committed pnpm lockfile defines the dependency graph.

```sh
vp install --frozen-lockfile
vp run dev
```

This starts the browser view for development. To run the native desktop application, install the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS, then run:

```sh
vp run desktop:dev
```

The native desktop shell and browser preview have deliberately different capabilities. Android storage/intents/workers are part of the accepted architecture, with implementation and device qualification still ahead.

## Verify changes

```sh
vp install --frozen-lockfile
vp -C tooling/native-smoke install --frozen-lockfile --ignore-scripts
vp run db:provision
vp run check
```

`vp run check` runs the repository's portable task graph: strict Node-tooling checks and behavior tests, Rust formatting, SQLx schema/offline-metadata consistency, meaningful core/CLI tests, Clippy, generated domain contracts, frontend formatting/type-aware lint/types, application-contract tests, unused-code checks, architecture boundaries, a production build, and maintained documentation links. Bare `vp check` runs Vite+'s format/lint/type checks; it does not run the portable task graph.

The separate native-smoke install supplies types for its script and keeps lifecycle scripts disabled. Ordinary frontend setup does not install it. Type checking does not launch a native window or require GUI prerequisites. Run `db:provision` once after cloning and again when the reviewed SQLx tool record changes. Storybook browser tests, dependency policy, native builds, and device sessions have separate commands and evidence in the [development guide](docs/DEVELOPMENT.md) and current status. Core/CLI checks do not require desktop WebKitGTK dependencies.

## Repository boundaries

```text
apps/desktop/             React/TypeScript UI and thin Tauri shell
crates/rabbitden-core/    Domain behavior, scanning, persistence, contracts
crates/raden-cli/         RADen command interface; no duplicate domain logic
packages/contracts/      Generated TypeScript view of Rust contracts
docs/                    Decisions, architecture, roadmap, research, evidence
scripts/                 Repeatable local verification
```

`AGENTS.md` provides concise instructions for coding agents. Human contributors and agents use the same code, contracts, and verification commands. There is no AI assistant or model dependency inside the application.

## Project constraints

- Local first; no required RAbbitDen account, hosted backend, telemetry, or paid services.
- Preserve original games and saves; later patch workflows prepare separate verified copies.
- Keep requested/observed play mode and pending/server-confirmed progress separate.
- Derive integration behavior from sourced metadata and capability evidence; keep uncertainty visible.
- Retain macOS, Linux, Windows, and Android in the roadmap without claiming untested support.

## License

Copyright (C) 2026 RAbbitDen contributors.

Except where a file states otherwise, RAbbitDen is licensed under the **GNU General Public License, version 3 or (at your option) any later version** (`GPL-3.0-or-later`). See [LICENSE](LICENSE). The project owner explicitly approved this grant on **2026-12-02**; [ADR 0006](docs/architecture/decisions/0006-project-license.md) records the decision. Existing third-party code and assets retain their own license notices and provenance.

Package publication and release bundling remain disabled pending release qualification. This bootstrap has not produced a public release, signed installer, or paid infrastructure.
