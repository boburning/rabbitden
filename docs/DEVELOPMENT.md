# Development guide

Start with [AGENTS.md](../AGENTS.md), the [decision register](DECISIONS.md), and [implementation status](IMPLEMENTATION-STATUS.md). The production code lives in this repository; the old Site is reference material. Current command is **`raden`**, branded **RADen**. No `rden` alias is promised.

## Toolchain

Use the Rust version in `rust-toolchain.toml`, the Node version in `.node-version`, and the exact pnpm version in the root `packageManager` declaration. The root manifest defines the supported Node engine range; not every intervening Node release is supported. Vite+ manages the Node and pnpm selection. The local `vite-plus` declarations and committed lockfiles own the frontend toolchain versions. Upgrade the pins, lockfiles and relevant compatibility checks together.

Install Rust through the official [rustup workflow](https://rustup.rs/) and the global CLI through [Vite+'s installation guide](https://viteplus.dev/guide#install-vp-globally), then open a new terminal. `cargo` installs the pinned Rust toolchain when needed. Vite+'s global CLI manages the runtime and package manager; project commands use the repository's installed Vite+ toolchain. Desktop development additionally needs the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for the host OS. Core and CLI commands are usable without desktop GUI system libraries.

The [dependency register](DEPENDENCIES.md) and [planning adherence audit](PLANNING-ADHERENCE.md) preserve the selected stack and original timing, including Vite+, Specta result contracts, offline-capable Query, file-based Router, shadcn/Base UI, SQLx offline checks, and early Storybook/native automation. The earlier plain-Vite tooling exception was a mistaken interpretation and is withdrawn. Use compatible published versions in the manifests/lockfiles; a documentation example is not evidence that its version is available in the registry.

Vite+ selects the pinned package manager before installation; `pmOnFail: ignore` leaves that selection with Vite+. Dependency installation does not install agent skills (`skills.dirs: []`). The reviewed esbuild install script is allowed explicitly; new dependency build scripts require review.

## Commands

Run from the repository root unless noted:

```sh
vp install --frozen-lockfile
vp -C tooling/native-smoke install --frozen-lockfile --ignore-scripts
vp run db:provision
vp run dev
vp run check:format
vp run check:frontend
vp run test:frontend
vp run typecheck
vp run build
vp run check
vp run desktop:dev
vp run desktop:build
```

`dev` serves a browser preview. It cannot access native folders through Tauri and must identify its samples explicitly. `desktop:dev` starts the native shell after the host prerequisites are available. `check:frontend` uses Vite+ formatting, type-aware lint, and type checks; `test:frontend` covers application contracts. `check` also checks SQLx schema/offline metadata: run `db:provision` once after cloning and again when the reviewed tool record changes. The portable task graph is configured in [vite.config.ts](../vite.config.ts); actual successful executions belong in the implementing PR and dated evidence. Use focused local commands for development feedback. A complete local aggregate is available when useful; it is not a required duplicate of the hosted merge checks.

### Vite+ workspace workflow

Use `vp run <name>` for the repository's named tasks. Vite Task follows their declared dependencies. Bare `vp check` invokes Vite+'s formatter, linter and type checker; `vp run check` runs the full portable graph, including Rust, contracts, tests and the app build. The [Vite+ run guide](https://viteplus.dev/guide/run) explains this distinction and argument forwarding.

The root pnpm workspace contains `apps/desktop` and `packages/contracts`. The desktop declares contracts with `workspace:*`, so the dependency must resolve to this checkout. Use `vp install --frozen-lockfile` for verification. Change dependencies through Vite+'s package commands, and review both manifest and lockfile changes. [pnpm-workspace.yaml](../pnpm-workspace.yaml) owns workspace membership, shared catalog pins, overrides and dependency build-script decisions.

Select a package task with `vp run @rabbitden/desktop#<name>`. This names the required task directly. Arguments after the task name are passed to it, for example `vp run desktop:dev --config src-tauri/tauri.preview.conf.json`. Use `vp -C apps/desktop exec <binary> ...` for desktop tools such as Storybook or Playwright. `vp exec` searches local `node_modules/.bin` directories, then `PATH`, without downloading a missing package. When execution must use an installed dependency, put an unversioned `vpx <binary>` in a `package.json` script: Vite+'s project-local `vpx` searches only local bins and fails if the binary is absent. The [binary execution guide](https://viteplus.dev/guide/vpx) explains how this differs from global `vpx`, which can download a missing package.

The app build uses local Vite Task caching, with its distribution directory and generated route tree recorded as outputs. Cache hits can restore the distribution files. Frontend checks run before the cache lookup, so the checked-in route tree must already exist: restore an accidentally deleted tree with `git restore -- apps/desktop/src/routeTree.gen.ts`, or use normal `vp run dev` route generation after deliberate route changes. Cargo, SQLx, native checks, dependency installation and formatting remain uncached: their external state, mutation or platform evidence needs an actual execution. Task configuration records these boundaries. A warm task cache is useful development feedback; the fresh hosted checks retain their own scope.

The root `prepare` lifecycle runs `vp config` to maintain the [commit-hook integration](https://viteplus.dev/guide/commit-hooks). The tracked pre-commit hook runs `vp staged`, which applies `vp check --fix --deny-warnings` to staged files within the configured scope. `vp hooks status` reports whether this checkout enabled the hook. Existing hook ownership and an explicit local opt-out remain respected. The [VS Code settings](../.vscode/settings.json) and [extension recommendations](../.vscode/extensions.json) use Vite+'s Oxc integration; they do not replace Rust's formatter.

`vp run check:format` checks repository formatting; `vp fmt` applies it. Import sorting and Tailwind class sorting use the app stylesheet and existing class helpers. Formatter exclusions preserve generated contracts/routes, SQLx metadata, vendored source and archived research/verification records. Maintained documentation and configuration use the shared formatter.

Vite+ owns frontend builds, checks, tests, package management and task orchestration. Cargo continues to own Rust compilation, formatting, linting and tests; Tauri and the native harnesses keep their platform prerequisites. Generated contracts are private source consumed directly by the desktop, so they need generation and drift checks rather than a library bundle from `vp pack`. React Compiler and its experimental lint diagnostics remain separate adoption decisions. Remote task caching is disabled; this workflow adds no hosted cache service.

A sandboxed Linux container may deny Vite Task’s automatic filesystem tracking with `seccomp_unotify: Operation not permitted`. Use `vp run --no-cache build` in that environment; the frontend checks still run before the build. Standard hosts use the configured local build cache.

### TypeScript for repository tooling

Maintain first-party Node scripts as TypeScript and include them in strict checking. Retain JavaScript only for a concrete loader/runtime requirement or generated/third-party output. The [script TypeScript project](../scripts/tsconfig.json) covers maintained scripts with Node types and `NodeNext` resolution. The root [solution](../tsconfig.json) references the script and desktop projects; the desktop Node configuration owns the Vite+ configurations. The [native smoke project](../tooling/native-smoke/tsconfig.json) extends those settings and adds DOM types for callbacks executed in the WebView; its WebdriverIO dependency remains in its separate dev-only package and lockfile.

Install both existing dependency graphs before the comprehensive tooling commands:

```sh
vp install --frozen-lockfile
vp -C tooling/native-smoke install --frozen-lockfile --ignore-scripts
vp run check:tooling
vp run test:ci
vp run test:tooling
```

`check:tooling` uses the Vite+ formatter, typed linter and type checker. `typecheck:tooling` checks the same TypeScript files without formatting/lint; root `typecheck` runs both `typecheck:tooling` and `typecheck:frontend`. Desktop builds and the desktop workspace type-check command use `typecheck:frontend`, so they need only the root workspace installation. `test:ci` runs the dependency-free selection and aggregate-result tests. `test:tooling` runs the SQLx behavior and native-driver ownership tests. The portable `check` aggregate runs both once. Hosted CI runs the selector tests in its initial selection job, so the tooling job does not repeat them. `test:backend-boundaries` runs the offline Cargo dependency-boundary fixture using the pinned Rust toolchain. Type-checking the native smoke needs no GUI, native binary or platform matrix; executing it remains the explicit Linux-native check below.

Scripts execute directly with the supported Node runtime, for example `node scripts/ci.ts select` and `node --test scripts/ci.test.ts`. Use erasable TypeScript syntax, explicit `.ts` relative imports and `import type`; keep JSON/environment inputs validated at runtime. Node [strips types without checking them](https://nodejs.org/api/typescript.html), so execution is separate from the strict check. No loader, emitted JavaScript or additional runtime dependency is required. Direct Node entry points for selection, documentation links, SQLx provisioning and the final CI result remain usable before JavaScript dependencies are installed. Vite Task orchestrates the installed repository workflow without replacing these bootstrap entry points.

Frontend checks run from the repository root, including when invoked through the desktop workspace scripts. The root [TypeScript solution](../tsconfig.json) selects separate projects for production WebView source, browser stories/preview annotations, and Node tooling/unit tests. `typecheck` and `check:frontend` cover all three projects and both Vite configuration files. Browser lint rules also reject Node globals and built-in imports, including in stories whose dependencies expose ambient Node declarations. Keep new files in their actual runtime scope and follow the [React and TypeScript conventions](FRONTEND-GUIDANCE.md#react-and-typescript-correctness).

Desktop commands default to stable. To run or build the native preview channel, pass the preview configuration file. Its package identity selects a separate workspace in the Rust core.

```sh
vp run desktop:dev --config src-tauri/tauri.preview.conf.json
vp run desktop:build --config src-tauri/tauri.preview.conf.json
cargo run --locked -p raden-cli --bin raden -- --channel preview doctor --json
```

The native preview build uses real local files. It has its own data, configuration, and cache directories. The browser preview continues to use temporary samples.

To build local Debian candidates on a Linux host with the Tauri prerequisites, enable bundling for the command. The preview config supplies a separate product and executable name so the package manager and desktop launcher can keep both channels installed.

```sh
SQLX_OFFLINE=true vp run @rabbitden/desktop#tauri build --bundles deb --ci --no-sign --config '{"bundle":{"active":true}}' -- --locked
SQLX_OFFLINE=true vp run @rabbitden/desktop#tauri build --bundles deb --ci --no-sign --config src-tauri/tauri.preview.conf.json --config '{"bundle":{"active":true}}' -- --locked
```

These commands build unsigned candidates. Review package bytes and platform behavior before promoting an artifact. Add `--debug` before the final `--` for local qualification of a debug package. To test the installed binary with the Linux smoke runner, set `RABBITDEN_NATIVE_BINARY` to its absolute path and select the matching channel with `RABBITDEN_NATIVE_CHANNEL`.

TanStack's Vite plugin owns route generation during normal development and builds. After adding, renaming or removing a route, run `vp run dev` to regenerate `apps/desktop/src/routeTree.gen.ts`, then run strict checks and commit the generated tree with the route change. No separate Router CLI or generation command is required.

```sh
vp run storybook
vp run build:storybook
vp run test:stories
vp run check:architecture
vp run check:unused
vp run check:dependencies
vp pm audit --production --level high
```

Storybook uses the same typed application client through synthetic scenarios. Its static build and its browser-based Vitest play tests are separate checks; browser tests need a functioning supported browser installation. Install the locked browser with `vp -C apps/desktop exec playwright install chromium`, adding `--with-deps` when the host needs Playwright's system prerequisites. Fallow architecture checks enforce import/call/cycle boundaries; `check:unused` invokes native dead-code analysis with `--fail-on-issues` to reject enabled unused-code and dependency/resolution findings, including warnings. Both are part of the local aggregate and CI. This is not a complexity, estimated-coverage or duplication gate. `check:dependencies` requires cargo-deny **0.22.2** and evaluates the tracked policy. Its explicit unmaintained-warning policy is not a claim that every dependency is actively maintained; report unresolved advisories and their disposition with the result. `vp pm audit` delegates the production advisory check to pnpm and fails for high/critical findings; it does not certify development dependencies or licenses. Dependency-policy and Chromium-story checks remain explicit local commands outside `vp run check`, and are additionally enforced by CI.

```sh
cargo run -p raden-cli --bin raden -- --help
cargo run -p raden-cli --bin raden -- --data-dir /tmp/rabbitden-demo scan /path/to/games --json
cargo run -p raden-cli --bin raden -- --data-dir /tmp/rabbitden-demo library --json
cargo run -p raden-cli --bin raden -- doctor --json
cargo fmt --all -- --check
cargo test --locked
CARGO_BUILD_WARNINGS=deny cargo clippy --locked --all-targets
vp run check:backend-boundaries
```

Use disposable directories and synthetic files for examples/tests. Do not add game ROMs, BIOS files, account tokens, or personal saves to the repository. The first scan fingerprints bytes and inventories files; it does not establish RA compatibility. Exact argument placement and availability are defined by `--help` and the source. No account sign-in is needed for this first local slice.

RADen uses Clap to build a subcommand's argument rules when you select that command. This keeps parsing within the Windows debug stack. Run `raden --help` to list commands. Run `raden <command> --help` to view its arguments. [Clap derive options](https://docs.rs/clap/4.6.10/clap/_derive/index.html)

### Backend correctness conventions

Keep the three existing crates and the public `Library` facade. Extract a private module when it has a cohesive responsibility and a clear input/output contract. Do not split files solely to meet a line-count target or add a generic service, repository, or job framework before an actual second use establishes the shared behavior.

| Responsibility                      | Owner and convention                                                                                                                                                                                                                                                                                  |
| ----------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Domain contracts and errors         | Core models and error enums. Parse external/stored values at the boundary. Generate the TypeScript types and native calls from their Rust owners; do not duplicate policy in presentation code.                                                                                                       |
| Scan lifecycle and publication      | The private scan coordinator owns the worker, workspace lock, cancellation, staging, and publication. `scanner` owns filesystem observations; `jobs` owns persisted attempt transitions. Keep the lock until the blocking worker has finished, including failure and cancellation.                    |
| Persistence and reads               | SQLx queries and migrations in the core. `inventory` owns revisioned overview/pages; `issues` owns persisted diagnostic pages. Write staged observations in bounded transactions, then publish inventory, report, and terminal job state atomically.                                                  |
| Native and CLI integration          | Thin adapters select a workspace, translate arguments/results, and deliver notifications. Events are hints; persisted job and inventory reads remain authoritative after missed events or restart.                                                                                                    |
| Future provider and RA integrations | Add a concrete adapter with its real source/version/observation contract. Keep upstream facts, local observations, user choices, and versioned application rules distinct. Existing [dynamic-data gates](DEPENDENCIES.md#dynamic-and-scaling-adherence-audit) apply when that feature is implemented. |

**Failure and recovery.** Return typed, actionable errors for expected failures. When recording an operation's failure also fails, keep both causes and retain the original machine-readable code. Native/CLI error payloads include a nullable `recordingCode` for that secondary failure; the desktop must keep it visible even when the original operation was cancelled. Never turn a failed read into empty data, silently drop evidence, reset a damaged workspace, or publish half an operation. Cancellation before publication leaves the previous inventory intact; an incomplete published scan does not mark unseen files missing. Recovery may claim abandoned work only while holding the workspace lock, or inside an isolated backup copy. Retry creates a linked attempt rather than rewriting history.

**Bounded work.** Stream observations through the existing bounded queue and batch writes. A summary carries counts and an attempt ID; full diagnostics remain in SQLite and are fetched in pages. Ordinary desktop browsing uses overview and indexed pages, with complete query keys and bounded inactive page retention. Full inventory export is deliberate CLI/core behavior. An API limit is a work/response bound, not evidence of measured large-library performance or a product population limit.

**Revision and invalidation.** Inventory pages, totals, and the small last-scan summary refer to a published revision. A cursor is valid only within its recorded scope and revision. Scans and portable folder binding advance the same SQLite publication revision in their write transaction. A folder binding keeps the last completed scan report. Every future writer that changes visible inventory or derived compatibility/readiness must advance the published revision in the same transaction and invalidate affected reads.

**Mechanical safeguards.** All three crates inherit `unsafe_code = "forbid"`, Clippy's default group, and selected `todo`, `unimplemented`, `dbg_macro`, `unwrap_used`, `expect_used`, and `panic` rules. Tests may fail loudly. Proven invariants and fatal startup conditions use a local lint expectation with a reason. Do not silence an entire production crate, enable every restriction/pedantic lint, or disguise an invariant as an impossible recoverable error. CI treats warnings as failures through `CARGO_BUILD_WARNINGS=deny`, the [recommended Cargo 1.97+ mechanism](https://doc.rust-lang.org/clippy/usage.html). On shells without POSIX environment assignments, set that variable using the shell's syntax or run the portable `vp run check` aggregate, which passes the environment directly to Cargo.

`vp run check:backend-boundaries` checks default-feature core/CLI normal and build dependencies on all target graphs. It rejects Tauri and Specta package families; dev-only and explicitly enabled binding exporters remain supported. This graph check does not compile every target. Native Clippy runs in the existing native CI lane with default runtime and binding targets: `cargo clippy --locked -p rabbitden-desktop --all-targets --features bindings`, under the same warnings policy. No additional OS matrix or hosted service is required.

**Review and evidence.** Update schema/query metadata, generated contracts, adapters, and durable behavior documentation together. Prefer tests for consequential boundaries: atomic publication, malformed/stale cursors, incomplete observations, source preservation, double failure, and real process interruption/reopen/retry. Use existing harnesses and representative fixtures. Review domain ownership and data consequences as well as passing tools; follow the existing independent high-effort review and exact-head merge contract. A coverage percentage, complexity threshold, or green lint result cannot prove the design is sound.

### Durable scan attempts

The desktop scan command and `raden scan` use the same Rust job owner. The core allows one active scan per workspace. It uses `library.sqlite3-scan-lock` to identify a stopped worker without a timeout. The separate `library.sqlite3-schema-lock` file lets concurrent processes apply schema updates in order. Leave both coordination files in place while any process uses the workspace.

The Library's Rescan button and `raden refresh-root <root-id>` use the registered root ID. The core confirms its saved path again while it owns the scan lock. If the path now resolves elsewhere, the operation stops and preserves the published inventory. A completed rebind supersedes earlier refresh and rebind attempts for that root, including when the location returns to a previously used path. A superseded retry stops before creating another attempt. Review the current location and start a fresh refresh or rebind.

An individually completed desktop scan opens its folder if you stayed on the same view. If you navigated during the picker or scan, the inventory and scan report still update and the newer view stays open.

If a registered desktop folder moved, use **Locate folder** in its **Folder activity** row and select the new location. A complete scan updates that folder's saved path and keeps its Library ID and the IDs of files at matching relative paths. A changed saved location, an unreadable replacement, or a location already registered to another folder leaves the previous Library inventory in place.

`raden reconcile` runs one foreground reconciliation pass over registered desktop roots. It reads root IDs in bounded batches and runs one ordinary refresh at a time. Each root retains its own atomic publication, progress, and scan history. A saved folder reported absent or unreadable, or detected at a redirected path, keeps its earlier inventory while reconciliation continues. A partial refresh preserves the earlier presence of unseen files. The command reports the first problem and returns status 3 for a finished pass with partial or failed roots. An active scan, cancellation, database failure, or fatal traversal error such as workspace scratch I/O ends the pass through the normal command error.

A root added during the pass can be picked up by the next run. The command can run periodically through an OS scheduler. If an unmounted device leaves a readable directory at the same path, refresh can read that directory and publish missing entries. For an unattended run that uses removable or network volumes, have the scheduler require their mounts first.

In desktop Library, choose **Rescan all folders** in **Folder activity** to run the same pass. Each folder keeps its own scan job. An unavailable folder keeps its earlier inventory while other folders continue. Library reports complete, incomplete and failed folders when the pass finishes.

Run `raden watch-root <folder-id>` to keep one saved desktop folder current while RADen runs. RADen refreshes the folder at startup. It batches filesystem notifications and starts one refresh at a time. It also refreshes after 900 seconds without a scan by default. Use `--reconcile-seconds <seconds>` to change that interval.

Run with `--periodic-only` when the filesystem cannot deliver notifications. If RADen cannot start the watcher, periodic refreshes continue. RADen stops a stale watch before it can refresh if the saved path or opened directory changes, or if a completed rebind supersedes the watched binding. Returning to the original directory still requires a new watch. Review the location before you start another watch. A watch must start while the intended disk or network share is available. Stop the watch before ejecting that disk. If another scan holds the workspace, the watch waits and tries again. Press Ctrl+C to stop after an active refresh finishes.

With `--json`, RADen writes one report or terminal error per line. Each report states whether startup, a notification, or the periodic check triggered the scan. The scan uses the ordinary progress, cancellation, and publication rules. Desktop in-app scheduling and Android provider reconciliation remain open in [#9](https://github.com/boburning/rabbitden/issues/9).

`raden scan-jobs --json` returns `jobs` and `nextCursor`. Use `--page-size` to request 1–200 attempts per page. The default is 50. If `nextCursor` contains a value, pass it to `--cursor` in the same workspace. The page size limits one read. The cursor lets readers reach all retained attempts. A new attempt appears on the first page without repeating a row on an older page. `raden cancel-scan <job-id>` records a request for the active worker. If publication has already started, the command waits for its transaction and reports the saved outcome. `raden retry-scan <job-id>` creates a linked attempt for a cancelled, interrupted, or failed job. It starts the saved folder from the beginning. Both commands accept `--channel` or `--data-dir` to select the same workspace as the first scan.

The scanner sends file and typed diagnostic observations through a bounded queue. The scan coordinator writes at most 128 observations in each transaction: file records go into private staging rows and diagnostics go into retained attempt rows. The scanner can read more files while a batch is saved, up to the queue capacity. During publication, SQL compares the staged rows with the previous entries and saves the inventory, scan report, and job outcome together. It also clears the staged file rows. Cancelled work and restart recovery discard staged files while retaining committed diagnostics. The last published inventory remains available while a scan runs.

The scanner lists and opens entries through a retained directory handle. A handle keeps access to the directory that was opened. The scanner avoids following links and checks each file's current path from the retained root after hashing. When a deep scan reaches its iterator limit, it writes unread names to one temporary file in the workspace directory. It checks the parent identity before using those names again. On Unix, it unlinks the file before writing any names.

On Windows, the file is exclusive and the operating system deletes it at handle close. The scanner excludes its canonical workspace path. A separate Windows share or volume alias can report the locked scratch file as unreadable if its path differs from the workspace path.

Windows reads batches from directory handles, including on UNC network paths. The scanner prefers 128-bit file IDs. If a known older filesystem can report only 64-bit IDs, the scanner keeps buffered directories open after releasing their iterator buffers. Durable traversal checkpoints remain in [#9](https://github.com/boburning/rabbitden/issues/9).

The scan records its file count in the same SQLite transaction as each batch of observations. Progress events report the committed count. The workspace keeps that count if the process stops, while the last complete inventory stays available. Retry starts a new traversal.

Progress counts files whose reads finished or returned an error. Cancellation checks run between read buffers. A blocked operating-system read can delay the worker. An incomplete published scan keeps earlier presence for unseen files. The scan report contains `jobId`, `issueCount`, and summary counts, without embedding the diagnostics. `raden scan-issues <job-id> --page-size 50 --json` reads a page in observation order; pass its `nextCursor` to continue the same attempt. Requests accept 1–200 issues. Failed, cancelled, and interrupted attempts retain committed evidence. Abrupt process death can lose observations still in memory; it cannot publish those uncommitted rows as completed work. The migration moves existing report issue arrays into the same persisted diagnostic owner without deleting scan history.

The desktop listens to the generated `scan-progress-changed` event and refreshes its latest attempt. The core emits measured changes at most once per progress checkpoint while an attempt runs, as well as the start and terminal outcomes. The UI reads scan activity on open and while an attempt is active to reconcile missed notifications. Open Scan history in Recovery to read older attempts and retry an eligible attempt. History reads one page at a time. The global progress controls stay available and show the number of files examined without an estimated total. Cancellation and retry use the same core calls as RADen. The event describes work in the current process. Filesystem and provider event reconciliation remain part of [#9](https://github.com/boburning/rabbitden/issues/9).

### Indexed library pages

RADen's `library-page` and the native `get_library_page` command call the same core query. Both accept a logical root ID and availability filter. They return at most 200 entries in path and entry-ID order. Entry IDs distinguish equal paths recorded under overlapping roots. Use `nextCursor` with the same filters. A new publication makes the previous cursor stale. The `library_changed` result tells the caller to reload the first page.

Use `raden library-page --query <fragment>` to filter by a literal filename or relative-path fragment. Core search trims leading and trailing Unicode whitespace and uses Unicode lowercase independent of the system locale. The filename and relative path are checked separately. The desktop, CLI, and native command use the same matching rules. Search checks candidates in bounded batches within the selected root and availability, using the same published revision throughout. Rare or absent matches can require reading every candidate in that scope. The page returns up to the requested number of matches. The cursor is valid for the same normalized query and filters.

`raden library-overview --json` and native `get_library_overview` return folders, their present and missing file counts, and the nullable `lastScan` summary from one published revision. They omit inventory rows and diagnostic lists. Counts include all files in scope before search or availability filters. Pages and overviews carry a revision that callers compare within the same workspace. The desktop reads 50 files per page and only presents rows alongside totals and a scan summary from the matching overview revision. A new published scan resets the active sequence to the first page. The heading shows folder or workspace totals; the results count describes the current page.

When desktop Library reports a raw cartridge or Famicom Disk System image missing, open File details and select **Locate file**. Supported suffixes are `.nes`, `.gb`, `.gbc`, `.gba`, `.md`, `.gen`, `.sfc`, `.smc`, `.z64`, `.v64`, `.n64`, `.sms`, `.gg`, `.32x`, `.sg`, `.a26`, `.a78`, `.lnx`, `.jag`, `.j64`, `.ngp`, `.ngc`, `.ngpc`, `.ws`, `.wsc`, `.vb`, `.vboy`, `.min`, and `.fds`. Choose the file with identical bytes and the same suffix in its registered folder before scanning that new location. If the file returns to its original location, rescan the folder. RADen uses the same operation with `raden relink-cartridge <copy-id> <source-sha256> <path> --json`.

Relinking verifies the saved size and SHA-256 before recording the new location under the same copy ID. It rejects locations that another copy already uses or that a portable folder binding reserves. The check detects case aliases on case-insensitive volumes. Distinct directory entries can have separate copy identities even when they link to the same file. Identification and managed saves follow the copy ID. Relink advances the inventory revision and retains the last scan report. Later launches verify the current source again.

The desktop reads one inventory page and fetches diagnostic pages when requested. Router owns filter/search/cursor navigation, and inactive row pages are discarded instead of accumulating the entire library in Query's cache. Initial read failure, retained same-scope data after refresh failure, and a verified empty result have distinct states. Keyboard paging keeps focus on the page control even when the last page makes it unavailable; a successful keyboard retry moves focus to the results region. Search retains its input focus and can find matches beyond the initial page. Scan publication invalidates affected reads; stale cursors recover through the first page. The old full-snapshot native command is removed. `raden library` and `Library::snapshot` remain explicit full inventory exports. Resumable traversal, filesystem/provider reconciliation, and representative scale qualification remain in [#9](https://github.com/boburning/rabbitden/issues/9).

### Check a RetroAchievements hash offline

Run `raden probe-ra-hash <copy-id> --system-id 7` to calculate a RetroAchievements hash for a scanned NES/Famicom copy. Use system ID `1` for Mega Drive / Genesis, `2` for Nintendo 64, `3` for Super Nintendo, `4` for Game Boy, `5` for Game Boy Advance, `6` for Game Boy Color, `8` for PC Engine HuCard, `10` for Sega 32X, `11` for Master System, `13` for Atari Lynx, `14` for Neo Geo Pocket / Color, `15` for Game Gear, `17` for Atari Jaguar, `18` for Nintendo DS, `23` for Odyssey2 / Videopac+, `24` for Pokémon Mini, `25` for Atari 2600, `27` for Arcade with a consolidated Neo Geo cartridge, `28` for Virtual Boy, `29` for an MSX cartridge or CAS image, `33` for SG-1000, `37` for Amstrad CPC disk, `38` for Apple II floppy, `44` for ColecoVision, `45` for Intellivision ROM, `46` for Vectrex, `47` for PC-8000 / PC-8800 D88 disk, `51` for Atari 7800, `53` for WonderSwan / Color, `57` for Fairchild Channel F, `63` for Watara Supervision, `69` for Mega Duck / Cougar Boy, `71` for Arduboy, `72` for WASM-4, `73` for Arcadia 2001, `74` for Interton VC 4000, `75` for Elektor TV Games Computer, `78` for Nintendo DSi, `80` for Uzebox, or `81` for Famicom Disk System. The core opens the copy from its saved folder and compares the bytes with its SHA-256 scan observation. It checks the current saved copy again before reporting the hash. If the copy changed, rescan the folder. The probe preserves the source file and saved inventory.

In the desktop Library, select a file and choose **Check file** in **File details**. For Mega Drive / Genesis cartridges, choose a raw `.md` or `.gen` file. For Super Nintendo cartridges, choose a raw `.sfc` or `.smc` file. For Nintendo 64 cartridges, choose a raw `.z64`, `.v64`, or `.n64` file. Choose a raw `.sms` file for Master System, `.gg` for Game Gear, `.32x` for Sega 32X, or `.sg` for SG-1000. For Famicom Disk System, choose a raw `.fds` image with or without its optional header. For Atari cartridges, use `.a26` for Atari 2600, `.a78` for Atari 7800, `.lnx` for Atari Lynx, or `.jag` or `.j64` for Atari Jaguar. Choose a raw `.ngp`, `.ngc`, or `.ngpc` cartridge for Neo Geo Pocket / Color, or `.ws` or `.wsc` for WonderSwan. Use a raw `.vb` or `.vboy` for Virtual Boy, or `.min` for Pokémon Mini. For a raw `.nds` file, choose Nintendo DS or Nintendo DSi under **Cartridge system** before checking. Raw `.dsi` and `.ids` files use Nintendo DSi. The check uses the same core as RADen, saves the rcheevos observation, and reads the local catalog. Reopen File details to read the current match after a RADen import into the same workspace. A compatible listing shows its page ID and capture time. Signed-out use works offline. The browser sample library has no file check.

The core supports the cartridge and disk representations below. Its representation checks identify the supplied byte layout and detect incomplete declared data. A boot checksum is not a RetroAchievements identity requirement. Successful checks pass the original decoded bytes to the pinned rcheevos implementation. An exact catalog match remains necessary. [Pinned algorithms and representation rules](../crates/rabbitden-rcheevos/UPSTREAM.md)

| System                     | Accepted cartridge representation                                                                                                                                                                                                                                                                                                                                           |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| NES/Famicom (`7`)          | iNES and NES 2.0, including extended bank counts, exponent/multiplier lengths, a declared trainer, and declared miscellaneous ROM data. Declared areas must be complete.                                                                                                                                                                                                    |
| Nintendo 64 (`2`)          | Big-endian `.z64`, byte-swapped `.v64`, and little-endian `.n64` cartridges up to 64 MiB. Each needs its corresponding signature, a complete 4 KiB header/boot region, and a length divisible by four. The pinned algorithm accounts for byte order. 64DD disk images require a separate route.                                                                             |
| Atari Lynx (`13`)          | Version 1 `.lnx` with a 64-byte header and a nonempty payload within its single bank capacity. rcheevos hashes the stored payload without padding it, and preparation retains the header.                                                                                                                                                                                   |
| Atari 7800 (`51`)          | `.a78` cartridges with a 128-byte A78 header and a nonempty payload that exactly matches its declared length, up to 64 MiB. rcheevos hashes the payload. The prepared copy retains the header.                                                                                                                                                                              |
| Neo Geo Pocket (`14`)      | Images up to 4 MiB with a complete 64-byte SNK cartridge header, monochrome or Color mode, and a start address inside the stored program. ZIP and 7z selection considers `.ngp`, `.ngc`, `.ngpc`, and `.npc`. Hashing and preparation keep the complete image.                                                                                                              |
| WonderSwan (`53`)          | Conventional ROMs whose 16-byte footer declares a supported mode and matches the stored length. ZIP and 7z selection considers `.ws` and `.wsc`. The complete image is hashed and preserved.                                                                                                                                                                                |
| ColecoVision (`44`)        | Linear cartridges up to 32 KiB with either standard signature, a complete header, and an entry address in the stored ROM. ZIP and 7z select `.col`, `.cv`, `.bin`, or `.rom`. The prepared copy preserves the entire image.                                                                                                                                                 |
| Intellivision (`45`)       | Self-contained `.rom` containers with at least one complete preloaded segment and the enable table. ZIP and 7z select one `.rom`. The whole container is hashed and preserved, including mapping data and any trailing tags.                                                                                                                                                |
| Vectrex (`46`)             | Images up to 64 KiB with a complete `g GCE` boot header and program bytes. ZIP and 7z selection considers `.vec` and `.bin`. The complete image is hashed and preserved, including unpadded ROMs.                                                                                                                                                                           |
| Virtual Boy (`28`)         | Linear ROMs with a power-of-two length from 256 bytes through 16 MiB. ZIP and 7z selection considers `.vb` and `.vboy`. The complete ROM is hashed and preserved. Length alone cannot establish a cartridge identity.                                                                                                                                                       |
| Sega SG-1000 (`33`)        | Linear `.sg` ROMs from 8 through 48 KiB in complete 8 KiB increments. The complete ROM is hashed and preserved. Length alone cannot establish a cartridge identity.                                                                                                                                                                                                         |
| Odyssey2 (`23`)            | Conventional 2, 3, 4, 6, 8, 12, 16, or 24 KiB ROMs, plus power-of-two MegaCART images from 32 KiB through 1 MiB. With system 23 selected, ZIP and 7z select one `.bin`. The stored bytes are hashed and preserved.                                                                                                                                                          |
| Pokémon Mini (`24`)        | Cartridge images up to 2 MiB with the `NINTENDO` marker at `0x21a4`, the complete header, and program bytes. ZIP and 7z select `.min`. Hashing and preparation retain the full image.                                                                                                                                                                                       |
| Channel F (`57`)           | Linear cartridges with the `0x55` boot byte and program bytes starting at offset 2, up to 62 KiB total. ZIP and 7z select one `.chf` or `.bin` under system 57. The complete ROM is hashed and preserved.                                                                                                                                                                   |
| Supervision (`63`)         | Complete 16 KiB banks through 128 KiB, plus 256 and 512 KiB Magnum images. The last bank must hold a reset vector into cartridge ROM. ZIP and 7z select `.sv`. The complete image is hashed and preserved.                                                                                                                                                                  |
| Mega Duck (`69`)           | Nonempty handheld cartridge images through 128 KiB, including unpadded homebrew. ZIP and 7z select `.duck` or `.bin` with system 69 selected. The complete stored image is hashed and preserved. An exact listing establishes identity.                                                                                                                                     |
| Arduboy (`71`)             | Standalone Intel HEX with valid checksums, a final end record, and data within the 32 KiB flash range. Native `.arduboy` ZIP32 packages require a root `info.json` listing one HEX program and optional FX data and save files. ZIP, 7z, and gzip each support both formats as inputs. Preparation preserves the original HEX or the whole package, including all metadata. |
| WASM-4 (`72`)              | Release-sized WebAssembly cartridges through 64 KiB with a version 1 header and complete section frames. ZIP and 7z select one `.wasm`. Hashing and preparation preserve all bytes, including custom sections.                                                                                                                                                              |
| Arcadia 2001 (`73`)        | Nonempty cartridge images through 31 KiB, including unpadded homebrew. ZIP and 7z select one `.bin` under system 73. The exact catalog match establishes identity, and preparation preserves the stored bytes.                                                                                                                                                              |
| Interton VC 4000 (`74`)    | Nonempty cartridge images through 6 KiB, including unpadded homebrew. ZIP and 7z select one `.bin` under system 74. An exact catalog match establishes identity, and preparation preserves the stored bytes.                                                                                                                                                                |
| Elektor (`75`)             | TVC program files with a five-byte header, a nonempty payload that fits at its declared load address, and an entry address within the 32 KiB address space. ZIP and 7z select one `.tvc`. Hashing and preparation preserve the full file.                                                                                                                                   |
| Uzebox (`80`)              | Version 1 ATmega644 `.uze` packages with up to 60 KiB of program bytes and any complete appended dependency. ZIP and 7z select one `.uze`. Hashing and preparation preserve the header, program, padding and appended data.                                                                                                                                                 |
| MSX cartridge (`29`)       | Linear cartridges through 32 KiB with a 16-byte `AB` header at the start and an initialization routine within the stored image mapped from `0x4000`. ZIP and 7z select one `.rom`, `.ri`, `.mx1`, or `.mx2`. The hash and prepared output preserve the exact bytes, including unpadded images.                                                                              |
| MSX binary cassette (`29`) | One binary file with the MSX CAS block markers, a complete header and a program that fits its declared load and execution addresses. ZIP and 7z select one supported MSX media member. Hashing and preparation preserve both blocks and all original program bytes.                                                                                                         |
| Amstrad CPC disk (`37`)    | Standard or extended CPCEMU DSK with one or two sides, up to 102 tracks per side, and complete track, sector, and optional offset tables. ZIP and 7z select one `.dsk`. Hashing and preparation preserve the complete disk image, including track metadata, unformatted track entries, and sector data.                                                                     |
| Apple II (`38`)            | Standard 140 KiB DOS 3.3 and 140 or 800 KiB ProDOS sector images and complete 35-track NIB and 16-sector NB2. Version 1 2IMG accepts the sector or full NIB payload. ZIP and 7z reject multiple plausible disk names. Preparation preserves `.dsk`, `.po`, `.2mg`, `.nib`, or `.nb2` bytes.                                                                                 |
| PC-8800 disk (`47`)        | D88 through 64 MiB with a 160- or 164-entry track table and sector data within the recorded track boundaries. ZIP and 7z select one `.d88`. Hashing and preparation preserve the full image, including concatenated disks in their original order.                                                                                                                          |
| Neo Geo cartridge (`27`)   | A consolidated `.neo` with a 4096-byte header, a nonempty program region and complete declared ROM sections. ZIP and 7z select one `.neo`. The pinned Arcade content route hashes up to 64 MiB after the header. Preparation preserves the whole file. Arcade chip sets require a separate reader.                                                                          |
| Atari Jaguar (`17`)        | Native cartridges up to 16 MiB with the universal header at offset `0x400` and an aligned entry into the stored cartridge code. ZIP and 7z select one `.jag`, `.j64`, or `.rom`. The pinned hash includes the complete stored image. Preparation writes those bytes as `.jag`.                                                                                              |
| Nintendo DS (`18`)         | Standalone Nintendo DS and dual-mode cartridges. ZIP and 7z select one `.nds`. Pinned rcheevos seeks to the header, ARM9 and ARM7 code, and banner.                                                                                                                                                                                                                         |
| Nintendo DSi (`78`)        | Standalone DSi-capable images with complete DSi ARM code ranges. ZIP and 7z select one `.nds`, `.dsi`, or `.ids`. The pinned algorithm hashes the same DS regions under the selected DSi system.                                                                                                                                                                            |
| Famicom Disk System (`81`) | Standard images with complete 65,500-byte sides and the disk information signature on every side. An optional 16-byte FDS header declares the side count. ZIP and 7z select one `.fds`. rcheevos omits the optional header and hashes sides in stored order.                                                                                                                |
| Atari 2600 (`25`)          | Conventional cartridge dumps of 2, 4, 8, 16, or 32 KiB. ZIP and 7z selection considers `.a26` and `.bin`. The selected bytes are hashed unchanged. File length alone cannot establish a cartridge identity.                                                                                                                                                                 |
| Game Gear (`15`)           | Linear `.gg` images with complete 8 KiB banks and a Game Gear `TMR SEGA` header with region code 5, 6, or 7. An optional 512-byte copier prefix is included in the hash and preserved during preparation.                                                                                                                                                                   |
| Sega 32X (`10`)            | Linear, even-length cartridges up to 64 MiB with a `SEGA 32X` or `SEGA SSF` header and an in-file MARS program range. ZIP and 7z selection considers `.32x` and `.bin`.                                                                                                                                                                                                     |
| Master System (`11`)       | Linear `.sms` images with complete 8 KiB banks and a Master System `TMR SEGA` header. An optional 512-byte copier prefix is included in the hash and preserved during preparation.                                                                                                                                                                                          |
| PC Engine HuCard (`8`)     | Conventional `.pce` dumps in 8 KiB banks, with an optional 512-byte copier header. The pinned hash algorithm handles the header and preparation preserves it.                                                                                                                                                                                                               |
| Game Boy (`4`)             | A complete declared ROM length, including documented legacy size encodings. Ordinary and dual-mode headers are accepted. Color-only headers require system `6`.                                                                                                                                                                                                             |
| Game Boy Color (`6`)       | A complete declared ROM length with a dual-mode or Color-only header. GB and GBC archive selection both consider `.gb` and `.gbc`; content flags decide whether the selected system is applicable.                                                                                                                                                                          |
| Game Boy Advance (`5`)     | A complete header with the fixed `0x96` byte, including ordinary 32 MiB images. Header complement checksums do not gate identity.                                                                                                                                                                                                                                           |
| Super Nintendo (`3`)       | Linear images aligned to 8 KiB, with a recognized LoROM, HiROM, SA-1, S-DD1, SPC7110, ExLoROM, or ExHiROM header and a reset vector in ROM. An optional 512-byte copier header is retained in prepared output and skipped by upstream hashing. Checksum/complement validity does not gate identity.                                                                         |
| Mega Drive / Genesis (`1`) | Linear `SEGA MEGA DRIVE` or `SEGA GENESIS` images, including 5 MiB images. The declared ROM range starts at zero and ends at the file boundary, or uses the existing SGDK template exception for 128 KiB aligned output. SMD/interleaved conversion is not implemented.                                                                                                     |

RADen refuses Apple II images that pass both the DOS 3.3 and ProDOS layout checks. It hashes all stored 2IMG bytes, including write protection, sector volume, comments and creator data. A 2IMG container needs a listing for its full stored image. This route covers standard 140 KiB DOS-order and 140 or 800 KiB ProDOS-order volumes. A ProDOS 2IMG header must declare the exact size and block count. 2IMG format 2 uses a full NIB payload with 13 or 16 sectors per track. A NIB or NB2 must have complete valid address and data fields for every sector. NIB accepts 13 or 16 sectors per track, and NB2 uses 16. Inter-sector gaps and encoded data reach rcheevos unchanged. Apple II observations and receipts created before the ProDOS reader update need a fresh check.

Other system IDs return `unsupported_system`. Unsupported representations, incomplete images, and hash-engine rejection remain separate results. The upstream 64 MiB hashing bound, where used by its algorithm, does not replace the complete source SHA-256 fingerprint. A successful result records the outer fingerprint, RA hash, rcheevos version, reader revision, and validator revision.

RADen can check one matching cartridge inside ZIP (stored or Deflate), 7z (Copy, LZMA, or LZMA2 with supported native filters), or gzip. Select the system before checking. ZIP and 7z must contain exactly one eligible regular file; selection never chooses the first file from an ambiguous archive. ZIP supports archive comments, ZIP64, and signed or unsigned data descriptors when the local headers, directory, sizes, and CRC agree. Normal 7z compressed headers and solid blocks work without a special archive-creation flag. The qualified encoded-header layout has one packed stream and a simple coder chain. Other header graphs return `unsupportedLayout`. The pinned reader's [local patch](../vendor/sevenz-rust2-0.27.0/RABBITDEN-PATCH.md) checks declared packed CRCs for the encoded header and selected block, and checks the file count before allocating its table. Completing the selected solid block also verifies its declared unpacked CRCs. Other payload blocks are not decoded.

Desktop hash probes snapshot compressed sources into private temporary storage while checking the saved size and SHA-256. The shared decoder reads that verified snapshot through a seekable input. Most cartridge probes keep the selected decoded image in a bounded memory buffer. Temporary storage must have room for the compressed source within the configured read budget. The probe closes the snapshot after use.

Desktop Nintendo DS and DSi hash probes and identification also snapshot raw images. For archives they stream the one selected image into a second temporary file before passing it to rcheevos. The default desktop probe admits a 512 MiB cartridge and its optional 512-byte SuperCard prefix, with additional archive source allowance. An explicit read budget overrides these defaults. Unpatched desktop preparation and prepared receipt verification use the same per-system decoded budget. Preparation verifies the selected ROM and streams it into a separately staged output, then checks the staged length and SHA-256 before publication. Receipt verification snapshots the selected output while checking its full fingerprint and hashes that verified copy. The destination folder needs room for the prepared file. BPS operations and Android provider reads use the standard buffered image defaults.

MSX ASCII CAS images may contain several complete ASCII tape files. Each file has its own CAS marker, type and name, and 256-byte data records. The last record has an end marker and ASCII EOF padding. The reader also accepts the eight-byte trailers on the public openMSX kanji test tape. The full tape, including those trailers and the original file order, is the RetroAchievements hash input and the exact `.cas` preparation output. Mixed file types and tokenized BASIC tapes remain unsupported. [openMSX test tape and source](https://github.com/openMSX/openMSX/tree/6a5bc4901c15e0223616ea483972a1acb3ac5e1f/Contrib/reverse_engineering_tools/kanji)

MSX source selection considers both cartridges and CAS cassettes. A fresh check applies the current reader to old MSX observations. A new preparation records the updated reader version in its receipt.

For gzip, the reader concatenates every valid member into one logical cartridge stream and ignores the stored filename. Each physical member, including an empty member, consumes the entry budget. Its header, optional fields and trailer consume the metadata budget. The reader checks each member's CRC and length, and rejects truncation or non-gzip trailing data. ZIP metadata accounting covers local and central headers, names, extras, comments, descriptors and footer records, including ZIP64 extensions, before the relevant reader allocation. The reader accepts a native Arduboy package inside one outer wrapper. It rejects other selected nested archives, unsafe member names, links, and encrypted content. The reader creates no paths from archive member names. SHA-256 describes the complete outer file; the RA hash describes the cartridge through the selected upstream algorithm. Desktop File details can check a scanned Game Boy `.gb` cartridge or supported NES/Famicom file. Android document readers use the same cartridge core.

Nintendo 64 ZIP and 7z selection considers all three cartridge extensions. An archive with files in multiple accepted byte orders is ambiguous even if their normalized hashes match. Recheck older Nintendo 64 observations under the current selection rules. Older Nintendo 64 preparation receipts report a changed reader.

Read budgets are execution settings, not format validity limits. The defaults are:

| Resource                         | Default                               | RADen override                 |
| -------------------------------- | ------------------------------------- | ------------------------------ |
| Encoded source                   | 256 MiB                               | `--ra-source-mib <MiB>`        |
| Decoded cartridge                | 64 MiB plus 528 bytes of header space | `--ra-decoded-mib <MiB>`       |
| Archive metadata                 | 256 KiB                               | `--ra-metadata-kib <KiB>`      |
| Archive entries                  | 4,096                                 | `--ra-archive-entries <count>` |
| 7z decoder dictionary and models | 64 MiB                                | `--ra-dictionary-mib <MiB>`    |
| Expanded selected 7z solid block | 256 MiB                               | `--ra-block-mib <MiB>`         |

The core exposes the same settings through `Library::with_ra_read_limit_overrides(ArchiveReadLimitOverrides)`. Each omitted option uses the operation and system default, including each item of a mixed batch. Pass a complete `ArchiveReadLimits` value as `limits.into()` to that method to replace every budget. A resource refusal identifies the resource and effective limit. RADen names the matching override, so a user can retry with a larger explicit budget or select an extracted cartridge. The selected 7z solid block is decoded through its end to observe deferred errors; unrelated blocks are not decoded. These are bounded one-shot operations, not resumable jobs or a total process-memory guarantee. Rust/OS address-space limits also apply.

`archive_rejected` preserves distinct reasons for no matching member, multiple matching members, encryption, an unavailable codec, corruption, an unsupported layout, an unsafe member, a nested archive, and a resource limit. Cartridge validation and catalog matching run only after decoding succeeds. A read failure never publishes a successful observation.

Save the default RetroAchievements system **Games** page as HTML and run `raden inspect-ra-system-game-page <page.html> --captured-at <timestamp>`. The command reads the first page offline. It lists the game IDs, names, published achievement counts and links to their Supported Game Hashes pages. When the page supplies an unfiltered system count, RADen reports it separately from the displayed list. Add `--json` to include the capture timestamp, source URL and file fingerprint with the rows. The command accepts up to 2 MiB and checks the saved page's scope, counts and game system before returning results. [Public Game Boy catalog](https://retroachievements.org/system/4-game-boy/games)

To read the full displayed list, save each numbered page using the system Games page's pagination, then run `raden inspect-ra-system-game-catalog <page.html>... --captured-at <timestamp> --json`. While signed out, save at most 32 pages from the same default view. RADen checks the page numbers, scopes, totals and distinct game IDs, then restores the page order. This read reports the displayed catalog and lists the SHA-256 fingerprint of each source file. The page totals describe the public view you saved.

To include games with no published achievements, save the public **All Games** view by using `?filter%5BachievementsPublished%5D=either&page%5Bnumber%5D=1` after the system Games URL. Change the page number for each saved page. Add `--all-games` to the catalog command. This scope requires the reported total to equal the unfiltered count on every page. The JSON `scope` is `allGames` for this view and `published` for the default catalog.

In desktop **Discover**, expand **Import a saved catalog**, enter the capture date and time in UTC, and select every saved All Games HTML page for one system. Discover opens the imported system after the complete capture passes validation. If the file picker is canceled or the import is refused, the former catalog stays available.

To save checked All Games pages for offline search, run `raden import-ra-public-catalog <page.html>... --captured-at <timestamp>`. Pass all numbered pages from one signed-out All Games capture. RADen stages the rows one page at a time and replaces only that system's saved catalog after every page and game passes validation. The input budget for direct inspection does not limit the import. An identical capture keeps its original timestamp. An older or invalid capture leaves the previously accepted catalog available.

Run `raden ra-public-catalog --system-id <id> --json` to page through the saved catalog by game ID. Add `--query <text>` to search literal titles or an exact numeric game ID. Use `--achievements published` or `--achievements none` to filter by published availability. The default page size is 50, with a range of 1 to 100. Use `--cursor` with the returned `nextCursor` and the same filters to continue. After a new capture, start at the first page. A missing catalog returns JSON `null`. An existing catalog with no matches returns an empty page with its source and capture time.

The saved catalog includes `gameIconPath` when the All Games page supplied a valid official game icon reference. Reimport the same saved pages to add references to an older catalog while keeping its capture time and fingerprint. [Source and revision rules](INTEGRATIONS.md#saved-catalog-game-icon-references)

Run `raden ra-game-icon <game-id> --system-id <id> --json` to check the private cache for that saved game. Add `--refresh` to fetch the official image when a refresh is needed, or `--revalidate` to check it immediately even if fresh. The receipt includes the current capture fingerprint and the size and fingerprint of any verified image. The command keeps image bytes in the private cache. With `--data-dir`, the cache is in that workspace's `cache` subdirectory. The app channels use their separate cache directories. [Cache behavior](INTEGRATIONS.md#private-game-icon-cache)

Save the default public RetroAchievements game page while signed out. Run `raden inspect-ra-game-overview <page.html> --captured-at <timestamp> --json` to inspect its game and system IDs, developer, publisher, genre, release records and selectable sets. The report preserves source release dates and precision when available. For each selectable set it records the relationship ID, canonical set ID, source type and published count. It also includes the capture source and file fingerprint. The reader checks the default page and the reported identities, accepts up to 2 MiB, and leaves the workspace untouched.

For a public game page with a selected set, save the page while signed out and run `raden inspect-ra-game-set-page <page.html> --captured-at <timestamp> --json`. RADen checks the exact selected route against the page's metadata and verifies that the selected set appears in the selectable memberships. The report preserves the parent game ID, backing game ID and canonical selected set ID separately. A shared set can appear under different parent games. Use the parent route and the set ID from the page when reopening it.

In the desktop app, open **Discover** to browse the complete public system catalogs saved in the current workspace through RADen. Choose an imported system and search its saved titles or RetroAchievements IDs. The achievement filter includes games with no published achievements. The count and capture date describe this local system capture. Each result shows its title, published achievement count, and RetroAchievements game ID. Open a title to visit that game's page. The page reports when no saved entry matches the game. Back restores the catalog query, page and title focus. If the title is gone, focus moves to the results heading or the read-recovery action. A missing catalog, a search with no matches, and a failed read have separate recovery states.

Use `raden import-ra-public-set-route <page.html> --captured-at <timestamp>` to keep a verified selected route in the workspace. Read it by parent and set with `raden ra-public-set-route exact <game-id> <set-id>`, or list the saved choices for a backing game with `raden ra-public-set-route backing <backing-game-id>`. The backing-game lookup accepts `--limit` and the returned `--cursor` for the next page. Start again without a cursor to see routes saved before your current position. Each route keeps its capture time, page SHA-256, original URL and the selected set’s relationship records. The lookup shows the routes you have saved. Saving a route leaves Library and account progress as they were.

Run `raden ra-library-game <ra-game-id> save <page.html> --captured-at <timestamp>` to save a game to the workspace Library. Use the default public game page saved while signed out. The command checks that the public page belongs to the requested canonical game. No local game file is required. Run `raden ra-library-game <ra-game-id>` to see the saved membership without changing it.

Use `raden ra-library-game <ra-game-id> remove` to remove membership. The saved files, launch preferences, goals, and progress remain available. The removal returns a receipt for `raden ra-library-game <ra-game-id> undo <removal-id>`. Use the same workspace options as the removal. An undo receipt applies only to that removal. Saving a removed game or removing a restored one invalidates the earlier receipt.

Run `raden ra-library-games` to browse current Library membership, including games without local files. Use `--query <text>` to find a literal part of a title or match an exact RetroAchievements game ID. Title search ignores differences in ASCII letter case and treats punctuation literally. Use `--limit` to set the number of rows and `--after <game-id>` with the same query to continue from the returned game ID. The JSON page keeps the source and capture details for each game. Start from the first page to see newly saved or restored games that precede your current position.

In desktop **Library**, open **Saved RetroAchievements games** to browse the same membership. Use **Find a saved game** to search across all saved games before paging. A title opens its game page and keeps the saved membership. Back restores the same search and page and focuses that title. If the saved game is gone, focus returns to the saved-games heading. Under **Save a game from a public page**, enter the capture time and choose the default game HTML page saved while signed out. **Remove** affects Library membership only. **Undo removal** restores that choice when the removal is still current. Scanned files and saved games appear in separate sections.

On a saved game’s page, **Add to Library** accepts the same signed-out HTML capture for that exact game. **In Library** opens **Keep in Library** and **Remove from Library**. Removal preserves the game page and its records, and **Undo removal** restores the same membership while that receipt remains current.

In desktop **Discover**, open **Import saved supported hashes** to choose a complete signed-out Supported Game Hashes HTML page. Enter the capture date and time in UTC, then choose the file. The Library uses the new listing when it reads a saved cartridge check. An invalid or older capture leaves the current public listing available.

Use a game's Supported Game Hashes page to obtain its source hash listing. The system Games page supplies metadata and leaves the workspace identity indexes untouched.

Use `raden identify-ra-copy <copy-id> --system-id 7` to verify and save an observation. Use `raden ra-identity <copy-id> --system-id 7` to read its match against the latest imported records without opening the cartridge. Both commands accept the same system IDs as `probe-ra-hash`. A changed source fingerprint returns `copy_changed`; a different rcheevos version returns `engine_changed`; a different reader or validator revision returns `reader_changed`. Such stale observations cannot supply an owning-game match. A failed recheck leaves old evidence stale. Successful desktop and Android publication advances the existing inventory revision in the same transaction. The desktop refreshes its overview after a successful check. If a later-page cursor becomes stale, the list returns to page one while the checked copy’s details, result, and keyboard focus stay available. Explicit page/filter navigation and a new scan still clear that selection.

Use `raden ra-identity-batch --system-id <id> <copy-id>...` to review 1 to 50 selected copies for one system. RADen reads the current catalog and saved observations from one workspace snapshot. The report includes one result per requested copy in the same order, including unavailable copies and copies without an observation. Add `--json` to save the result array. Re-run the same batch after importing a newer catalog capture to see which matches changed. The read leaves saved hashes, inventory and game files as they were.

The schema upgrade preserves existing observations and marks their missing reader/validator provenance stale. Identify those copies again to establish current evidence. Prepared receipts require the same three revisions. Verification rejects a receipt with missing provenance as `invalid_stored_data`; prepare the copy again to produce a current receipt. A complete receipt with a different engine or reader/validator revision reports `engine_changed` or `reader_changed`. `verify_prepared_copy_with_limit_overrides` and RADen's overrides allow verification under an explicit decoded-byte budget.

Run `raden prepare-ra-copy <copy-id> --system-id 7 --page-game-id <game-id> --output <new-file.nes>` to write a separate supported game image from a scanned file or archive. The freshly verified output hash must match exactly one imported public Supported Game Hashes listing for that system, and the selected page must be that listing. Choose an existing output folder and a new filename with the system's extension. The resolved path must be valid Unicode so the receipt can identify the file. The core verifies the staged bytes and publishes them without replacing an existing file. The result includes the original file's SHA-256, the output SHA-256, the RetroAchievements hash, and the listing capture. Use `.d88` for PC-8000 / PC-8800, `.dsk` for Amstrad CPC and Apple II DOS 3.3, `.po` for Apple II ProDOS, `.2mg` for an Apple II 2IMG container, `.nib` or `.nb2` for Apple II nibble images, `.rom` for an MSX cartridge or `.cas` for an MSX CAS image, `.neo` for a consolidated Neo Geo cartridge, `.md` for Mega Drive / Genesis, `.sfc` for Super Nintendo, `.pce` for PC Engine HuCard, `.32x` for Sega 32X, `.sms` for Master System, `.gg` for Game Gear, `.a26` for Atari 2600, `.a78` for Atari 7800, `.lnx` for Atari Lynx, `.jag` for Atari Jaguar, `.nds` for Nintendo DS and DSi, `.vb` for Virtual Boy, `.bin` for Odyssey2 / Videopac+, `.sg` for SG-1000, `.vec` for Vectrex, `.col` for ColecoVision, `.rom` for Intellivision, `.min` for Pokémon Mini, `.chf` for Fairchild Channel F, `.sv` for Watara Supervision, `.duck` for Mega Duck, `.hex` for standalone Arduboy HEX or `.arduboy` for an Arduboy package, `.wasm` for WASM-4, `.bin` for Arcadia 2001 or Interton VC 4000, `.tvc` for Elektor TV Games Computer, `.uze` for Uzebox, or `.fds` for Famicom Disk System. For Neo Geo Pocket, choose `.ngp` for a monochrome header or `.ngc` for a Color header. For WonderSwan, use `.ws` or `.wsc` according to the mode in the cartridge footer. For Nintendo 64, choose `.z64`, `.v64`, or `.n64` to match the prepared bytes' order. RADen retains the selected bytes, including any copier header or FDS file header. FDS preparation writes the base disk image with its original side order. Arduboy package preparation keeps the manifest, HEX program, FX data and save, and other package files together. BPS preparation accepts verified game media in their raw formats. If directory sync fails after publication, RADen returns the receipt with the sync error and exits nonzero.

Add `--bps-patch <local-file>` to apply a local BPS patch to the verified raw cartridge bytes, including bytes decoded from ZIP, 7z, or gzip. The supplied patch can be raw BPS, a ZIP or 7z with exactly one regular `.bps` member, or a gzip stream containing BPS, including concatenated members. Archive readers use the same format and resource bounds as for cartridges. Both the supplied file and inner patch may be up to 16 MiB. The patch's declared target must fit the configured decoded-byte budget. The BPS engine verifies the patch, input, and output checksums in a private temporary directory. RADen validates the resulting cartridge and checks its RetroAchievements hash before publishing. The receipt also records the inner patch SHA-256, the patch archive SHA-256 when applicable, and the input cartridge's RetroAchievements hash. The input file and patch are preserved.

For NES/Famicom, use `--ips-patch <local-file> --ips-source-sha256 <expected-sha256>` with `prepare-ra-copy`. Use the expected SHA-256 of the original NES image the patch was made for, including its iNES header. If your game came in an archive, supply the hash of the decoded image. IPS carries no source checksum. RADen requires that exact input and a unique RetroAchievements match to the selected listing for the output. The supplied patch can be raw IPS, a ZIP or 7z with one regular `.ips` member, or gzip containing IPS. The same 16 MiB patch and archive limits apply, and both target size and total record writes must fit the decoded-byte budget. The receipt records the decoded input SHA-256 and the patch format and hashes.

Use `--catalog-patch` to select a qualified RAPatches link. RADen uses the saved Supported Game Files response when one exists for that game, even if it lists no qualifying patches. Without that response, RADen can use the links captured from the public Supported Game Hashes listing. RADen considers only targets with a unique match to the imported Supported Game Hashes listing for the selected system and page. If several targets match, RADen lists their hashes without downloading. Choose one with `--catalog-patch <target-md5>`. If no target matches, refresh the saved listing before you try again. RADen verifies the scanned input before using the same credential-free bounded download as `download-ra-patch`, verifies the patch, and requires the resulting cartridge to match the exact selected target hash. It rechecks the selected catalog reference before publishing. The receipt records the downloaded archive's URL and the capture that supplied it. Emulator launch remains a separate operation.

To seed or refresh the offline catalog, save the HTML source of a public, unfiltered RetroAchievements Supported Game Hashes page. Run `raden import-ra-hash-page <file.html> --captured-at <timestamp>` with the time you saved it, including your time zone. RADen checks the page address and the declared supported hash count, then imports the supported rows and qualifying RAPatches links. It ignores the **Other Known Hashes** sections. The 2 MiB HTML limit applies before parsing. The receipt's capture SHA-256 covers the extracted listing and capture time. RADen neither downloads the page nor stores the HTML.

On Android, save the complete hash page while signed out in a folder you can add to **Library**. Open **Import hashes** beside that HTML file and enter the date and time you saved it in UTC. Android reads the selected file through the retained folder grant. A successful import refreshes matching for saved NES file checks. Duplicate or refused imports keep the previous listing.

To use a JSON snapshot, transcribe the **complete supported section of one Mega Drive / Genesis, Game Boy, Game Boy Advance, Game Boy Color, NES/Famicom, Nintendo 64, PC Engine, Super Nintendo, Sega 32X, Master System, Game Gear, Atari 2600, Atari 7800, Atari Lynx, Atari Jaguar, Nintendo DS, Nintendo DSi, Odyssey2 / Videopac+, Virtual Boy, SG-1000, Neo Geo Pocket / Color, Arcade, MSX, Amstrad CPC, Apple II, PC-8000 / PC-8800, Vectrex, WonderSwan / Color, ColecoVision, Intellivision, Pokémon Mini, Fairchild Channel F, Watara Supervision, Mega Duck / Cougar Boy, Arduboy, WASM-4, Arcadia 2001, Interton VC 4000, Elektor TV Games Computer, Uzebox, or Famicom Disk System listing** from its RetroAchievements Supported Game Hashes page. Leave out any separate **Other Known Hashes** section. Record the listed count independently of the hash rows. Save it as JSON and run `raden import-ra-capture <file>`. Use the default, unfiltered URL and its page game ID, the corresponding system ID, the capture time with its time zone, and the labels shown for each hash.

Use `formatVersion` 2 to include any **Download Compatibility Patch** link from the page. Put a link in the corresponding hash row as `patchUrl` or omit the field when there is no qualified link. The importer accepts only RAPatches main-branch ZIP or 7z links and checks them again before preparation. Earlier format 1 captures still work for hash matching. This example uses synthetic values. [RetroAchievements hash labels](https://docs.retroachievements.org/guidelines/content/hash-labels.html)

```json
{
  "formatVersion": 2,
  "systemId": 7,
  "pageGameId": 1,
  "sourceUrl": "https://retroachievements.org/game/1/hashes",
  "title": "Example game",
  "capturedAt": "2026-01-01T00:00:00Z",
  "listedHashCount": 1,
  "hashes": [
    {
      "md5": "00112233445566778899aabbccddeeff",
      "labels": ["rapatches"],
      "patchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/example.zip"
    }
  ]
}
```

The JSON input limit is 256 KiB. Both import routes accept up to 1,024 hash rows per listing. An exact re-import keeps the saved capture. A newer complete capture replaces the listing's hash rows in one transaction. When the page explicitly reports no supported hashes, use a listed count of zero and an empty array. Older and conflicting same-time captures, invalid rows, and a missing or inconsistent count leave the current capture usable. The source URL, capture time and capture SHA-256 identify the saved snapshot. Verify the transcription against the source before importing JSON.

A hash on one imported page returns `listed_compatible` with the page ID and the hash's labels. Several matching pages return `multiple_listings`. No matching imported row returns `unknown`. A page can include bonus and other subset hashes. Exact game and set ownership require additional source data. A capture correction changes the derived result on the next lookup while retaining the local observation and inventory. Full workspace backups retain both kinds of data. Portable library exports omit them. Live and bulk import, owning game and set IDs, and broader Android identification remain in [#11](https://github.com/boburning/rabbitden/issues/11). [RetroAchievements Hash Labels](https://docs.retroachievements.org/guidelines/content/hash-labels.html)

#### Prepare a selected batch

Use `raden prepare-ra-batch <request.json> --json` to prepare up to 32 selected cartridges in order. The request is a JSON array up to 64 KiB. Give each item a scanned `copyId`, a `systemId`, the selected listing's `pageGameId` and an unused `output` path. Relative paths resolve from the shell's working directory.

- Set `bpsPatch` to the path of a local BPS file or a ZIP, 7z or gzip patch archive.
- For NES/Famicom, set `ipsPatch` to an object with a `path` and `sourceSha256`. Give the expected SHA-256 of the decoded original iNES image, including its header. RADen checks that digest before applying the local IPS file or archive and records it in the receipt.
- Set `catalogPatch` to `"unique"` to use the only qualified RAPatches archive whose target has a unique match to the selected saved listing. To choose a specific target, set it to an object with a `targetRaHash` field.
- Leave the patch fields out to prepare an unpatched copy. Use at most one patch field per item.

```json
[
  {
    "copyId": "0123456789abcdef0123456789abcdef",
    "systemId": 7,
    "pageGameId": 100,
    "output": "prepared/game.nes",
    "bpsPatch": "patches/translation.zip"
  },
  {
    "copyId": "fedcba9876543210fedcba9876543210",
    "systemId": 7,
    "pageGameId": 101,
    "output": "prepared/other-game.nes",
    "catalogPatch": { "targetRaHash": "1234567890abcdef1234567890abcdef" }
  }
]
```

The batch uses the same raw and archive verification and no-overwrite publication as `prepare-ra-copy`. It returns one outcome per item, including the individual receipt for each published copy. A failed item leaves earlier outputs in place and later items continue. The command exits nonzero if any item was refused, failed or could not confirm the directory sync. If several catalog patches qualify, the result lists their target hashes without starting a download. To retry that item, use an explicit target hash in a new request containing the items you still want to prepare. Durable workspace history and conflict-aware undo remain [#14](https://github.com/boburning/rabbitden/issues/14) work.

Save the full `--json` result after a mixed run. Retry using `raden prepare-ra-batch request.json --retry-from previous.json --json` from the same directory with the same request bytes. RADen rechecks each previously published output against its saved receipt and reuses verified outputs. It leaves changed outputs in place and reports their verification result. It retries items without an output and missing outputs at their recorded destination. An unsuccessful retry keeps the prior receipt in the new report. Save the new report under a separate filename to retain the earlier result. The receipt check describes the prepared bytes and earlier catalog evidence. New preparations use the current listing.

Run `raden verify-prepared-batch request.json previous.json` from the original working directory to check every saved receipt before retrying. RADen reports verified, changed and missing outputs, items without receipts, and outputs whose paths no longer resolve to the recorded destination. It checks the files against their saved receipts without opening a library or preparing any outputs. Use `--ra-decoded-mib` to set the per-output read limit. The command exits nonzero if any item could not be verified.

Add `--checkpoint batch.jsonl` to save each item before RADen starts the next one. Choose a new file in an existing folder, separate from the batch outputs. RADen syncs complete records and stops if it cannot save one. After an interruption, run `raden prepare-ra-batch request.json --resume-checkpoint batch.jsonl --checkpoint resumed.jsonl` from the original working directory with the same request bytes. The old checkpoint stays intact. An incomplete final line is ignored. A file that appeared before its record could be saved still occupies its destination. RADen leaves that file in place and reports it during the resumed batch.

Run `raden verify-prepared-batch request.json batch.jsonl --from-checkpoint` to review the saved outputs before resuming. It verifies the receipts in complete checkpoint records and reports the items that have no complete record. It preserves the checkpoint and output files.

#### Check a prepared cartridge against its receipt

Save a successful `raden prepare-ra-copy --json` result to a file, or save one batch item's `preparation` object. Use `raden verify-prepared-copy <receipt.json> <cartridge>` to compare the selected file with the saved byte count, SHA-256 and RetroAchievements hash. The cartridge can be at a new path, and the original copy or workspace can be offline. The command accepts receipts up to 64 KiB and verifies the raw output, including output prepared from ZIP, 7z or gzip inputs.

The check distinguishes a missing or modified output, a different engine version and a RetroAchievements hash mismatch. It reports the bytes observed during that check and leaves the cartridge and receipt untouched. A local receipt represents the recorded preparation result. Checking whether the listing is current requires a separate catalog lookup. Any later recovery operation must check the file again before modifying it.

#### Check a cartridge in RetroArch

On Linux or Windows, run `raden probe-retroarch <copy-id> --page-game-id <id> --executable <path-to-retroarch> --core <path-to-fceumm>` with an installation you trust. Choose `fceumm_libretro.so` on Linux or `fceumm_libretro.dll` on Windows. The command checks the scanned NES/Famicom file against the selected Supported Game Hashes listing. It accepts raw iNES, ZIP, 7z and gzip through the same preparation path as `prepare-ra-copy`. It stages a separate cartridge and gives RetroArch up to 15 seconds to run a four-frame headless check.

The probe uses temporary configuration, home and save directories. It disables SRAM loading and saving, automatic save states, patch application and RetroAchievements. The JSON result reports the prepared cartridge and source hashes, selected listing, executable and core paths, process exit and the content observations emitted by RetroArch. These observations cover local launch and execution. Account, earning mode, runtime RetroAchievements identity, real play, saves and progress remain separate work. [RetroArch command-line options](https://docs.libretro.com/guides/cli-intro/) · [FCEUmm](https://docs.libretro.com/library/fceumm/)

On Windows, RADen stages and verifies `retroarch.exe` and the selected core in the channel's per-user cache. The temporary executable directory supplies RetroArch's default data paths. The installed executable's directory supplies trusted DLLs needed by the portable build. The JSON receipt includes the fingerprints of both staged binaries. [RetroArch for Windows](https://docs.libretro.com/guides/install-windows/)

Use one of `--bps-patch <local-file>`, `--catalog-patch [<target-md5>]`, or `--ips-patch <local-file> --ips-source-sha256 <expected-sha256>` to check a patched NES cartridge in the same probe. For IPS, use the expected SHA-256 of the full decoded source NES image, including its iNES header. RADen prepares the exact output in the private session directory and verifies its hash against the selected listing before it starts RetroArch. With `--catalog-patch`, RADen selects a route with the same rules as `prepare-ra-copy`. If several target hashes match the current listing, run the command with the chosen target. The JSON result includes `preparationPatch` beside the runtime receipt. The receipt records the original copy's fingerprint and the patched cartridge's fingerprint and RA hash. The probe discards the temporary output after the session.

On Linux, add `--game-boy` and choose an installed `gambatte_libretro.so` to probe a Game Boy cartridge. Select a complete Game Boy hash listing. RADen can stage the original listed cartridge or apply a local or catalog BPS before launching. The probe confirms that RetroArch loaded and ran the staged cartridge with tracking off. It discards the temporary game and session storage. See the windowed Game Boy commands below for interactive play. [Libretro Gambatte core](https://docs.libretro.com/library/gambatte/)

#### Check RetroArch setup in the desktop app

In the Windows x64 desktop app, open **Emulators**. Choose `retroarch.exe` and `fceumm_libretro.dll`, then select **Check setup**. RADen reads the two files and uses the same qualified Windows profile that the temporary-play command checks after staging. A result describes the bytes selected for that check. The page can show which file to replace. The browser preview and other desktop targets explain where to run the check.

Choose the program from the complete portable `RetroArch.7z` extraction and the core from `RetroArch_cores.7z` in the official 1.22.2 Windows x64 release directory. The setup check reads the selected files without executing them. [Official release archives](https://buildbot.libretro.com/stable/1.22.2/windows/x86_64/)

Select **Save setup** to check the selected files and remember the two paths under the current channel's Windows LocalAppData namespace. A failed check leaves the saved selection in place. Emulators opens the saved paths and checks their current bytes. The choices stay outside roaming configuration, the library, and library backups.

#### Prepare a separate cartridge

When you use **Open prepared copy** for a desktop cartridge or disk image, RAbbitDen checks the original against its saved fingerprint and verifies that the output is a separate file before adding it to Library.

In x64 Library on Linux or Windows, open the details for a scanned `.gb` or `.nes` file. Expand **Prepare a listed patch**. When the current check finds one verified Supported Game Hashes listing, RAbbitDen fills in its game page ID. You can enter another imported game page ID. If the copy has no verified listing, enter the ID from the game page address. Select **Find listed patch** to review the route. When one route is available, the review names its saved source and target hash. **Download patch and save copy** opens the native picker for a new filename. The core checks the source fingerprint, saved listing and patch reference again. It verifies the BPS source and result and writes a separate cartridge with the listed RetroAchievements hash. If the route or file changed, repeat the review. If several target hashes are available, use the RADen catalog patch command above. **Verified copy saved** shows the output and its verified hash. If you saved it inside the source’s registered Library folder, select **Open prepared copy**. RAbbitDen rechecks that file and the saved listing, then opens the exact copy in Library. On Windows, select **Play** to launch it with the checked emulator. On Linux, use `raden play-retroarch-game-boy` for a prepared Game Boy copy or `raden probe-retroarch` to check a listed NES/Famicom copy. The prepared copy uses its own cartridge saves. If you saved outside the source’s folder, scan the destination folder and check the new file in Library.

In x64 Library on Linux or Windows, expand **Prepare a patched NES copy** in a scanned file's details. Enter the game page ID from its imported Supported Game Hashes listing and choose a local BPS patch. **Review patch** checks the selected source, applies the patch in private storage and verifies the expected output against the listing. The review shows the listing, the output RetroAchievements hash and the output SHA-256. **Save prepared copy** opens the system picker for a new `.nes` destination. The core checks the review again before writing. A changed source, patch or listing requires a new review. An occupied destination stays intact. If the prepared output is inside the source’s registered folder, use **Open prepared copy** to add and select it after the app rechecks its bytes and listing. For a file in another folder, add or scan that folder in Library.

For a checked cartridge with one verified listing, choose **Save separate Game Boy copy**, **Save separate Game Boy Color copy**, **Save separate Game Boy Advance copy**, or **Save separate NES copy** in file details. Choose a new `.gb`, `.gbc`, `.gba`, or `.nes` filename for the checked system. For a ZIP, use **Cartridge system** to choose the system before checking. Game Boy and Game Boy Color accept one `.gb` or `.gbc` member whose cartridge header supports the chosen system. Game Boy Advance accepts one supported `.gba` member. NES/Famicom can also extract a single supported cartridge from an archive. RAbbitDen checks that the source and saved listing still match the selection and verifies the separate copy before reporting the output. If the file is inside the source’s registered folder, **Open prepared copy** checks its bytes and listing again before adding it to Library. You can also add an output folder to Library and check the new file there.

For a checked raw `.sfc` or `.smc` cartridge with one verified listing, choose **Save separate Super Nintendo copy**. Choose a new `.sfc` filename. The copy retains any original 512-byte copier header. Within the same Library folder, **Open prepared copy** rechecks the output bytes and saved listing before adding it as a separate copy.

For a checked raw Nintendo 64 cartridge with one verified listing, choose **Save separate Nintendo 64 copy**. Choose a new filename with the extension for the original byte order. The app leaves the bytes in their original order and reports the required extension if the filename differs. Within the same Library folder, **Open prepared copy** rechecks the output bytes and listing before adding the separate copy.

For a checked raw Mega Drive / Genesis `.md` or `.gen` cartridge with one verified listing, choose **Save separate Mega Drive / Genesis copy**. Choose a new `.md` filename. The app keeps the original image bytes, and **Open prepared copy** rechecks the output bytes and saved listing before adding a separate copy from the same Library folder.

For a reviewed raw Master System `.sms` or Game Gear `.gg`, choose **Save separate Master System copy** or **Save separate Game Gear copy** and use the matching suffix. Save to a new filename and use **Open prepared copy** to add the verified result from the same Library folder. The source and any adjacent save stay in place.

For a checked raw Sega 32X `.32x` or SG-1000 `.sg` with one verified listing, choose **Save separate Sega 32X copy** or **Save separate SG-1000 copy**. Choose a new filename with the matching suffix. The new copy preserves the cartridge bytes and leaves the source and adjacent save in place. Use **Open prepared copy** to verify and add the output from inside the source’s registered folder.

For a checked Atari cartridge with one verified listing, choose **Save separate Atari 2600 copy**, **Save separate Atari 7800 copy**, **Save separate Atari Lynx copy**, or **Save separate Atari Jaguar copy**. Use a new `.a26`, `.a78`, or `.lnx` filename for the first three systems. Use a new `.jag` filename for Jaguar sources in either `.jag` or `.j64` format. The copy preserves every byte, including cartridge headers. Use **Open prepared copy** inside the registered source folder to recheck the original, output and listing before adding the new copy. The adjacent save stays with the original.

For a checked Neo Geo Pocket or WonderSwan cartridge with one verified listing, choose **Save separate Neo Geo Pocket copy** or **Save separate WonderSwan copy**. Use `.ngp` or `.ngc` for Neo Geo Pocket, and `.ws` or `.wsc` for WonderSwan. RAbbitDen verifies the mode from the cartridge bytes. If the filename uses a different suffix, the app reports the required one. **Open prepared copy** in the source’s registered folder rechecks the original, output and listing before adding the separate copy. Adjacent saves stay with the original.

For a checked raw Virtual Boy `.vb` or `.vboy` cartridge, use **Save separate Virtual Boy copy** and choose a `.vb` filename. For a checked Pokémon Mini `.min` cartridge, use **Save separate Pokémon Mini copy** and choose a `.min` filename. The new cartridge keeps every original byte. Use **Open prepared copy** to add it as a separate file inside the registered Library folder.

For a checked raw Famicom Disk System `.fds` with a verified saved listing, choose **Save separate disk image**. The new `.fds` preserves every byte, including an optional header and disk-side order. Use **Open prepared copy** for an output inside the source’s registered folder. RAbbitDen rechecks the original image and verifies that the output is a separate file before adding it to Library. The original disk image and any adjacent save stay in place.

#### Play a cartridge in a temporary RetroArch window

In the Windows x64 desktop app, save the setup under **Emulators**. Open a NES/Famicom file's details in Library and check it against the public listings saved on your device. When the check finds one matching listing, select **Play temporarily** to discard save changes. Select **Keep a new cartridge save** and then **Play and keep a save** to keep a new battery save. Both actions start fresh with RetroAchievements tracking off. The app checks the copy and stages the current emulator files before opening RetroArch. Close the window normally to return. **Session details** shows the latest result and any saved snapshot ID.

If the workspace write failed, open **Save recovery files** in the same copy's details. The app reads the channel cache for that exact copy and source fingerprint after restart. It checks each listed file against the checksum recorded at publication and reports changed files, unreadable files and partial results. Copy a verified path to open the file with your file manager or save a snapshot through RADen. Keep a separate copy if you need to preserve the file outside the channel cache.

If you switch back to Library during play, select **Return to session** in the same copy's details. RAbbitDen asks Windows to activate its open RetroArch window. If Windows declines, select RetroArch on the taskbar.

On Windows x64, run `raden play-retroarch <copy-id> --page-game-id <id> --executable <path-to-retroarch.exe> --core <path-to-fceumm_libretro.dll>`. Extract the complete portable `RetroArch.7z` and use its `retroarch.exe`. Choose `fceumm_libretro.dll` from `RetroArch_cores.7z` in the same official 1.22.2 release directory. The command checks the two staged files against the verified build fingerprints. RetroArch loads companion DLLs from the trusted portable installation directory. It uses the same listing check and separate prepared cartridge as the headless probe. [Official Windows x64 release archives](https://buildbot.libretro.com/stable/1.22.2/windows/x86_64/)

The window starts a fresh game with keyboard input. Close the window to end the session. RADen discards session files. By default, the session disables save loading and saving. It also disables automatic save states, patches and RetroAchievements. RADen waits until RetroArch exits. Press Ctrl+C or Ctrl+Break to end the session from RADen. Windows starts RetroArch inside a job owned by RADen. If RADen is forced to exit, Windows closes the emulator and its child processes. After a forced exit, the next RetroArch play or probe checks up to 64 entries in that channel's `retroarch-sessions` cache. RADen checks the session marker against the directory's Windows file ID before it removes abandoned files. It skips sessions that another process still holds. A filesystem can support play without providing a file ID for automatic cleanup. With `--json`, the receipt identifies the temporary session and shows whether RetroArch reported cartridge loading, core initialization, the Windows display server and content execution. Saved games, account status and earning modes remain separate work. [RetroArch command-line options](https://docs.libretro.com/guides/cli-intro/)

On Linux x64, use `raden play-retroarch <copy-id> --page-game-id <id> --executable <path-to-retroarch> --core <path-to-fceumm_libretro.so>` from a local X11 session. Use Debian's amd64 RetroArch package `1.20.0+dfsg-2+b1` and FCEUmm from Libretro's official Linux x64 RetroArch 1.20.0 `RetroArch_cores.7z` archive. RADen checks and stages both binaries, prepares the verified NES cartridge separately and records observed play after RetroArch exits normally. Close the window to finish or press Ctrl+C to interrupt. Temporary play disables save loading and writing. RetroAchievements tracking stays off. [Debian RetroArch packages](https://deb.debian.org/debian/pool/main/r/retroarch/) · [Official Linux x64 core archive](https://buildbot.libretro.com/stable/1.20.0/linux/x86_64/)

On Linux x64, add `--keep-local-save` to `raden play-retroarch` with the same pinned setup to keep a battery save from a classic iNES mapper 0 cartridge with 8 KiB of PRG RAM. Close RetroArch normally to keep the save it writes. Find its snapshot ID with `raden save-snapshots <copy-id> --json`. Add `--keep-local-save --use-snapshot <snapshot-id>` to start with that save. RADen checks the copy, game listing, emulator build and save size before play. It keeps each new save separately and preserves the original cartridge, any adjacent save and earlier snapshots.

Use `--keep-checkpoint` with the same Linux NES cartridge setup to keep the in-game state on normal exit. Find the `retroarch_state_auto` snapshot ID with `raden save-snapshots <copy-id> --json`, then use `--keep-checkpoint --use-checkpoint <snapshot-id>` to resume. RADen checks the exact copy, prepared bytes, game listing and emulator build, and records resume only when RetroArch confirms the load. Checkpoint mode keeps battery-save writes and RetroAchievements tracking off.

On Linux, run `raden play-retroarch-game-boy <copy-id> --page-game-id <id> --executable <path-to-retroarch> --core <path-to-gambatte_libretro.so>` from a local X11 session using an installation you trust. On Windows x64, use the same command with the official RetroArch 1.22.2 `retroarch.exe` and `gambatte_libretro.dll` from the matching portable release and core archive. RADen verifies the staged Windows executable and core fingerprints before launch. [Official Windows x64 release archives](https://buildbot.libretro.com/stable/1.22.2/windows/x86_64/) · [Gambatte](https://docs.libretro.com/library/gambatte/)

Use `--catalog-patch [<target-md5>]` to prepare a listed version in the session directory before opening the window. The command checks the selected copy and listing, starts a fresh game and reports whether RetroArch loaded the exact staged cartridge, initialized Gambatte, opened the native display and ran the game. Close the window normally for a final receipt or press Ctrl+C to interrupt. RADen uses private configuration and save paths, disables RetroAchievements and save loading and writing, and removes the staged files when the session ends. The temporary Game Boy command reports its result in the receipt. On Windows, a confirmed run of an unchanged, present copy also appears as recent play in Home. A patch applied only within a temporary session does not replace that record. Scan and check the separate prepared output before playing that version from Home.

On Linux x86-64, add `--keep-local-save` to the Game Boy command to keep an 8 or 32 KiB MBC1 battery save or a 128 KiB non-rumble MBC5 battery save. Use the amd64 files from Debian's `retroarch` version `1.20.0+dfsg-2+b1` and `libretro-gambatte` version `0.5.0+git20160522+dfsg1-3`. RADen checks and stages both binaries before opening the X11 window. This save path checks the prepared cartridge header and uses the listed cartridge bytes. To play a patched version with saving, prepare and scan it separately, then choose that copy. [Debian RetroArch packages](https://deb.debian.org/debian/pool/main/r/retroarch/) · [Debian Gambatte packages](https://deb.debian.org/debian/pool/main/libr/libretro-gambatte/)

On Linux x64, open desktop **Emulators**, select **NES and Famicom**, and check and save Debian RetroArch and the Libretro FCEUmm core named above. In **Library**, check an NES/Famicom cartridge for a single matching public listing and choose **Play temporarily**. RAbbitDen rechecks the cartridge and both emulator files before starting a private X11 session. Close RetroArch normally to see the result and open **Session details** for the public listing and prepared cartridge fingerprint. The session uses temporary saves and leaves RetroAchievements tracking off. Stable and Preview store these file choices separately.

For a classic iNES mapper 0 cartridge with an 8 KiB battery save, select **Keep a new cartridge save** in Library, Home, or the owning Game page reached through **View achievements** for the checked file. Choose **Play and keep a save** and close RetroArch normally to store the new snapshot. To resume, choose an earlier snapshot under **Start with**, then select **Play from selected save**. Open **Cartridge saves** and use **Export selected save** to write a verified copy to a new `.srm` file. The cartridge, existing saves and earlier snapshots stay intact.

On Linux x64, select **Game Boy** in desktop **Emulators** to choose, check and save the verified Gambatte pair. RADen reads the same paths for its managed Game Boy sessions when you use the same Stable or Preview channel. In desktop **Library**, select a Game Boy cartridge and check it for a single matching public listing. Choose **Play** to check the cartridge and both emulator files again and start a private local X11 session. Close RetroArch normally to see whether RAbbitDen confirmed play. Open **Session details** for the public listing and prepared cartridge fingerprint. Temporary play discards session saves when finished. RetroAchievements tracking stays off.

To continue later with the verified Linux Game Boy or NES/Famicom setup, open **Checkpoint**, select **Keep a checkpoint to continue later**, and choose **Play and keep a checkpoint**. Close RetroArch normally to keep a verified checkpoint. **Continue playing** uses the latest qualified checkpoint for this copy. **Play from start** opens a fresh game. If you interrupt play by closing RAbbitDen first, the app clears its private session files and preserves the previously saved checkpoint.

For a Linux Game Boy cartridge with a supported MBC1 or MBC5 battery save, select **Keep a new cartridge save** before play. Under **Cartridge saves**, use **Start with** to choose an earlier generation from the same copy and qualified setup. The saved file must match the RAM size declared by the cartridge. Close RetroArch normally to keep a separate generation. **Export selected save** writes a verified copy to a new file. RAbbitDen leaves the cartridge, its existing save files, and earlier snapshots in place. Choose **Checkpoint** for an emulator checkpoint instead of a cartridge save.

If RAbbitDen cannot store a verified cartridge save, open **Session details** to find the recovery path. On Linux x64, RAbbitDen keeps the save in the channel's private recovery cache when it can. If the cache is unavailable, copy the retained file from the private session folder before clearing temporary storage.

**Home** shows the most recent verified Game Boy or NES/Famicom cartridge on Linux x64. Use the same session controls as Library for verified cartridge saves and checkpoints. An interrupted session leaves the last verified play in place. The app rechecks the current cartridge before starting a new session.

Save that pair for the selected Linux channel with `raden retroarch-game-boy-setup --executable <path-to-retroarch> --core <path-to-gambatte_libretro.so>`. Run the command without file arguments to see the saved paths. The command checks both files before replacing the choice. Stable and Preview remember separate paths. With either `--keep-local-save` or `--keep-checkpoint`, omit both file arguments to use the saved pair. RADen checks and stages both files again before launch. Supply both arguments for a single launch using different paths, when using `--data-dir`, or for temporary play.

Run `raden save-snapshots <copy-id>` to find a Linux Game Boy snapshot ID. Add `--keep-local-save --use-snapshot <snapshot-id>` to start with that save from the same copy and emulator build. Close RetroArch normally to keep a new snapshot. If workspace storage fails after a verified Linux Game Boy or NES/Famicom save, the receipt reports its path in the channel's private recovery cache. If the cache is unavailable, the verified file remains in the private session folder. RetroAchievements tracking stays off during these sessions.

For a Linux x86-64 Game Boy checkpoint, use the same verified X11 setup with `--keep-checkpoint`. Close RetroArch normally to keep its reported checkpoint. Find the `retroarch_state_auto` entry in `raden save-snapshots <copy-id> --json` and add `--keep-checkpoint --use-checkpoint <snapshot-id>` to resume. RADen checks the original copy, listing, and emulator build before launch, then reports whether RetroArch loaded the checkpoint. A failed load or interrupted play leaves the saved history intact. If workspace publication fails after a verified checkpoint write, the receipt reports the retained file in the channel's private recovery cache. If the cache is unavailable, RADen keeps the verified file in the private session directory and reports that path. The retained file is outside the managed snapshot history. Choose the checkpoint option or the battery-save option for each session.

In Windows x64 **Emulators**, select **Game Boy** and save the checked RetroArch and Gambatte files. This selection is independent of the NES/Famicom setup. In **Library**, open a scanned Game Boy `.gb` cartridge and check it for one matching saved public listing. Choose **Play** to recheck the cartridge and emulator files and launch a temporary session. Use **Return to session** in Home or the copy's details while its emulator window is open. After closing RetroArch, the status shows whether RAbbitDen confirmed play. Open **Session details** to see the public listing and the prepared cartridge fingerprint. Game Boy sessions start fresh with RetroAchievements tracking off. To retain a Game Boy battery save, select **Keep a new cartridge save** before you play. The verified Gambatte setup can keep saves from an MBC1 battery cartridge with 8 or 32 KiB of RAM and a non-rumble MBC5 battery cartridge with 128 KiB of RAM. Other cartridges can use temporary play. RAbbitDen refuses an unsupported save type before it opens the emulator. [Game Boy cartridge types and RAM sizes](https://github.com/gbdev/pandocs/blob/master/src/The_Cartridge_Header.md#0147--cartridge-type)

To load a saved game from this exact Game Boy copy, choose its snapshot under **Start with**. RAbbitDen checks the cartridge's declared RAM size before loading a save and before storing a new one. Close RetroArch normally to keep a separate generation. Compare or export a snapshot from **Cartridge saves**. The original game, existing files and earlier snapshots stay intact.

Add `--keep-local-save` in RADen on Windows x64 to start a fresh game and keep the cartridge battery save that the pinned FCEUmm build writes during a normal close. The session uses its own save directory. RADen adds a verified snapshot to the workspace after it observes the verified cartridge run and the save write. The snapshot records the exact copy fingerprint, public listing, cartridge hash, emulator and core fingerprints, and SRAM format. Account and mode observations are unknown. Use `save-snapshots <copy-id> --json` to read the snapshot and `restore-save-snapshot <snapshot-id> <new-file>` to export a separate SRAM file. If the snapshot write fails and RADen can keep a verified recovery copy, the receipt includes that file's path. Games without a reported cartridge save, interrupted sessions, and incomplete observations do not create snapshots. [RetroArch SRAM controls](https://github.com/libretro/RetroArch/blob/v1.22.2/docs/retroarch.6) · [FCEUmm save directories](https://docs.libretro.com/library/fceumm/#directories)

In Windows Library, open **Cartridge saves** in the verified copy's details. Choose a snapshot and select **Export selected save**. Use the system picker to choose a new `.srm` file. The app verifies the saved bytes and refuses an existing destination. Export leaves the snapshot, game, and existing saves in place. Opening the history and exporting a save require no emulator launch.

On Windows x64 and with the verified Linux x64 Game Boy or NES/Famicom setup, reopen the same Library copy to recover a cartridge save after a workspace write fails. The copy can be missing from disk. Open **Save recovery files**, select **Export recovery save**, and choose a new `.srm` file. RAbbitDen checks the recovered file again and leaves it in place. If its bytes changed, the export stops. An emulator session is needed to check whether the save loads.

If RAbbitDen retains a checkpoint in the private cache after a workspace write fails on Windows x64 or on the verified Linux x86-64 Game Boy or NES/Famicom setup, reopen the same copy from Game or Library. If the cartridge is missing, reopen its entry in Library. Open **Checkpoint**, then **Checkpoint recovery files**. Select **Export recovery checkpoint** and choose a new `.state.auto` file. The app checks the bytes again before export and keeps the retained checkpoint. The exported file stays separate from saved checkpoints used by **Continue playing**.

For verified NES/Famicom and Game Boy cartridge saves on Linux and Windows x64, select **Compare with a local save** in Library to choose an existing `.srm` file in the system picker. RAbbitDen checks the selected snapshot for this cartridge and RetroArch build. It reads both files and reports whether their bytes match. Both copies stay in place. Emulator playback supplies separate evidence about whether that save can be loaded.

Use `raden last-retroarch-play <copy-id> --json` to read the most recent verified play for the copy's current inventory fingerprint. The record gives the start time, session ID, public listing page, and verified hashes. The workspace orders launch attempts before it opens the emulator. A probe, failed start or late close from an earlier attempt does not replace the record. Achievement tracking is off in these temporary sessions, and an in-game checkpoint requires separate evidence.

Run `raden recent-retroarch-play --json` to find the most recent verified play whose copy is still present at the saved fingerprint. The result gives the copy ID, filename, RetroAchievements listing and hashes. The verified Linux x86-64 Game Boy battery-save profile records a completed play here. The play record and the cartridge-save result are separate. A probe or interrupted launch leaves the previous play record in place. RADen checks the source again when you play it.

On Windows x64, select **Home** in the sidebar to find the copy from the latest verified NES/Famicom or Game Boy session. Home keeps this choice after restart while the same scanned copy is present and unchanged. Select **Play** to start fresh. To reopen an eligible Game Boy battery save, select **Keep a new cartridge save**, choose the snapshot under **Start with**, and select **Play from selected save**. If a launch from this app is still open, **Return to session** opens its existing window. If the selected copy has a verified checkpoint, **Continue playing** checks it before launch. If Home has no eligible copy, select **Open Library** to choose one. Home uses the same play checks as Library. Open **Saved achievement progress** when RAbbitDen has resolved the RetroAchievements game that owns the selected copy's hash. Home shows the selected profile and the game's saved progress with its retrieval date. Use **Refresh progress** to request current data through the same Web API operation as Library. If refresh fails, the saved figures stay visible. The figures describe the selected account's game progress and do not measure changes during the current local play session.

On Windows x64, open the Library play controls for a verified NES/Famicom or Game Boy copy and expand **Checkpoint**. Select **Keep a checkpoint to continue later** and close RetroArch normally after playing. RAbbitDen checks that RetroArch reported saving the state and keeps the checkpoint with the exact copy, game, and emulator fingerprints. After restarting RAbbitDen, open **Home** or the same Library copy and select **Continue playing**. The app checks the checkpoint and emulator before opening RetroArch. **Play from start** keeps the previous checkpoint unless you choose to keep a new one. Checkpoints record emulator state separately from battery saves. These sessions keep achievement tracking off and leave the original game and battery save intact. [Gambatte save-state support](https://docs.libretro.com/library/gambatte/#features)

On Windows x64, add `--keep-checkpoint` to `raden play-retroarch` for NES/Famicom or `raden play-retroarch-game-boy` for Game Boy. Find the checkpoint ID with `raden save-snapshots <copy-id>` and add `--use-checkpoint <snapshot-id>` to continue from it. For a patched Game Boy cartridge, prepare and scan the copy before capturing a checkpoint. If RetroArch cannot confirm the load, the app keeps the earlier checkpoint and reports the failure. [Pinned RetroArch checkpoint settings](https://github.com/libretro/RetroArch/blob/v1.22.2/retroarch.cfg)

#### Play from a RetroArch cartridge save snapshot

In Library on Windows x64, open the verified copy and select **Keep a new cartridge save**. To use a save from this copy, choose a snapshot under **Start with** and select **Play from selected save**. Use **Show older saves** to find earlier snapshots. The app checks the selected save again before launch. **Session details** records the supplied snapshot and any new one.

On Windows x64, run `raden save-snapshots <copy-id>` to find a snapshot ID. Add `--keep-local-save --use-snapshot <snapshot-id>` to the play command. Choose a snapshot from a managed RetroArch session for that exact copy and emulator build. RADen checks the snapshot fingerprint and the prepared cartridge before it opens RetroArch.

RetroArch receives a separate copy of the cartridge save in its session directory. If RetroArch reports a save write during a normal close, RADen stores the output as a new snapshot. The play receipt and the new snapshot context record the input snapshot ID. The input record and original game files stay intact. The receipt confirms which save RADen supplied. A verified in-game checkpoint requires separate evidence.

#### Inspect a PSP homebrew and PPSSPP release

Scan the folder with a trusted PSP homebrew PBP of 16 MiB or less. Find its copy ID with `raden library-page --query <filename> --json`. Run `raden inspect-ppsspp <copy-id> --portable <path-to-zip>` with the official PPSSPP 1.20.4 Windows x64 portable ZIP. Use `--appimage <path-to-appimage>` instead to check the official Linux x86-64 AppImage. [Official PPSSPP 1.20.4 release](https://github.com/hrydgard/ppsspp/releases/tag/v1.20.4)

RADen checks the Windows ZIP and fingerprints its executable in memory. It verifies the complete Linux AppImage against the same pinned release fingerprint used for temporary play. It reopens the scanned PBP, checks it against the saved fingerprint, and checks its little-endian MIPS ELF32 header and empty `DATA.PSAR` section. These facts describe the selected files. Running the game and supporting RetroAchievements each require separate evidence. [PPSSPP PBP loader](https://github.com/hrydgard/ppsspp/blob/v1.20.4/Core/Loaders.cpp)

#### Play PSP homebrew in a temporary Windows session

On Windows x64, run `raden play-ppsspp <copy-id> --portable <path-to-zip>` with the inspected release and a scanned PSP homebrew PBP. If you scanned the copy with `--channel preview`, use the same flag for play. This command uses the selected channel's temporary cache.

RADen checks both inputs again and stages the release and a separate game copy. Windows gives PPSSPP access to a private memory stick through an AppContainer with no added capabilities. A Windows job owns the process, and Windows blocks replacement processes when an emulator setting asks for a restart. PPSSPP uses its software renderer for this session. The session keeps RetroAchievements tracking off and discards changes to the private memory stick. [Windows AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer) · [PPSSPP memory stick startup](https://github.com/hrydgard/ppsspp/blob/v1.20.4/Windows/main.cpp) · [PPSSPP restart path](https://github.com/hrydgard/ppsspp/blob/v1.20.4/Windows/W32Util/Misc.cpp)

Close the PPSSPP window or press Escape to return. Ctrl+C interrupts play. Use `--json` to read the build and copy fingerprints, the exit code, and whether the emulator log reports booting the exact staged game. The command exits with a failure status if it cannot confirm that boot and a normal return. Recovery keeps the session lease if Windows reports a profile whose ownership RADen cannot confirm.

#### Play PSP homebrew from Library

On Windows x64, open **Emulators** and select **Choose PPSSPP ZIP**. Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP. RAbbitDen checks the archive before saving its file path for this release channel. An invalid replacement keeps the prior choice.

On Linux x64, select **Choose PPSSPP AppImage** and use the official PPSSPP 1.20.4 Linux x64 AppImage. The desktop and RADen share the saved AppImage for the selected channel. Linux play requires the local X11, PulseAudio and Bubblewrap setup described below.

Scan a trusted PSP homebrew PBP of 16 MiB or less. Select **Play** in the file details to use the saved release. RAbbitDen checks the package and cartridge again before each launch. If the saved package moves or changes, return to **PPSSPP setup** to choose it again. Use **Reload saved ZIP** or **Reload saved AppImage** if RAbbitDen cannot read the saved choice. Without a saved package, **Play PSP homebrew** opens the picker for one session. Close PPSSPP to return. [Official release](https://github.com/hrydgard/ppsspp/releases/tag/v1.20.4)

The desktop sends the selected copy ID and its saved fingerprint to the same launch code as RADen. If the copy changes, scan its folder and select the copy again. A `.pbp` filename alone does not qualify a file. Rust checks the file and release before staging them. The app reports when it confirms that PPSSPP started the exact game and returned normally. The session uses a private temporary memory stick and keeps RetroAchievements tracking off.

#### Play PSP homebrew in a temporary Linux session

On Linux x64, open a local X11 session with a local PulseAudio socket. Use `/usr/bin/bwrap` with unprivileged user namespaces. The test environment used Bubblewrap 0.11.1. Run `raden play-ppsspp <copy-id> --appimage <path-to-appimage>` with the official PPSSPP 1.20.4 Linux x64 AppImage and a scanned, trusted PSP homebrew PBP of 16 MiB or less. [PPSSPP 1.20.4 release](https://github.com/hrydgard/ppsspp/releases/tag/v1.20.4) · [Bubblewrap 0.11.1](https://github.com/containers/bubblewrap/releases/tag/v0.11.1)

Run `raden ppsspp-appimage <path-to-appimage>` to check and save the release for your selected channel. Run `raden ppsspp-appimage` to see its path. Use the same Stable or Preview channel to run `raden play-ppsspp <copy-id>` with the saved choice. Pass `--appimage` for a one-session override or when using an explicit data directory. An invalid replacement keeps the saved choice.

RADen checks the AppImage and homebrew fingerprints before launch. PPSSPP extracts its AppImage and opens a private copy of the game. The session uses temporary settings and memory-stick storage with RetroAchievements tracking off. Close the window or press Escape to return. Ctrl+C interrupts play. The JSON receipt records the game fingerprint, emulator build, exit code and whether PPSSPP reported starting the supplied game. [PPSSPP command-line options](https://www.ppsspp.org/docs/reference/command-line/)

#### Save the RetroAchievements system roster

Use `raden import-ra-systems <file>` with a saved successful, unfiltered Get Console IDs response. Keep the API key out of the file. Record the capture time and the number of rows in the full response. Omit the provider’s `a` and `g` filters or set them to `0`. The importer checks the source address, count, and unique system IDs before replacing the saved roster. A re-import of the same capture reports that it is already saved. Older and conflicting same-time captures leave the current roster intact. [RetroAchievements Get Console IDs](https://api-docs.retroachievements.org/v1/get-console-ids.html)

```json
{
  "formatVersion": 1,
  "sourceUrl": "https://retroachievements.org/API/API_GetConsoleIDs.php?a=0&g=0",
  "capturedAt": "2026-01-01T00:00:00Z",
  "statusCode": 200,
  "recordCount": 1,
  "response": [{ "ID": 7, "Name": "NES/Famicom", "Active": true, "IsGameSystem": true }]
}
```

This example shows one entry. Include every returned row, including inactive and non-game entries. `raden ra-systems` reads the saved roster in system ID order. Use `--json` to include the source and capture fingerprint. The activity flags describe the RetroAchievements site. RAbbitDen’s hash readers and emulator adapters track local capabilities separately.

#### Save one game-index page

RetroAchievements returns owning game IDs and compatible hashes on the same `API_GetGameList` row when the request includes hashes. A public listing can also include hashes for related achievement sets. `raden ra-game-ownership <copy-id> --system-id 7` checks both sources against a saved hash. Desktop File details shows the two results separately. It labels the game index source as **Offline capture** or **Web API response** and shows the time of the capture or request. [RetroAchievements game-index API](https://api-docs.retroachievements.org/v1/get-game-list.html)

`raden refresh-ra-game-index 7 --offset 0 --count 50` uses the saved device-local Web API key to request one page. Omit the options to start at offset 0 with a limit of 50 games. RADen accepts a count from 1 to 50. Reuse the saved index for ordinary lookups. The upstream endpoint sorts by title, so an offset request sees the titles available at the time of that request. A refresh can resolve a saved hash without reading the game file again. [Upstream pagination implementation](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/public/API/API_GetGameList.php#L82-L91)

Use `raden import-ra-game-index <file>` for a captured successful system page in this format.

Save the response array inside the following capture format. This example uses synthetic data. Record the response count and use the documented credential-free form of the source URL. Keep the API key outside the capture. The program does no network I/O when reading a capture.

```json
{
  "formatVersion": 1,
  "systemId": 7,
  "offset": 0,
  "requestedCount": 1,
  "receivedCount": 1,
  "statusCode": 200,
  "sourceUrl": "https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=1",
  "capturedAt": "2026-01-01T00:00:00Z",
  "response": [
    {
      "ID": 101,
      "Title": "Example game",
      "ConsoleID": 7,
      "NumAchievements": 0,
      "DateModified": null,
      "ImageIcon": "/Images/000001.png",
      "Hashes": ["00112233445566778899aabbccddeeff"]
    }
  ]
}
```

A page can contain up to 50 game rows. A response or capture file can contain up to 256 KiB. The cache accepts system pages independently of the supported hashing algorithms. RADen resolves saved Mega Drive / Genesis, Game Boy, Game Boy Advance, Game Boy Color, NES/Famicom, Nintendo 64, PC Engine, Super Nintendo, Sega 32X, Master System, Game Gear, Atari 2600, Atari 7800, Atari Lynx, Atari Jaguar, Nintendo DS, Nintendo DSi, Odyssey2 / Videopac+, Virtual Boy, SG-1000, Neo Geo Pocket / Color, Arcade, MSX, Amstrad CPC, Apple II, PC-8000 / PC-8800, Vectrex, WonderSwan / Color, ColecoVision, Intellivision, Pokémon Mini, Fairchild Channel F, Watara Supervision, Mega Duck / Cougar Boy, Arduboy, WASM-4, Arcadia 2001, Interton VC 4000, Elektor TV Games Computer, Uzebox, and Famicom Disk System hashes against the saved game index. All rows must validate before RADen saves the page. A newer row replaces its own hash links. An empty `Hashes` list withdraws those links. Games absent from the page retain their records. Failed requests and older or malformed pages leave the prior contents usable. Overlapping captures from the same time can share an unchanged game row. If they disagree about that row, RADen refuses the page. Use explicit nulls for unavailable achievement modification dates and icon paths. A hash mapped to several games remains unresolved. A zero published achievement count is retained as a count. The page has no field for an individual achievement set ID. RADen stores the icon path without downloading the asset.

#### Import one Supported Game Files response

`raden import-ra-supported-files <file>` imports one captured response from the RetroAchievements game-specific API. Use format version 1 with a game ID, the matching credential-free endpoint, status 200, a capture timestamp, and the complete counted response. The Web API requires a key for live requests. Keep the key outside the capture. [Supported Game Files API](https://api-docs.retroachievements.org/v1/get-game-hashes.html)

```json
{
  "formatVersion": 1,
  "gameId": 101,
  "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=101",
  "statusCode": 200,
  "receivedCount": 1,
  "capturedAt": "2026-01-02T00:00:00Z",
  "response": {
    "Results": [
      {
        "MD5": "00112233445566778899aabbccddeeff",
        "Name": "Synthetic cartridge",
        "Labels": ["nointro"],
        "PatchUrl": null
      }
    ]
  }
}
```

`raden ra-supported-files <game-id>` shows the captured file hashes, names, and labels with the source and capture time. It keeps RAPatches main-branch ZIP and 7z references from GitHub raw URLs, including `refs/heads/main` links and safely escaped path names. Other reported references show as unqualified and their URLs are discarded. These are source declarations for preparation review. A captured reference does not verify a patch archive, the input it expects, or an output.

Run `raden download-ra-patch <game-id> --target-ra-hash <md5> --output <new-file.zip>` to download the archive named by one saved Supported Game Files record. Select a ZIP or 7z output filename that matches the listed format. RADen uses the validated RAPatches raw host, sends no RetroAchievements key, follows no redirects, and reads at most 16 MiB. The public download can use the environment's proxy. It saves the unchanged archive when the reader finds one regular patch member with a matching `.bps` or `.ips` extension and signature. The receipt records the detected format, selected target hash, catalog capture, download URL and archive SHA-256. Existing destinations are preserved. To prepare a NES copy from a downloaded IPS archive, pass it to `prepare-ra-copy` with `--ips-patch` and the expected decoded source SHA-256. Preparation checks the patch, source bytes and resulting RetroAchievements identity.

One game capture is limited to 1,024 records and 256 KiB. A newer complete response replaces the earlier file list. An empty successful response records an empty list. Invalid, older, or conflicting captures leave the last usable list intact. The import never reads a game file or downloads a patch. Full workspace backups retain the captures.

With a locally stored Web API key, run `raden refresh-ra-supported-files <game-id>` to fetch the same metadata directly. The command sends one HTTPS request to the official endpoint. It follows no redirects or proxy settings, and it makes no automatic retries. The same response limits and atomic replacement apply. Missing keys, denied access, rate limits, unavailable responses, and invalid data leave the last usable file list intact.

The read command identifies the source as an offline capture or a Web API response. The offline digest covers the input capture file. The Web API digest covers the response body, and its capture time is when the local request began. Provenance keeps the credential-free endpoint. This establishes where the metadata came from. Individual set applicability and verified patch preparation require separate evidence.

### Store a RetroAchievements Web API key locally

In the desktop app, open **RetroAchievements**. Copy the Web API key from **Keys** in your RetroAchievements account settings. Paste it into **Web API key** and choose **Save key**. **Remove stored key** clears that credential from the current app channel. Both actions use the same system store as RADen. Saving makes no request to RetroAchievements. [RetroAchievements Web API setup](https://api-docs.retroachievements.org/getting-started.html#get-your-web-api-key)

Use `raden ra-credentials store-key` and paste the key at the hidden prompt. `raden ra-credentials status` reports whether a key is stored, and `raden ra-credentials remove-key` removes it. For automation, pass one key through a private pipe to `store-key --stdin`. The command takes no key argument and prints only storage state. It makes no request to RetroAchievements.

The stable and preview channels have separate credential slots. An explicit workspace uses its own slot. Create the workspace directory before selecting it with `--data-dir`. The credential lives in the OS store, outside SQLite, workspace archives, and portable exports. Enter it again on a new device. If the store is unavailable, the signed-out library and recovery commands remain usable. Store status alone does not establish that a key is valid or that an account is signed in.

### Read a RetroAchievements account profile

In desktop **RetroAchievements**, enter a username or account ULID and choose **Find profile**. A saved ULID works offline. Other lookups use the Web API key for this app channel. Review the name and saved points, then choose **Use for Library progress**. **Clear selected profile** clears the choice and keeps saved profiles and progress. The selected profile controls the progress shown in Library.

`raden refresh-ra-account-profile <username-or-ulid>` uses the locally stored Web API key to request one account profile. The response supplies the stable account ULID and current display name. RADen validates a named lookup against the returned display name or login username. The cache groups updates by ULID, so a name change updates the same record. A failed or older refresh leaves the cached profile usable. [User Profile API](https://api-docs.retroachievements.org/v1/get-user-profile.html)

`raden ra-account-profile <account-ulid>` reads the saved name, separate Hardcore and Casual point totals, rank tracking status, and response provenance without a network or key. A profile fetched with a Web API key does not establish that the key belongs to the requested account, that the user is signed in to an emulator, or that earning is available. The saved profile includes the local request time. Full workspace backups retain profile data. The OS credential stays outside the backup.

After you save a profile, use `raden ra-account select <account-ulid>` to choose it for progress commands in this workspace. `raden ra-account show` displays that profile offline. `raden ra-account clear` clears the choice. Saved profiles and progress remain available. A full workspace backup includes the selection. Runtime sign-in and credential access require separate evidence on each device.

### Read progress for one RetroAchievements game

`raden refresh-ra-game-progress <game-id>` uses the saved Web API key to request progress for the selected account and game. RADen saves the published achievement count, total unlocks, and Hardcore unlocks that RetroAchievements reports. The total unlock count includes Hardcore unlocks; do not add the counts together. It also saves the highest game award and the time RetroAchievements granted it, if present. A Beaten award keeps its reported Casual or Hardcore mode. RADen uses the reported award for Completion and Mastery. The 256 KiB response limit includes any achievement details returned by the API. RADen saves the summary and its source details.

`raden ra-game-progress <game-id>` shows the saved progress offline. Pass `--account <account-ulid>` to either command to use another account for that request. If a refresh fails, the previous record remains available. Emulator sign-in, loaded achievement sets, and earning eligibility require separate evidence. Full workspace backups include the saved progress. Credentials stay in the OS store. [User Game Progress API](https://api-docs.retroachievements.org/v1/get-game-info-and-user-progress.html)

In desktop File details, a unique match in the saved game index shows **Saved progress** for the selected profile. Choose **Refresh progress** to fetch the indexed game's current progress for that account. The action uses the Web API key stored for the same channel. If the request fails, the last saved result stays available. Choose **Reload saved** after changing the profile or fetching progress with RADen.

This action is available after returning from temporary RetroArch play. It reads the current account record independently of the emulator session. Temporary play leaves achievement tracking off.

### Remember a launch mode

In the desktop app, open **RetroAchievements** and choose **Default launch mode** under **Preferred launch mode**. You can save **Hardcore**, **Casual**, or **No preference** while signed out. The choice applies to this workspace, and a saved per-game override still takes precedence. Temporary RetroArch play continues to run with achievement tracking off.

On a saved RetroAchievements game page, use **Game launch mode** to request **Hardcore** or **Casual** for that game. Select **Use workspace default** to clear the override. The page shows the effective preference even when you are signed out or the game has no local cartridge. The choice is saved by RetroAchievements game ID and available through RADen.

`raden set-launch-mode hardcore` saves a workspace default. For supported online play, the recommended mode is Hardcore. Use `casual` to save a Casual choice. Pass `--game-id <game-id>` to save an override for that RetroAchievements game. `raden launch-mode --game-id <game-id>` reports the override when present, or the workspace default. If both are unset, RADen reports an unset preference.

`raden set-launch-mode clear --game-id <game-id>` removes the override so the game uses the workspace default. Without a game ID, `clear` removes the workspace default, and game overrides still apply. Full workspace backups preserve both choices. A future launch can use the preferred mode as its requested mode. The emulator supplies any observed mode.

### Save a game's achievement sets

`raden refresh-ra-game-sets <game-id>` requests one game's set catalog from RetroAchievements V2. It sends the saved device-local Web API key in the `X-API-Key` header. RADen records the source and the time the request began. If the refresh fails, RADen keeps the last complete catalog. Local subset choices stay saved when either a refresh or an import changes the list. [Upstream API tests](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/tests/Feature/Api/V2/AchievementSetsTest.php#L154-L191)

`raden import-ra-game-sets <capture-file>` accepts a captured `200` response from `/api/v2/games/<game-id>?include=achievementSets`. Save the response body in the following wrapper. The example uses synthetic IDs. [RetroAchievements game resource](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/app/Api/V2/Games/GameResource.php) [Upstream API tests](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/tests/Feature/Api/V2/AchievementSetsTest.php)

```json
{
  "formatVersion": 1,
  "gameId": 101,
  "statusCode": 200,
  "sourceUrl": "https://retroachievements.org/api/v2/games/101?include=achievementSets",
  "capturedAt": "2026-01-02T12:00:00Z",
  "response": {
    "data": {
      "type": "games",
      "id": "101",
      "relationships": {
        "achievementSets": { "data": [{ "type": "achievement-sets", "id": "91" }] }
      }
    },
    "included": [
      {
        "type": "achievement-sets",
        "id": "91",
        "attributes": {
          "title": null,
          "achievementsPublished": 3,
          "updatedAt": "2026-01-01T12:00:00Z",
          "types": [{ "gameId": 101, "type": "core" }]
        }
      }
    ]
  }
}
```

Each linked set needs one included resource and a type for the same game. RADen accepts one unpaged response with up to 64 sets and a limit of 256 KiB per response or capture file. If the response is incomplete, invalid, or older than the saved capture, RADen keeps the prior records. Reimporting the same file is safe. A newer complete response replaces the saved set list for that game. Full workspace backups retain the catalog. [JSON:API pagination](https://jsonapi.org/format/#fetching-pagination)

`raden ra-game-sets <game-id>` reads the saved catalog offline and shows whether it came from an offline capture or the Web API. RADen displays the upstream `core` value as Base and labels the `will_be_*` values as planned. A runtime observation is required to establish which sets loaded. [RetroAchievements set types](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/app/Platform/Enums/AchievementSetType.php)

Run `raden ra-copy-game-sets <copy-id> --system-id <system-id>` to read saved sets by scanned copy. If RADen has no current saved hash, use `raden identify-ra-copy` first. The command resolves the exact game through the saved game index. A listing page can describe compatible files for a different game, so RADen keeps the page result separate from the game that owns the hash. With `--json`, `ownership` gives the owner lookup result. A missing catalog returns `catalog: null`. A saved empty catalog has a source and an empty `sets` list. The command works offline and leaves launch choices unchanged.

### Save a local player goal

On Game, use **Play plan** with a selected saved profile. Choose a published achievement set and a finish goal. For Beat, also choose Casual or Hardcore. Complete uses Casual-inclusive unlocks and Master uses Hardcore. Select **Save finish goal**. Reopen the same Game to see the saved goal. If its set becomes unavailable, the plan still shows that goal and lets you choose another published set.

Run `raden ra-goal <game-id>` to read the selected account's goal. Choose a published set ID from `raden ra-game-sets <game-id>`. Use `raden ra-goal <game-id> beat <set-id> --mode casual` or choose `hardcore` for Beat. Use `complete <set-id>` for a Casual-inclusive completion goal or `master <set-id>` for a Hardcore mastery goal. Pass `--account <ULID>` before the goal action to use a different saved profile.

The goal belongs to the account, game and exact set. Its mode stays independent of the launch preference. If an updated catalog removes the set or marks it unavailable, RADen keeps the goal and reports the unavailable target. A later catalog that lists the same published set makes the target available again. You can also choose another set or run `raden ra-goal <game-id> clear`. Saving a goal records your intention. Milestone completion uses its own sourced progress.

### Read saved achievement details

Run `raden ra-achievement-progress <game-id> <achievement-id>` to read the earned dates captured by the existing game progress refresh. Add `--account <ULID>` to read a different saved profile, or `--json` to include the capture source and fingerprint. RADen checks the exact published ID in the account's saved response. The result distinguishes a missing detail snapshot, an achievement absent from the captured list, and a listed achievement with no reported unlock. The command reads the workspace without contacting RetroAchievements.

The single-achievement read includes the saved achievement type. RetroAchievements reports Progression, Win Condition, Missable, or no type. With `--json`, `no_type` records an explicit upstream null. The `achievementType` value is null when the saved capture omits typing or reports an unsupported value. A complete refresh saves the type with the dates from the same response. The type alone leaves overall goal and award status open.

Run `raden ra-achievement-progress-page <game-id>` to browse the saved achievement IDs in order. The default page has up to 50 entries. Use `--page-size <1–100>` to change the page size, or `--account <ULID>` to choose a different saved account. Add the previous page's `--cursor <CURSOR>` to continue. With `--json`, a captured page includes the source, each achievement’s ID, saved title, saved type and reported dates, and `nextCursor` when another page exists. The single-achievement command reads the same saved title and type. Older captures can still show the ID and dates when the title or type is unavailable. A refresh with a missing or invalid achievement title leaves the previous capture available. A captured empty list returns an empty page. A missing or summary-only capture returns `snapshot_unavailable`. If the selected account, game, or saved capture no longer matches the cursor, RADen returns `snapshot_changed`. Start again without a cursor. Paging reads the workspace offline.

Open **Saved achievements** under the game's saved progress in the desktop app. Each page shows the selected account’s published achievement IDs, titles, types and reported dates from the capture that supplied the displayed totals. **No type** means the source explicitly reported no type. **Type unavailable** means the capture did not report a recognized type. If the capture changes, **Reload saved achievements** reads the local summary and starts paging again. Summary-only progress can still show game totals and awards. **Refresh progress** is the separate action that contacts RetroAchievements. [Official progress response](https://github.com/RetroAchievements/RAWeb/blob/ebf936b93ee08481da0ced9c1beb4f2cc34a0cc7/public/API/API_GetGameInfoAndUserProgress.php)

On Game, turn on **Casual to Hardcore** to find saved unlocks that have an earned date and no Hardcore date. Each page comes from the filtered capture. Changing the filter starts at the first page. The filter stays selected when you return to this Game page with Back. In RADen, add `--casual-to-hardcore` to `ra-achievement-progress-page` and keep that option when continuing with a cursor.

The read keeps the source's earned timestamp and optional Hardcore timestamp. A newer complete response replaces the captured achievement list. A failed, malformed or incomplete refresh leaves usable details in place. Workspaces with older summary-only captures can refresh to add details. [RetroAchievements response implementation](https://github.com/RetroAchievements/RAWeb/blob/ebf936b93ee08481da0ced9c1beb4f2cc34a0cc7/public/API/API_GetGameInfoAndUserProgress.php)

In Library, **Achievement sets** shows the saved set names, types and published counts for a game matched in the saved index. You can read this catalog without choosing a progress profile. Select **Refresh sets** to use the device's RetroAchievements Web API key. If the refresh fails, the saved catalog stays visible with its capture date and source. These counts describe published achievements. The emulator session establishes which sets it loaded.

### Remember achievement subset choices

Use `raden ra-subset-default <account-ulid> include` to include Bonus sets by default for a saved profile in this workspace. Use `exclude` to leave them out, or `clear` to remove the default. Run the command without the last argument to read the saved default.

Use `raden ra-subset-choice <account-ulid> <game-id> <set-id> include` or `exclude` for a Bonus or Challenge set in the saved catalog. A game override takes precedence over the account default. A Challenge set requires an explicit `include` for that game and set. Use `clear` to remove the game override, or omit the last argument to read it. [RetroAchievements multiset and subset types](https://docs.retroachievements.org/guidelines/content/subsets.html)

If a later capture removes the set or changes its type, RADen keeps the saved choice. RADen applies the saved choice to the local preference again when the game catalog lists the set as Bonus or Challenge. Specialty and Exclusive sets depend on the selected game copy and its hash. Full workspace backups include the defaults and game overrides. These preferences apply within RAbbitDen. The emulator reports which sets it loads.

### Inspect a RetroArch installation

Select the RetroArch executable, a Libretro core file, and its matching `.info` file. Use files from an installation you trust. Run `raden inspect-retroarch --executable <path> --core <path> --core-info <path>`. The command runs the selected executable with `--version`. [RetroArch downloads](https://www.retroarch.com/platforms.html) · [Libretro command-line guide](https://docs.libretro.com/guides/cli-intro/)

RADen reports the host platform, the version the executable gives, and the SHA-256 of each selected file. Core name, system, and extensions come from the `.info` declaration. The command reads up to 128 MiB per binary and 64 KiB of metadata. It allows up to 5 seconds for the version check. Inspection runs without a library workspace.

The report includes the Git revision when the executable provides it. Use `--json` to see the executable's reported word size as well. Core loading, game initialization, and RetroAchievements tracking need observations from a launch of the selected game.

### Review a multi-disc playlist

An M3U playlist lists a game's disc files in order. Scan the folder with `raden scan`. Find the playlist's copy ID with `raden library-page --query <playlist-name> --json`. Run `raden inspect-disc-playlist <copy-id>` to review the references. [Libretro disc images guide](https://docs.libretro.com/guides/disc-images/#multi-disc-games-and-m3u)

In the desktop Library, open the scanned M3U and select **Review playlist** in file details. It shows the disc order and the last scanned state of each reference. Rescan the folder before reviewing a changed playlist.

In desktop Library, select **Verify disc files** to compare each indexed playlist member with its saved SHA-256. The report distinguishes matching, changed and unreadable disc files from their last-scan status. This action checks the files directly named in the playlist.

Run `raden export-disc-playlist <new-file.m3u> <copy-id>...` to write a playlist from 1 to 64 scanned CUE, GDI, TOC or CHD copies. Give the copy IDs in disc order. Choose a new path inside their registered folder, either beside the discs or in a parent shared by all of them. RADen verifies the selected file fingerprints and writes relative references. It preserves any existing destination. Rescan the folder to add the new playlist to the library and use `raden inspect-disc-playlist <playlist-id> --verify-tracks` to check the track dependencies.

Use a UTF-8 M3U file of 64 KiB or less, with one CUE, GDI, TOC or CHD path per line and up to 64 discs. RADen skips blank lines and comments that start with `#`. Use relative paths to files beside the playlist or in its subfolders. RADen accepts forward slashes and Windows backslashes as path separators. Match the spelling, case, and spaces of each file in the saved inventory for the same registered folder.

RADen shows the copy ID and stored fingerprint for each indexed member. It reports whether the inventory records the copy as present or missing. It also identifies unindexed references, unsupported formats, and unusable paths. If the playlist changes, rescan its folder before reviewing it again.

By default, RADen verifies the playlist's bytes and reports the saved inventory. Add `--verify-members` to compare each indexed CUE, GDI, TOC or CHD file with its saved SHA-256. RADen reads each indexed path once in fixed-size chunks. The report adds a current result of `verified`, `changed`, or `unavailable` beside the saved status. Missing or unreadable files report `unavailable`. The check preserves the inventory. For CHD, it hashes the compressed file as stored. For CUE, GDI and TOC, it hashes the descriptor itself.

Use `--verify-tracks` to check the members, the files named by verified CUE, GDI or TOC descriptors, and the declared headers of verified CHD v5 images. RADen captures each CHD header during its stored-file fingerprint check and shows the standalone or parent requirement. It reviews each copy once even if several disc entries use it. JSON lists `trackReviews` by copy ID. A changed or missing track appears beside its descriptor. An invalid descriptor or CHD header is reported beside that disc, and the review continues with other discs. Parent lookup, emulator loading, disc swaps, and RetroAchievements compatibility require separate evidence.

Run `raden inspect-disc-cue <copy-id>` with a scanned CUE sheet's copy ID to review its `FILE` declarations in order. Use UTF-8 and list up to 64 files beside the sheet or in its subfolders. Quote filenames with spaces. The review recognizes `BINARY`, `MOTOROLA`, `WAVE`, `AIFF`, and `MP3` declarations and looks up the paths in the same registered folder's inventory.

In desktop Library, open the scanned file and select **Review CUE sheet**. The review shows ordered file references from the last scan, declared tracks and index times, and the line numbers of invalid track or index declarations. Rescan a changed sheet before reviewing it again.

Select **Verify track files** to compare each indexed track with the SHA-256 saved by the scan. The app shows whether the current bytes match, changed, or could not be read. The last-scan file status stays visible beside the verification result. Rescan any new files before verifying them.

Each file lists its declared tracks in order, with track numbers, modes and file-relative index times. RADen reports an invalid or misplaced TRACK or INDEX line beside the file results. M3U `--verify-tracks` includes the same details for verified CUE sheets.

Add `--verify-files` to compare each indexed file's current bytes with its saved SHA-256, including compressed MP3 tracks. The report uses the same verification results as the playlist command and preserves the inventory. Audio decoding, sector layout, and emulator loading require separate verification.

Run `raden inspect-disc-gdi <copy-id>` to review a scanned Dreamcast GDI file and its ordered track references. Save the descriptor as UTF-8. The first line declares 1 to 99 tracks. Each track row contains its number, start sector, track type, sector size, filename, and offset. Use paired single or double quotes around filenames with spaces. Use track paths beside the descriptor or in its subfolders. RADen recognizes 2352-byte audio sectors and 2048- or 2352-byte data sectors. [MAME GDI reader](https://github.com/mamedev/mame/blob/mame0276/src/lib/util/cdrom.cpp)

In desktop Library, open the scanned file and select **Review GDI file**. The review lists each declared track and its file status from the last scan. It also shows the track type, bytes per sector, start sector and file offset. Rescan a changed GDI file before reviewing it again. Choose **Verify track files** to compare the current indexed track bytes with their last scanned SHA-256. Each checked track shows its result beside the inventory status.

Add `--verify-files` to compare each indexed track file's full SHA-256 with the saved fingerprint. For an exact match, RADen reports the number of complete sectors after the declared byte offset and any trailing bytes. An offset past the end of the file and a track with less than one whole sector have distinct results. M3U `--verify-tracks` shows the same check. This covers the file extent of each track. Full disc geometry, track decoding and equivalence with a compressed CHD require separate evidence. [Flycast GDI offset handling](https://github.com/flyinghead/flycast/blob/fa00daa9a954e9c78ed0213d77c8296b8ce76c76/core/imgread/gdi.cpp#L132-L141)

Run `raden inspect-disc-toc <copy-id>` to review a scanned cdrdao TOC. The report lists declared tracks in order, with their number, mode and optional subchannel mode. It resolves quoted DATAFILE, AUDIOFILE and FILE paths beside the TOC or in its subfolders. Paths are matched in the saved inventory for the same registered folder. The report identifies misplaced or malformed file references and reports FIFO and standard input as unsupported. It describes file relationships and leaves generated sections, offsets and track lengths to the disc reader. [cdrdao TOC file syntax](https://github.com/cdrdao/cdrdao/blob/7a57ad32993cda11a0fa55c97d5b81e82b508b93/dao/cdrdao.man)

In desktop Library, open the scanned TOC and select **Review TOC file** to see the ordered tracks, referenced files and any source issues. Select **Verify track files** to compare current indexed files with their last scanned SHA-256. Rescan a changed TOC before reviewing it again.

Add `--verify-files` to check each indexed dependency against its saved SHA-256 and report whether the bytes are verified, changed or unavailable. RADen preserves the source files and inventory. An M3U review with `--verify-tracks` includes the same TOC results. Disc sector layout and emulator playback require separate evidence.

Run `raden inspect-disc-pbp <copy-id>` to review the declared disc order in a PSXPackager-style PlayStation PBP. RADen checks the complete stored file against the saved SHA-256 and inspects section and disc offsets from a private temporary copy. The copy requires temporary space equal to the stored file size. The report gives each disc header's absolute byte offset in order. It checks the single-disc header or the multi-disc table used by PSXPackager and verifies that every declared track record fits within its disc's header. Decoding, RetroAchievements compatibility, and disc swaps require separate evidence. [PSXPackager PBP reader](https://github.com/RupertAvery/PSXPackager/blob/v1.8.0/Popstation/Pbp/PbpReader.cs)

Run `raden inspect-disc-chd <copy-id>` to review a scanned CHD v5 image. RADen verifies the complete stored file against its saved SHA-256 in bounded chunks and checks the header's declared geometry and table offsets. The result reports logical size, hunk and unit sizes, compression tags and the declared overall and data SHA-1 values. It shows whether the header describes a standalone image or requires a parent CHD with a specific SHA-1. Decoded content and any required parent need separate verification before launch. [MAME CHD v5 format handling](https://github.com/mamedev/mame/blob/mame0251/src/lib/util/chd.cpp#L1891-L1921)

In desktop Library, open a scanned PBP and choose **Review PlayStation disc layout** to list its declared disc headers in order. Rescan before reviewing a changed package. The review needs temporary free space equal to the stored file size. PSP homebrew uses the separate PPSSPP action.

In desktop Library, open a scanned CHD and select **Review CHD header**. The app checks the file against the last scanned SHA-256 and displays its declared geometry, compression and parent SHA-1, if present. Rescan the folder before reviewing a changed file.

If that header requires a parent, select **Compare parent CHD** and choose a scanned CHD in the same registered Library folder. The app rechecks both files and reports whether the candidate’s declared SHA-1 matches, differs, or is missing.

Add `--parent-copy <copy-id>` to select a second scanned CHD v5 image. RADen verifies both stored files and compares the first header's required parent SHA-1 with the second header's declared overall SHA-1. The report includes both copies and reports whether the declarations match, differ, are missing from the candidate, or are unnecessary because the first image declares no parent. This comparison checks the direct header relationship. Decoding, any further parent dependencies, and launch need separate verification.

You can use the playlist's copy ID when saving a manual snapshot for the game. The snapshot records the playlist fingerprint and the file that you select. Memory card format and emulator save directory remain unknown.

### Save a local snapshot

A snapshot is a saved copy of a file. Run `raden save-snapshot <copy-id> <save-file>` to save one local file in the workspace. Use the copy ID from `raden library --json`. Select a regular file of 8 MiB or less.

RADen records the snapshot ID, file name, time, byte count, and SHA-256 fingerprint. It also records the library copy and its last saved file fingerprint. The account, emulator, mode, and save format are unknown for this manual selection.

Run `raden save-snapshots <copy-id>` to list the newest 50 snapshots. If the result includes `nextBefore`, pass its value to `--before` to read the next page. Use `raden compare-save-snapshot <snapshot-id> <file>` to compare a selected file with verified saved bytes. Run `raden compare-save-snapshots <first-id> <second-id>` to verify and compare two stored snapshots without exporting files. It reports byte equality and whether the recorded copy ID and fingerprint agree. An emulator still needs to load a save to establish compatibility.

Run `raden restore-save-snapshot <snapshot-id> <new-file>` to write a separate file. Choose an existing folder and an unused name. RADen checks the saved and staged bytes before it publishes the file. If another file already uses that path, RADen leaves it intact. A matching fingerprint establishes byte integrity. An emulator must load the file to establish that the save works.

Save the JSON from `raden restore-save-snapshot <snapshot-id> <new-file> --json` with the exported file. On another device, run `raden verify-restored-save <receipt.json> <save-file>`. This checks the received size and SHA-256 without opening a workspace. The received file can have a different name or path. A mismatch exits nonzero and leaves both files in place. Use a receipt from a source you trust. Verify playability in the intended emulator.

Use `raden copy-restored-save <receipt.json> <received-save> <new-destination> --json` to publish a checked copy on the receiving device. Choose an unused filename in an existing folder. RADen verifies the received save and the staged copy, then publishes it in the chosen folder. The returned JSON receipt keeps the original snapshot ID and records the new destination. Verify that copy again with the new receipt if you move it. Existing saves and the received files stay intact. Automatic synchronization and emulator loading use separate checks.

The live workspace and its backups contain the saved file bytes. Use a workspace and backup folder that other users cannot read. On Unix, RADen refuses to store snapshots in a shared workspace. If the workspace is shared, restore a backup into your private directory before saving snapshots.

Restoring a workspace also restores its snapshots. Use `restore-save-snapshot` to write a file from a restored record.

### Local workspace backup

In the desktop application, open **Recovery** and select **Save backup**. To restore, choose a backup and an unused folder or channel. Select **Review restore** to check the contents and destination. If the review is ready, select **Restore workspace**. The desktop and RADen use the same backup checks. The desktop uses the system file and folder pickers.

`raden backup-workspace <new-file>` takes a consistent SQLite snapshot from an existing workspace without migrating it or changing its journal mode. The source workspace can keep scanning. Backup, diagnostics, and startup read the workspace marker through SQLite so existing connections retain their Unix file locks. SQLite can create its usual WAL bookkeeping files while reading a workspace. The core discards unfinished staging rows from the copy and marks a copied running attempt interrupted or cancelled. The backup retains published records, logical IDs, and scan history, including device-local source paths. On Unix, the temporary directory starts with owner-only access. On Windows, choose a destination folder with the access permissions you want the backup and its temporary files to inherit. [SQLite advisory file locks](https://sqlite.org/howtocorrupt.html#posix_advisory_locks_canceled_by_a_separate_thread_doing_close_)

`raden inspect-backup <file>` opens a standalone backup read-only and reports its format, workspace schema, and inventory counts. This build accepts format 1 with its exact schema objects and SQLx migration records. SQLite checks data and referential integrity before the core accepts the file. The core also reads every saved scan attempt and report in batches of up to 200. An unreadable record stops backup inspection and restore. Restore review also checks that the private staged copy has the supported read and write versions for a standalone rollback journal. Opening the backup as a live workspace fails before SQLite switches journal mode. Use an unused destination outside the reserved workspace files and avoid filenames that end in `-wal`, `-shm`, `-journal`, `-scan-lock`, or `-schema-lock`. A process interrupted before publication can leave a temporary directory beside the requested path.

Use `raden preview-restore <file> <separate-existing-directory>` to verify the backup, see the inventory counts and destination, and check for conflicts. A ready preview prints a fingerprint for the exact backup and directory. Pass it to `raden restore-workspace <file> <same-directory> --fingerprint <fingerprint>`. Restore checks write access when it stages the copy. It publishes a new workspace only if the fingerprint still matches and the destination has no database or sidecar files. The backup and any existing workspace remain available.

Open the recovered inventory with `raden --data-dir <same-directory> library`. Restore keeps saved root and entry IDs, pending portable copy identities, and scan history. Its saved paths and availability come from the last completed scan. Rescan or rebind folders to verify current access. This local operation supports backups from the same operating system and the current schema.

#### Portable desktop library export and binding

Run `raden --data-dir <workspace> export-library <new-file>` or select an existing channel with `--channel`. Format 1 stores desktop folder IDs and copy IDs with their paths relative to those folders. It keeps IDs for previously seen copies that are currently missing. It excludes absolute paths, provider roots and grants, credentials, file bytes, fingerprints, presence, and scan history. Relative filenames can contain private information.

Run `raden inspect-library-export <file>` to verify the standalone SQLite file and list up to 64 folder IDs with their copy counts. Use `--root <folder-id>` to see that folder's relative copy paths. Pass `--after <id>` to continue either list from its printed cursor. Export reads one committed workspace snapshot in batches and publishes to an unused path with no SQLite sidecars. Inspection verifies the format and its records without opening a workspace.

Pass a folder ID from the export and the directory chosen on this computer to `raden --data-dir <workspace> bind-library-root <file> <folder-id> <local-directory>`. Binding checks the local directory and stores the folder and its copy identities in one transaction. It refuses a folder path, folder ID, or copy ID already in the workspace and leaves earlier inventory intact. Run `raden --data-dir <workspace> refresh-root <folder-id>` to read the files. A scan reuses a pending copy ID when the relative path matches exactly, including case. File bytes, fingerprints, and presence come from this computer. A copy that the scan has never read stays pending and does not appear in observed file counts. A later scan can recover its ID when the file appears. Re-export and workspace backups retain pending identities.

The current binding command operates on one desktop folder at a time. The ordinary scan owns file enumeration, progress, cancellation, and restart. This portable binding does not verify provider access, compatibility, or launch readiness. Pass the fingerprint from `inspect-library-export` with `--fingerprint` to tie subsequent reviews and binding to those saved identities. Recovery does this automatically and asks users to select the export again if its contents changed.

In Desktop Recovery, open **Transfer folder records**. **Export folder records** saves the current folder identities through the system picker. Select **Choose library export** to review another file, choose a folder ID, and expand **Review saved paths** to inspect its relative filenames. Select **Choose local folder**, then **Bind folder**. **Open bound folder** opens that folder in Library, where **Rescan** establishes its current files. The desktop reads bounded pages and uses the same transfer and binding rules as RADen.

#### Adopt a workspace into stable or preview

Back up a bootstrap workspace with `raden --data-dir <bootstrap-directory> backup-workspace <new-file>`. For an existing channel, use `raden --channel <source-channel> backup-workspace <new-file>`. Each command leaves the source available.

Run `raden preview-restore <file> --to-channel <stable-or-preview>`. The preview shows the selected channel, database path, backup origin, and inventory counts. It leaves the destination untouched. If the preview is ready, run `raden restore-workspace <file> --to-channel <same-channel> --fingerprint <fingerprint>`. Restore can create the target directory. It refuses existing workspace files and paths that share another channel's directory. It also refuses a fingerprint for another channel or a changed directory.

Open the new inventory with `raden --channel <same-channel> library` or the matching desktop application. The transfer keeps root IDs, entry IDs, and scan history. It copies local inventory paths, so rescan or rebind them before relying on access. It leaves the source backup, the other channel, configuration, and cache in place. [Channel isolation and transfer](https://github.com/boburning/rabbitden/issues/39)

#### Workspace update and recovery directions

A workspace schema is the database layout recorded by its migrations. A migration updates that layout. Use these rules for the current pre-release builds.

| Move                                                                 | What the build supports                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Open a live workspace with a recognized layout                       | The build checks its migration records and layout. If the layout matches an earlier schema it supports, it applies the remaining migrations in order.                                                                                                                                   |
| Open a live workspace with an unknown migration or mismatched layout | The build refuses to open the workspace and preserves the stored records. If another build applied the latest migration, use that build.                                                                                                                                                |
| Restore a whole-workspace backup                                     | Use a build that matches the backup's schema and format. Run it on the operating system that created the backup. Stable and preview can exchange a reviewed backup under those conditions. If the destination is occupied, replacement also requires the same schema in that workspace. |
| Transfer desktop folder identities between builds                    | Use a portable library export when both builds support its format. Bind the saved identity to a folder on the destination device. Rescan the folder.                                                                                                                                    |

Before an update, let active work finish. Close the application and any RADen processes that use that workspace. Save a backup with the outgoing build. Keep that backup and the outgoing build. In the newer build, open Library in the same channel or run `raden --channel <same-channel> library`.

If an update stops during a migration, reopen the workspace with the intended newer build. SQLite rolls back an unfinished transaction. RAbbitDen checks the committed layout before it continues. If the build reports damaged data or mismatched migrations, keep those workspace files. Recover separately from the saved backup.

If you need the outgoing build again, use it to preview and restore the pre-update backup to a separate directory. Open that directory with `raden --data-dir <recovery-directory> library` from the outgoing build. Keep the updated workspace available for work saved after the backup.

[Issue #10](https://github.com/boburning/rabbitden/issues/10) tracks restore preview, destination backup, undo, portable adoption, and diagnostic export. The local format uses [SQLite VACUUM INTO](https://www.sqlite.org/lang_vacuum.html#vacuuminto) and [SQLite's format marker](https://www.sqlite.org/fileformat.html#application_id).

If the selected destination is occupied and its workspace uses the current schema, restore review can compare saved folder and file records with the last committed destination inventory. The desktop and `raden preview-restore` report what exists only in the backup, what exists only in the destination, and which matching records changed. Counts match logical IDs. Updated locations, file fingerprints and saved presence count as changes. Scan timestamps and history are outside this comparison. Review reads the destination through SQLite and leaves its stored records intact. SQLite can update its WAL coordination files while taking a read snapshot. **Restore workspace** and `raden restore-workspace` apply to an unused destination. [SQLite read-only WAL behavior](https://sqlite.org/wal.html#read_only_databases)

Set `RABBITDEN_NATIVE_RESTORE_CAPTURES` to a local directory to capture occupied restore reviews during the Linux native smoke test. Set `RABBITDEN_NATIVE_RA_CAPTURES` to save desktop and compact captures of the selected file check.

When an occupied restore review shows an inventory comparison, **Back up destination** saves the current contents of that workspace through the standard backup operation. Choose a new backup filename in the save dialog. The core checks the reviewed database path again and refuses a redirected database. On Unix, named channel alias checks read file metadata to preserve live SQLite locks. In RADen, use `backup-workspace` with the occupied workspace's explicit directory or channel.

In Desktop Recovery, save the destination backup or select it with **Choose destination backup**. Select **Review replacement** to check both archives and the current workspace, then **Replace workspace** to apply that review. Keep both backup files. Select **Undo a replacement** to review and restore the prior workspace. Recovery fills the two paths when you switch from a completed replacement. On reopening, choose the previous and installed backups explicitly. The same shared core limits replacement and undo in RADen and the desktop.

#### Review and replace an occupied workspace with RADen

Keep-both restore is available when you need both workspaces openable. To replace the data in an occupied workspace, first save its current backup with `raden --data-dir <destination> backup-workspace <new-destination-backup>`. For a named channel, use `--channel <channel>` instead of `--data-dir`.

Run `raden preview-replace <incoming-backup> <destination> --preserved-backup <destination-backup>`. Review the folder, file, and pending copy differences. To apply the review, run `raden replace-workspace` with the same arguments and add `--fingerprint <fingerprint>`. To replace a named channel, use `--to-channel <channel>` instead of passing a destination directory to the two replacement commands.

Replacement checks that the occupied database still matches its saved backup, including scan history and pending copy identities. Use ordinary backup files outside the destination's SQLite coordination paths. The command refuses linked workspace files and backups with unfinished scan state. SQLite publishes the incoming data in one transaction, keeps existing readers consistent, and advances the inventory revision. The command leaves both backups and original game files in place. It restores the backup's verified play records. Sessions already open when replacement or undo finishes cannot change those records. Open the replacement and rescan or rebind its saved folders before relying on current access.

#### Undo the latest occupied replacement

Keep the backup saved from the previous destination and the incoming backup installed by the replacement. Run `raden preview-undo-replacement <previous-destination-backup> <destination> --installed-backup <installed-backup>`. To apply, run `raden undo-replacement` with the same arguments and add `--fingerprint <fingerprint>`. For a named channel, use `--to-channel <channel>` in place of the destination directory.

The current schema records the two backup digests and the revision committed by replacement. Undo requires that record, the two original backup files, and matching current workspace contents. A later scan, binding, provider observation, or other change can block undo. RADen leaves that work in place. Restore the previous backup into an unused workspace to keep both states. A successful undo records a new inventory revision and clears the undo record. Undo applies to replacements recorded by the current schema.

### Opening a workspace during an upgrade

RADen and the desktop read the existing SQLite schema before they open the database for migrations. Both use the shared core. The core can upgrade a database with a complete sequence of known migrations. It rejects unknown versions, missing or altered migration records, and unexpected tables or indexes. On refusal, it keeps the committed database and its journal mode. SQLite can create bookkeeping files beside a workspace that already uses a write-ahead log (WAL).

If SQLite reports that an interrupted transaction blocks read-only access, the core lets SQLite restore the last committed state first. SQLite can rewrite pages and remove the rollback journal during recovery. The core reads the recovered schema again before it starts migrations or changes journal mode. [SQLite rollback journals](https://www.sqlite.org/lockingv3.html#the_rollback_journal)

Before an upgrade, the core runs SQLite's quick check for data damage. SQLx commits each migration with its record of completion. If a process stops during a migration, SQLite rolls back that migration. A later open can resume from the last committed migration. Ordinary opens read the schema and migration records. They do not run the quick check across all inventory rows. General repair, channel transfer, and release upgrade checks remain in [#10](https://github.com/boburning/rabbitden/issues/10) and [#39](https://github.com/boburning/rabbitden/issues/39).

### Redacted diagnostic export

Run `raden diagnostics` to preview build and platform facts. Choose the groups with `--include runtime,inventory,scan-jobs`. Inventory and scan-job groups show counts. They report an absent workspace as unavailable and use a stable error code if the workspace could not be read. The command reads committed data without creating or migrating the database. SQLite can create or update its usual bookkeeping files beside an existing WAL database. The report excludes environment values, credentials, paths, file names, raw error messages, report text, and account details. [SQLite read-only databases](https://www.sqlite.org/wal.html#read_only_databases)

Review the JSON and its fingerprint. Run the same command with `--output <new-file> --fingerprint <fingerprint>` to save exactly the reviewed report. If selected counts change, generate a new preview. A diagnostic export writes locally, refuses workspace filenames and existing destinations, and never submits the report. Share the file only by a separate action of your choosing.

If a custom database is absent, save the diagnostic file in a different folder. When the selected database uses the standard `library.sqlite3` name, an ASCII report filename can share its folder. This protects database names that the filesystem might treat as aliases.

### Generated contracts

```sh
vp run contracts:generate
cargo run --locked -p rabbitden-core --features bindings --example export_contracts -- --check
vp run contracts:native
vp run check:native-contracts
vp run test:native
```

Specta generates the core's shared types only when the optional `bindings` feature is selected. Normal core/CLI builds have no Specta or Tauri dependency. The standalone core exporter enables type derivation; Specta's `function` feature and its `paste` dependency are needed only by the desktop command registry. The native tauri-specta exporter uses the same `command_builder` registry as actual Tauri dispatch and generates command names, arguments, and typed result/error contracts. The desktop `bindings` feature enables `specta-typescript` and `tauri-specta/typescript`; normal desktop builds retain the command registry without the exporter dependency. The frontend translates expected errors centrally into `ApplicationError`, while keeping transport failures separate. Native binding generation opens no window, but still compiles native dependencies and needs the corresponding host prerequisites. The portable aggregate checks core contract drift; the native contract check and MockRuntime IPC tests are separate explicit commands. The dialog plugin is enabled only for the desktop runtime feature, not the headless bindings/test path. Do not hand-maintain generated IPC declarations. The registry also generates `scan-progress-changed` events for persisted-job refresh; actual WebView event and lifecycle behavior retains its own native qualification.

### SQLx checked queries and offline metadata

The committed query metadata and migrations are checked together. Prepare/check commands create a disposable database, apply the tracked migrations, validate the installed CLI version against `Cargo.lock`, and isolate database environment variables to their child processes. They do not modify a personal library database.

```sh
vp run db:provision
vp run db:prepare
vp run db:check
```

`prepare` regenerates the checked query metadata after an intentional schema/query change. Review the resulting diff. `check` detects drift without accepting it. Ordinary offline compilation uses the committed metadata; it does not need a running database service. Query macros supplement rather than replace behavior, migration, and recovery tests.

The selected SQLx CLI **0.9.1** needs the repository's reviewed tool lockfile. Its published historical lock resolves an older bundled SQLite, so do not replace this process with a blind upstream `cargo install --locked`. The [provisioner](../scripts/provision-sqlx-cli.ts) reads the [tool provenance record](../tooling/sqlx-cli/provisioning.json), verifies both the official archive and [reviewed lock](../tooling/sqlx-cli/Cargo.lock) before extraction/build, and installs the unchanged upstream source into ignored `target/sqlx-cli`. It uses Node's built-in download/hash facilities, `tar`, and Cargo with locked SQLite-only features. No global installation or PATH edit is needed.

To reuse an already-downloaded official crate archive, with the same checksum validation:

```sh
vp run db:provision --archive /path/to/sqlx-cli-0.9.1.crate
```

Cargo still needs the selected toolchain and dependency downloads or a populated local cache. The checker requires the local executable and its matching provisioning receipt, verifies the current reviewed lock checksum and application SQLx version, and invokes that exact executable. A missing/stale installation fails with the `db:provision` command instead of falling back to an unverified global tool. Git attributes preserve LF bytes for the checksum-verified tool lock on Windows checkouts.

The CLI's upstream Chrono maintenance advisory is recorded as a development-tool issue in the provenance file; it is not part of the application dependency graph. Recheck both app and tool graphs on upgrades and update the lock/checksum together. The earlier [installation and migration smoke](verification/sqlx-cli-2026-12-02.json) and [bootstrap record](verification/2026-12-02-bootstrap.json) retain their historical tool resolution; subsequent cleanup evidence belongs to [implementation status](IMPLEMENTATION-STATUS.md) and [#36](https://github.com/boburning/rabbitden/issues/36).

### Repository-version Storybook guidance

Read the installed Storybook's project-specific instructions before adding component/stories or changing its configuration:

```sh
vp -C apps/desktop exec storybook skills component-docs
vp -C apps/desktop exec storybook skills write-stories
vp -C apps/desktop exec storybook skills test-stories
vp -C apps/desktop exec storybook skills setup
```

The dependency-use audit executed `component-docs` and `write-stories` against locked Storybook 11.0.1 and received project-specific React/Vite guidance. These commands read guidance from the installed package and do not require global/repository skill installation, another MCP service, a paid account or a runtime dependency. Keep the repository's typed fixture client, Vite+ test owner and focused-test policy when applying upstream guidance. [Official agent guidance](https://storybook.js.org/docs/ai/connect) describes the supported CLI route.

Storybook 11's Vitest addon applies project and addon preview annotations automatically. Do not reintroduce a Vitest setup file calling `setProjectAnnotations` for these stories. Custom preview behavior belongs in `.storybook/preview.ts`. The first actual hosted browser run exposed the obsolete duplicate setup; the correction follows the official [migration guide](https://storybook.js.org/docs/releases/migration-guide) and the installed addon's setup/template behavior.

The version-matched `@storybook/addon-a11y` runs axe checks through the existing Vitest addon. The shared preview sets `parameters.a11y.test: 'error'`, so violations fail `vp run test:stories` and the existing frontend CI job. Keep the default document-body scope so portaled Sheet content is included. The addon checks the rendered state after a story's interactions. Give an intermediate state its own story when it needs coverage, such as an open Sheet that another scenario closes. Fix violations in the shared UI owner. Any rule exception needs a narrow scope and a documented reason.

Axe marks checks it cannot decide as incomplete. These results need manual review and do not fail CI. Keep keyboard/focus assertions and native screen-reader or input qualification alongside the automated checks. [Storybook accessibility testing](https://storybook.js.org/docs/writing-tests/accessibility-testing)

### Modern Web Guidance

Read [FRONTEND-GUIDANCE.md](FRONTEND-GUIDANCE.md) before changing an interaction or adopting a newer platform feature. Use the pinned local tools:

```sh
vp run guidance:search "accessible responsive table"
vp run guidance:read "responsive-table,spinner,dialog"
```

These package scripts use Vite Task's [portable environment prefix](https://viteplus.dev/guide/run#environment-variable-prefixes) to force `DISABLE_TELEMETRY=1`, even if the calling environment supplies another value. Vite+'s project-local `vpx` runs the installed guidance binary and preserves arguments and failures across platforms; a missing binary is an error. Keep actual WebKit/WebView2/Android WebView targets in scope. Guidance retrieval does not install a global skill, start an updater, enable Origin Trials, or add an in-app agent.

When the guidance package, command wiring or environment prefix changes, check the affected command and its failure behavior. Routine application changes do not run the two guidance `--help` commands in CI.

## Testing standard

Add a test when it supplies meaningful evidence about behavior or failure beyond existing coverage. Choose the smallest scope that can faithfully expose the defect. The test name, setup and assertions should explain the risk and expected result. Use the existing PR description for any less obvious decision.

### Choose the owner and evidence

| Contract                                                                     | Preferred test boundary                                                   |
| ---------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| Hashes, formats, malformed input and resource limits                         | Focused Rust tests in the owning module                                   |
| Transactions, migrations and publication                                     | Core integration with real SQLite and the production schema               |
| Process interruption, retained state and retry                               | File-backed workspace and a fresh process where the contract requires one |
| CLI parsing, native command wiring and serialization                         | Representative checks through the actual adapter                          |
| Pending, stale and failed UI reads, paging and keyboard recovery             | Existing frontend and Storybook tests                                     |
| Pickers, provider descriptors, retained grants, native loading and packaging | The actual application on the affected platform                           |

Keep deep cases with their behavior owner. Add another layer when it catches a distinct integration failure. A mocked `invoke` response establishes JavaScript handling, not Rust serialization. An in-memory database cannot establish process-crash recovery. A feasibility APK establishes only its own implementation and production components it executes. Retain explicit qualification for the shipped path.

### Write useful assertions

- Assert observable results and preserved state. Keep exact checks for original bytes, independent golden hashes, structured errors, permissions and publication. For a consequential failure, check the relevant unchanged data, absence of invalid output and promised recovery.
- Let incidental prose, CSS classes, helper calls, version strings and progress-event counts change. Keep exact versions when compatibility or stale provenance is the contract. Match job identity, valid transitions and terminal state within a deadline instead of prescribing every intermediate notification.
- Use independent expected results. Do not calculate an expected answer with the production implementation or duplicate its algorithm. Share simple fixture construction without hiding the action or expected result. A coherent behavior can require several assertions.
- Use roles, accessible names and scoped queries for UI interactions. Preserve required focus placement, containment, Escape behavior and focus return. Exact counts in a controlled fixture are useful. Changing live catalog totals and unrelated DOM order are not fixture contracts.
- Test our configuration, adaptation, patched behavior and deliberate compatibility requirements for dependencies. Avoid tests of upstream defaults that do not exercise application policy. Prefer real components when practical, and replace external boundaries only as needed to control a scenario.
- Use representative synthetic inputs and meaningful boundaries. Add format, platform or lifecycle combinations for a concrete interaction risk. Keep source games, saves, credentials and private libraries out of fixtures.

### Keep tests reliable and maintainable

Await observable conditions with bounded deadlines. Control response ordering or application-owned clocks when timing is the subject. Arbitrary sleeps and whole-test retries do not repair races. Isolate mutable caches, profiles, files and databases. Independent native scenarios should run after another scenario fails, with cleanup of their own sessions and processes.

For a regression, establish that the test rejects the defective behavior when practical, then verify the fix. A setup failure does not demonstrate that the assertion works. When an expectation fails, distinguish an implementation defect, an intended contract change, incidental coupling and an environment failure before changing it.

Consolidate overlapping scenarios while retaining their unique assertions. Delete tests that only echo mocks or implementation structure. Keep useful failure diagnostics and report a retry-pass as intermittent evidence. If a test is disabled, record the missing evidence and preserve the affected acceptance requirement.

Use coverage to locate unexamined risks. This project does not add a universal percentage target, test-count target, mandatory mutation-testing job or exhaustive matrix. Reuse the [existing CI selection and native qualification](#github-actions-checks), focused local feedback and independent review. Test value and execution frequency are separate decisions.

This standard applies the primary guidance reviewed on 2026-12-04: [Google's risk-driven testing](https://testing.googleblog.com/2014/05/testing-on-toilet-risk-driven-testing.html), [behavior and maintainability](https://abseil.io/resources/swe-book/html/ch12.html), [test doubles](https://abseil.io/resources/swe-book/html/ch13.html), [Android test selection](https://developer.android.com/training/testing/fundamentals/strategies), [SQLite failure testing](https://www.sqlite.org/testing.html), [Testing Library query priority](https://testing-library.com/docs/queries/about/), [Playwright assertions](https://playwright.dev/docs/test-assertions), and [W3C dialog interaction](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/). The project's coverage and execution choices follow its own risks and budget.

## GitHub Actions checks

The [CI workflow](../.github/workflows/ci.yml) runs on pull requests, pushes to `main`, and manual dispatch. It reads Rust, Node, pnpm and Vite+ versions from the repository's toolchain files and package metadata. Frontend and tooling jobs use the pinned [setup-vp action](https://viteplus.dev/guide/ci) for the JavaScript environment and frozen installs. Dependency-free selection, core bootstrap and final-result steps keep direct Node entry points. A conservative selector examines the complete PR change, including both sides of renames. Known inert documentation takes the short path; frontend, core, native, tooling and shared inputs select their consumers. Rust source changes select core and native checks, including both generated-contract drift checks. Rust manifests, Tauri configuration and other format-owned inputs also select tooling for repository-wide formatting. Changes to the generated TypeScript contracts also select frontend and tooling consumers. JavaScript dependency changes select frontend and tooling; hosted Rust checks use Cargo directly. The Android harness README uses the documentation checks. Known Android harness scripts and builds select tooling for formatting, while the separate Android workflows continue to select their own consumers. Unknown inputs select broad checks. Changes to the main CI workflow select all groups; selector/helper changes retain their selection tests and tooling checks. `main` and manual integration runs execute the full portable baseline and Linux native checks; the wider desktop matrix remains explicit.

Automatic CI and native runs cancel superseded revisions of the same PR or `main` branch. Both Android workflows also cancel superseded PR runs. Each manual dispatch has its own concurrency group, so neither automatic work nor another manual request can replace it. The newest `main` run keeps the full integration baseline: selecting only its last push's changed paths could omit changes from an earlier cancelled run. A cancelled run does not verify its commit; rely on the completed current integration result. [GitHub concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) owns this scheduling; no additional cancellation service is needed.

If the path list exceeds the process output buffer, the selector runs all checks. It discards the partial list. Other Git failures stop selection. Limits on batch size, page size, or output buffers must leave a way to process the full input, or report that the operation stopped.

| Check group                          | Executed checks and boundary                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Documentation and workflow selection | Maintained local links and the meaningful selection/result checks. No dependency install or application build is needed for a known inert documentation-only change. Normative or machine-consumed inputs retain their affected checks.                                                                                                                                                                                                                                                                                                        |
| Node tooling                         | Frozen root and isolated native-smoke pnpm installations through Vite+; formatting, typed lint and strict types for scripts/configuration/native smoke; SQLx reuse/recovery and native-driver ownership tests; existing Fallow architecture/unused gates when the frontend group is not selected. Known helper-only changes select this group without frontend/browser/native builds; SQLx script/provenance changes also select core checks. Unknown scripts retain the broad fallback. Type checking does not execute the real native smoke. |
| Portable core and contracts          | Rust formatting; reviewed SQLx CLI provisioning; disposable-schema/offline-metadata drift and offline compilation; `cargo test --locked` for default core/CLI/rcheevos wrapper members; Clippy with warnings denied; default-feature core/CLI dependency boundaries and their regression test; generated domain-contract drift; configured cargo-deny policy.                                                                                                                                                                                  |
| Frontend                             | Frozen pnpm installation through Vite+; high/critical production advisory gate; frontend formatting, typed lint and types; application-contract tests; Fallow architecture and unused-code gates; production build; existing Storybook/Vitest play tests in the lockfile's Playwright Chromium. Storybook telemetry is explicitly disabled.                                                                                                                                                                                                    |
| Native checks                        | The reusable native workflow checks generated native bindings, runs MockRuntime IPC tests, lints all native targets with default runtime and binding features, and compiles the default desktop runtime. Its ordinary call uses Linux; explicit full-platform execution also checks Windows and macOS ARM64. It does not launch a real window, exercise a device/emulator or create an installer.                                                                                                                                              |
| `Required`                           | Always-present aggregate for the selected work. Failure, cancellation, selection failure or an unexpectedly missing selected check cannot become success. Deliberately unnecessary jobs are accepted only according to the selector's result.                                                                                                                                                                                                                                                                                                  |

Manual CI dispatch can choose `windows-2025` for the existing Node-tooling job through `tooling_runner`; ordinary PR and `main` runs use Ubuntu. This checks the portable tooling on Windows without adding a standing matrix. CI sets `VP_GIT_HOOKS=0`, so that run does not exercise a Windows Git commit hook. The SQLx fixtures that require POSIX subprocesses retain their Ubuntu coverage.

Require the stable `Required` result in the `main` protection rule, rather than maintaining a separate protection entry for each conditional job. Preserve PR review and resolved discussion requirements, without forcing every branch to be up to date after unrelated merges. Workflow files define the checks; [GitHub's repository rules](https://github.com/boburning/rabbitden/rules) must actually enforce them. Do not infer active protection from this documentation alone.

**CI and `vp run check` share the SQLx schema/metadata gate.** CI invokes the same reviewed provisioner and checker as local work; a schema/query change still requires intentional `db:prepare` and review of its metadata diff. Dependency policy and Chromium stories also run in their selected hosted groups. The cargo-deny action is pinned by commit and maintained through Renovate's Actions manager; its reviewed v2.1.5 image contains cargo-deny 0.22.2.

The [native workflow](../.github/workflows/native.yml) can also be dispatched with `full-platforms` to exercise the declared `ubuntu-24.04`, `windows-2025`, and `macos-15` ARM64 matrix. It uses the official Linux native prerequisites and the same locked native commands as local work. The hosted runner owns APT mirrors, retries and download timeouts; its [upstream fix](https://github.com/actions/runner-images/pull/14643) replaced the need for repository mirror rewrites. An eight-minute timeout keeps slow prerequisite downloads from consuming the native job’s full time budget. Android storage/handoff, real WebView/window/dialog/permission tests, other target architectures, emulator sessions, and package installation/update remain separate acceptance with their actual evidence. A passing compile/MockRuntime matrix cannot complete those gates or F1. Expand or repeat native qualification for the changed platform contract, not every unrelated prose or presentation edit.

The workflows use public-repository standard hosted runners, read-only repository permissions, nonpersistent checkout credentials and commit-pinned actions. GitHub's [Actions billing documentation](https://docs.github.com/en/billing/concepts/product-billing/github-actions), reviewed on 2026-12-02, distinguishes those included runners from larger-runner and storage charges. The reviewed SQLx tool cache and pnpm download-store cache share the repository's default **10 GB** cache allowance; do not raise that limit or enable paid capacity. The SQLx key binds the tool's reviewed inputs and host, and a miss follows normal verified provisioning. setup-vp keys the pnpm cache from the root lockfile. It does not cache Vite Task results or native build outputs. Cache reuse preserves frozen installs and schema, behavior and contract checks. [GitHub's cache limits](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#usage-limits-and-eviction-policy) document eviction and charges beyond the included allowance. No paid runner, artifact-upload storage, new service or publishing credential is needed for these checks.

### Linux native inventory smoke test

Run the standalone WebdriverIO smoke test with Node from `.node-version`, Tauri's Linux SDK prerequisites, official `tauri-driver` 2.0.6, and the host's matching `WebKitWebDriver`. It also needs Xvfb, xauth, a D-Bus session launcher, xdotool, `ss` from iproute2, and system Python 3 with PyGObject and the AT-SPI typelib. Ubuntu 26.04 calls the WebDriver package `webkitgtk-webdriver`. Some earlier Ubuntu releases call it `webkit2gtk-driver`.

```sh
vp install --frozen-lockfile
vp run build
cargo build --locked --target-dir target -p rabbitden-desktop --bin rabbitden-desktop --features tauri/custom-protocol
cargo build --locked --target-dir target -p raden-cli --bin raden
vp -C tooling/native-smoke install --frozen-lockfile --ignore-scripts
vp -C tooling/native-smoke run test
```

The Node test runner reports eight independent scenarios: storage/picker/reopening, RetroAchievements identification and saved progress, workspace backup/replacement/undo, scan cancellation/history/retry, paging/search, redirected-folder refusal, compact keyboard navigation, and portable transfer. Each scenario creates its own home, XDG directories, database, driver process group and WebView session, then cleans them up. Cases run sequentially because GTK focus and the driver ports are shared. A failed case does not suppress the remaining scenarios. Synchronous RADen calls have a deadline and stop the child process if it expires. WebDriver controls the real WebView; AT-SPI/xdotool controls the GTK picker.

The assertions retain compiled RADen parity, exact source bytes, persisted identity, bounded-page keyboard focus, modal containment/return, and recovery after a fresh desktop process. The driver must own both listening ports before a session starts. Set `RABBITDEN_WEBDRIVER_PORT` to change the first of the two consecutive localhost ports (default `4444`). This is explicit native qualification with its own pnpm workspace, exact package-manager pin and dev-only lockfile. The root install excludes it, and its separate install keeps lifecycle scripts disabled. Type checks and driver-helper unit tests do not execute these scenarios. See [#19](https://github.com/boburning/rabbitden/issues/19), [#10](https://github.com/boburning/rabbitden/issues/10), and [implementation status](IMPLEMENTATION-STATUS.md#bounded-backend-and-desktop-inventory--2026-12-02) for recorded results.

Before opening a WebDriver session, the smoke checks that the spawned Tauri driver owns the first port and that a listener on the second port is its direct child. Linux supplies the listener’s process and parent IDs through `/proc/<pid>/status`. The smoke repeats the ownership checks after HTTP readiness.

For a debug preview built by Tauri, run the smoke test with the renamed binary and the preview channel. For an installed preview, use the installed binary's absolute path.

```sh
RABBITDEN_NATIVE_BINARY="$PWD/target/debug/rabbitden-preview" RABBITDEN_NATIVE_CHANNEL=preview vp -C tooling/native-smoke run test
```

The dependency-policy and Chromium-story additions passed the earlier two-job workflow in [run 46955855385](https://github.com/boburning/rabbitden/actions/runs/46955855385) at `d0f89be9a24a98cfc07442753fd968f4f41a7900`, including all five stories and eight application-contract tests. [PR #41](https://github.com/boburning/rabbitden/pull/41) merged the identical source tree. This is historical evidence for that workflow; it does not certify later selection, cache or native changes. [Implementation status](IMPLEMENTATION-STATUS.md) and the implementing PR record each later hosted result against its own commit.

### Android Library application

Use the Tauri Android prerequisites with JDK 17, NDK `28.2.13676358`, SDK platform `37.0`, and Build Tools `36.0.0` and `37.0.0`. Install the locked frontend dependencies before generating the Android project. Run these commands from the repository root.

```sh
vp install --frozen-lockfile
rustup target add x86_64-linux-android
vp -C apps/desktop exec tauri android init --ci --skip-targets-install
SQLX_OFFLINE=true SQLX_OFFLINE_DIR="$PWD/.sqlx" \
  vp -C apps/desktop exec tauri android build --debug --target x86_64 --apk --ci -- --locked
```

The [Android Library workflow](../.github/workflows/android-library.yml) builds the Tauri application and uses the official API 36 x86-64 Google APIs 16 KB emulator image, revision 7, with 6 GiB of configured guest RAM. It checks APK and Rust library alignment, picker cancellation, retained folder access after restart, and reconnection when a source folder becomes available again. The fixture verifies that the app preserves the source bytes. Its separate UI Automator driver uses the [shared smoke build](../tooling/android-storage-smoke/README.md), including SDK platform 36 and Build Tools 35.0.1 provisioned by `boot.sh`. The workflow installs the pinned NDK with the application SDK inputs, initializes Tauri, restores the Gradle cache, and builds the application and control driver APKs before booting the emulator. It stops the APK build daemons before the guest starts. The app and driver are installed after boot. Its PR path selection covers the Android adapter, production native modules including Android-only branches, shared application entry points, Android presentation, contracts and build inputs. Native unit tests and binding-export examples retain their existing CI checks without triggering the APK workflow.

In the Android Library, **Add folder** opens the system tree picker. The app keeps read access and indexes the provider's file names and reported sizes. The Library reads the saved listing in pages. **Rescan folder** updates the selected folder using its saved read access. If Android removes the grant or the provider cannot open the folder, the saved listing remains available. **Reconnect folder** opens the picker for the original folder. A different folder leaves the saved inventory intact. Background scans, other preparation formats, emulator handoff, and physical-device verification have separate acceptance under [#20](https://github.com/boburning/rabbitden/issues/20).

For a retained `.pbp` file, open **PSP package check** and select **Check PSP package**. RAbbitDen checks packages up to 16 MiB for a PSP ELF32 executable and an empty data archive. A completed check shows the exact SHA-256 and saves it under the retained document’s Library identity. If the folder or file changed during the check, rescan and select the file again.

After a successful check, select **Save separate PSP copy** and choose a writable folder. RAbbitDen compares the current package with the checked fingerprint before creating a new `.pbp` document. It reopens the copy and checks its bytes before reporting success. The original remains in its folder. If the package changed before saving, check it again. **Add folder** lets you browse the copy from its destination.

For a checked PSP package on Android, **Open in PPSSPP** rechecks the selected file and stages the verified bytes in RAbbitDen’s private cache. The action uses the official PPSSPP 1.20.4 standalone APK. RAbbitDen grants read access to the staged document for handoff. RAbbitDen reports when it sends the package. PPSSPP manages its own memory stick and runtime.

Run the existing **Android Library** workflow with **ppsspp_handoff** enabled to exercise this production action on the provisioned emulator. It checks the pinned PPSSPP APK and public Cornell Box package before installing or reading them. The device test checks changed-source refusal before launch, PPSSPP’s boot report for the granted staged URI, and return to Library with the original intact. [PPSSPP front-end integration](https://www.ppsspp.org/docs/reference/front-end-integration/)

In Android **Library**, open **File check** next to an extracted `.nes` cartridge in a retained folder. Choose **Check file** to read the current bytes through Android and save the RetroAchievements hash and file fingerprint together. The saved result stays visible after restart or loss of folder access. A public match uses the listings imported into the workspace. Reconnect the folder before checking again when access is unavailable. A check on a later Library page refreshes the listing from page one and keeps the check open.

When the check matches one imported Supported Game Hashes listing, use **Save separate copy** and choose a writable output folder. The app checks the current cartridge and the selected listing before creating a new `.nes` document. Back cancels while the app checks the source. Once writing starts, wait for the verification result. The app reopens the document and verifies its bytes before reporting success. The original cartridge stays in place. Use **Add folder** to open the output folder in Library.

A private Android activity owns the tree request. Android restores the activity with the workspace path from its original launch intent and delivers the picker result to its registered callback. The activity retains read permission and calls the existing Rust publisher before returning to Library. After process recreation Library reads the committed inventory from SQLite and opens the most recently indexed folder if no folder is already selected. The response to the original WebView only updates a live request. While provider metadata is being read, Back returns to Library and cancels the unpublished listing. [Android activity result guidance](https://developer.android.com/training/basics/intents/result)

In one driver invocation, the production journey opens the tree picker and sends SIGKILL to the original debug app PID through `run-as` once the picker is foreground. The signal preserves Android’s activity stack and result routing. It verifies that the app process is absent before allowing the picker and that a new process shows the newly indexed file even when the Library already has a folder. It then checks persisted access and compares the stored folder and document identities across restart and reconnection. A new fixture file must appear after reconnecting to prove the app published a fresh inventory. The production journey checks a synthetic iNES fixture, compares the two stored digests with expected values, and confirms that a same-size malformed replacement leaves the saved check available. This exercises whole-app process recreation. WebView renderer termination has its own lifecycle.

### Android retained-storage feasibility

The [Android storage smoke workflow](../.github/workflows/android-storage-smoke.yml) boots the official API 36 x86-64 Google APIs 16 KB image, revision 7, on a standard Ubuntu runner. `boot.sh` rejects an unreviewed image revision before creating or booting the AVD. The [pinned Gradle/AGP/Kotlin build](../tooling/android-storage-smoke/README.md) uses SDK platform 36, Build Tools 35.0.1, a full JDK 17 or 21, and NDK r28c. Gradle owns compilation, APK packaging, alignment and debug signing. The host compares the packaged Rust library with the exact Cargo output, then checks its ELF segments and APK alignment before installation. The smoke uses the runner's 7-Zip command (`7z`) to generate a test archive. [Android page-alignment guidance](https://developer.android.com/guide/practices/page-sizes)

The retained-storage workflow configures 4 GiB of guest RAM and the production Library workflow configures 6 GiB. Both log the generated AVD memory setting, actual guest `MemTotal`, image fingerprint, and WebView provider/version. The application's minimum API level is unchanged. API 35's native-crash and low-memory failures remain unresolved under [#20](https://github.com/boburning/rabbitden/issues/20) and [PR #261](https://github.com/boburning/rabbitden/pull/261), alongside its historical passing retained-tree run. The workflows use the pinned setup-gradle basic cache within the existing shared 10 GB allowance. PR cache scope and cold or partial cache misses can still require Maven downloads and encounter HTTP 429; the [shared smoke notes](../tooling/android-storage-smoke/README.md#run-the-scenarios) record the evidence and cache limits.

Both Android smoke scripts use AndroidX UI Automator through a separate AndroidJUnitRunner app. Package-scoped semantic selectors and library-owned waits interact with the fixture, real application and system tree picker. Instrumentation targets the driver itself, allowing the host to stop the app under test while the picker remains open. The host bounds each instrumentation invocation and its diagnostic commands. It requires a completed, successful one-test result, including when `adb` exits successfully after a failed test. UI hierarchy output is captured only as failure evidence. Compiling these APKs does not establish the retained-grant, process-recreation or original-byte assertions; those require the actual emulator scenarios.

The routine PR run protects provider cursor/JNI publication, a raw synthetic NES check, restart, revocation/regrant, stable logical identity, and one 32 MiB GBA cartridge in LZMA2 7z through the retained descriptor. Portable format cases remain with their Rust owner. Storage workflow paths select provider/JNI, native C/build/vendor, schema and toolchain changes rather than every portable format test. These paths are explicit selection rules, not a complete dependency graph; run native qualification for a concrete platform interaction risk.

Select **full_qualification** when dispatching the workflow to include fixture-owned output copy, picker process death, receipt/preparation recovery, and the full NES/GBA × ZIP/7z/gzip permutations. The local equivalent is `RABBITDEN_SMOKE_FULL=true bash tooling/android-storage-smoke/run.sh` with the SDK, NDK and emulator already provisioned. The PPSSPP option also selects full qualification. Full-mode evidence belongs to this feasibility Activity and the production components it calls; it does not establish the shipped Android Library's preparation or handoff behavior.

The [Kotlin fixture](../tooling/android-storage-smoke/StorageSmokeActivity.kt) uses the Android system tree picker and keeps the read grant. Kotlin opens the document and lends Rust its file descriptor, which is an operating system handle. Rust duplicates the descriptor and closes the duplicate after reading. Kotlin keeps the original open during the call. It handles provider errors and closes the original normally. The [smoke-only JNI bridge](../tooling/android-storage-smoke/native/src/lib.rs) contains the scoped unsafe handoff. The core, RADen, and desktop keep their existing unsafe-code prohibition. [Android descriptor ownership](https://developer.android.com/reference/android/os/ParcelFileDescriptor)

Kotlin queries the selected provider for the entry type, flags, and optional size. Rust classifies each entry as a directory, a byte file, or unsupported. The desktop scanner uses the same entry contract for metadata from its opened file handle. When the adapter supplies a size, a short or long read fails without a fingerprint. When the provider omits the size, Rust reports the byte count that it reads. The smoke copy uses the size from its reviewed source. Rust checks that size before any excess bytes reach staging.

Kotlin opens the provider's child cursor under the retained tree grant. Rust finds one matching folder or byte file. The cursor supplies each child in turn. Rust passes the selected document ID back to Kotlin unchanged. Kotlin builds its access URI from that ID and the original grant. The smoke verifies a nested file when the tree root contains a different file with the same display name. [Android document IDs and metadata](https://developer.android.com/reference/android/provider/DocumentsContract.Document)

The core stores the provider authority and original tree ID in the same SQLite root table that stores desktop folders. The root ID is independent of the Android permission grant. Kotlin keeps and checks that grant. The smoke reads its private test database after revocation and again after the user grants access to the same tree. It compares the root IDs without logging them.

Desktop inventory and folder actions use the desktop root kind. For an Android tree, the smoke adapter walks the provider's child cursors on its storage worker. It reports each file's document ID, display name, and reported size. Rust publishes the listing only after the walk completes. It keeps the previous listing if the provider fails, returns incomplete results, or loses access during the walk. A retry clears the workspace's unfinished Android listing from private app cache. The smoke checks that failed movement within a cursor is different from reaching its end. The normal read is an indexed page bound to its root and inventory revision. Metadata stays separate from the file's verified fingerprint. A workspace backup keeps the listing and logical root. The destination needs its own Android grant to open the files.

The smoke records the selected document's byte count and SHA-256 under its logical provider root. Rust checks the Android descriptor for an error before recording the observation. The core uses the document ID's original UTF-16 code units as the key within that root. It assigns a separate logical copy ID on the first read. A later read updates the observation and keeps that copy ID. Whole-workspace backup and restore retain the root and copy IDs. The smoke checks the nested document and both IDs after restart, revocation and regrant. Production scheduling and portable provider rebinding remain open.

The smoke generates a conventional iNES image from synthetic bytes and stores it under a non-ROM filename. After recording its local fingerprint, Android opens a second descriptor for the same nested document. The core bounds the source read by its saved byte length and the configured source budget (256 MiB by default). It verifies the SHA-256 before checking the iNES image size and running the same pinned rcheevos algorithm as RADen. Android checks the descriptor for a provider error before it completes the prepared check. Completion verifies the provider observation and writes the new hash in one transaction. It leaves the original document and the raw inventory observation intact. After the raw fixture checks finish, the routine run replaces the same nested document with a synthetic 32 MiB Game Boy Advance cartridge in LZMA2 7z. Full qualification also checks NES/Famicom and both cartridge types in ZIP with a data descriptor and gzip. Rust verifies each compressed copy against its saved fingerprint before decoding and hashing the cartridge. The test checks the same logical copy ID, saved outer fingerprint, expected inner hash, and unchanged source bytes. It also checks that the Game Boy Advance result is saved under its own system ID, preserves the earlier NES/Famicom observation, and leaves the saved output intact.

In full qualification, the preparation fixture selects the Game Boy Advance 7z document under the same read grant. Rust verifies and decodes a fresh descriptor before Android checks for a provider error. The core then checks the current document observation and the selected public hash listing in one database snapshot. The smoke confirms that an unlisted cartridge creates no output. After importing the synthetic listing, Android writes the raw `.gba` into a separate picker-granted folder, compares the reopened document with the expected fingerprint, and saves the source, output and listing evidence. The app must reopen the verified output after restart. This fixture covers the smoke APK's storage and preparation path. Emulator handoff and production packaging have separate verification.

A saved Android hash belongs to the logical copy and system. Reading it can use the current imported catalog without reopening the document. A newer byte fingerprint for that copy makes the earlier hash stale. The core retains the hash and catalog in a full workspace backup. Retained metadata does not renew an Android grant.

The native harness compares the persisted RetroAchievements hash and local fingerprint with separately calculated values. It asks for a fresh check after process restart and after regrant. The revoked grant allows no new check. During the selection and output cancellation checks, the harness sends Back only while the system folder picker has focus and waits for the fixture to report cancellation. Scheduling, prepared output integration, emulator handoff, and physical-device checks remain in [#20](https://github.com/boburning/rabbitden/issues/20).

Full qualification uses a second system folder picker to grant write access to a separate fixture directory. Before it stages the input, Kotlin checks the write grant and Rust checks whether the provider advertises file creation for that directory. The provider still controls the create operation. Rust stages the input in private cache storage and compares its fingerprint with the earlier read. Android asks the provider to create a distinct document. The app reopens that document and compares its fingerprint. It retains read access to the output folder and saves the verification receipt in an atomic file. [Android directory creation flags](https://developer.android.com/reference/android/provider/DocumentsContract.Document#FLAG_DIR_SUPPORTS_CREATE)

Full qualification checks output-picker cancellation and process recreation while that picker is open. It also changes the synthetic input after review and checks that Android creates no output. It verifies the saved copy after process restart and compares the source and an existing empty destination with their original bytes. A provider file can remain incomplete if the process stops during its write. [Android document creation](<https://developer.android.com/reference/android/provider/DocumentsContract#createDocument(android.content.ContentResolver,android.net.Uri,java.lang.String,java.lang.String)>)

#### Android PPSSPP handoff smoke

Run `gh workflow run android-storage-smoke.yml --ref <branch> -f ppsspp_handoff=true` on a branch that contains the test. The optional phase downloads the official PPSSPP 1.20.4 APK and the MIT-licensed Cornell Box homebrew. It verifies their pinned SHA-256 fingerprints before use. Normal pull request checks leave this phase off. [PPSSPP download](https://www.ppsspp.org/download/) · [Cornell Box release](https://github.com/Saymond/PSP-apps/releases/tag/v2.0-C)

The harness sets up the disposable PPSSPP install with its app-private Memory Stick path. It uses the emulator's root shell for that one setting, then restores the ordinary shell before testing the handoff. Android grants document access to the emulator app through the fixture's intent. [PPSSPP first-run storage setup](https://github.com/hrydgard/ppsspp/blob/v1.20.4/UI/MemStickScreen.cpp)

The fixture saves and reopens a separate PBP through the existing Rust byte verification. **Open verified copy in PPSSPP** rechecks the saved bytes and sends the free edition one document URI with temporary read access. The test changes one byte after verification and checks that PPSSPP stays closed. After restoring the test copy, it checks PPSSPP's boot log for the exact URI, switches back to the fixture task, and verifies both files again. The test uses disposable apps and folders. Production preparation, save access, play-mode and account observations, and physical-device behavior have separate acceptance under [#20](https://github.com/boburning/rabbitden/issues/20). [PPSSPP Android integration](https://www.ppsspp.org/docs/reference/front-end-integration/) · [Android URI permissions](https://developer.android.com/reference/android/content/Intent#FLAG_GRANT_READ_URI_PERMISSION)

PPSSPP 1.20.4 rebuilds document URIs when it opens a loose PBP. The fixture uses that same percent encoding for the selected document so Android can match the read grant when the emulator opens it. The tree and document IDs still refer to the saved copy. [PPSSPP Android document URI encoding](https://github.com/hrydgard/ppsspp/blob/v1.20.4/Common/File/AndroidContentURI.cpp#L196-L206)

### Feedback, cost, and retries

Initial feedback goals are **under two minutes for inert documentation** and **under five minutes for ordinary portable checks with reusable tools available**. These are engineering targets, not new failing checks or claims about observed performance. Track cold provisioning and native platform work separately. Use GitHub's existing job/step timings to distinguish queue delay, setup, compilation and tests; also inspect canceled attempts and summed runner time. A slow stage needs a concrete diagnosis before adding sharding, a new cache layer or more infrastructure. Keep useful checks intact while correcting their inputs or implementation.

Superseded automatic PR and `main` runs are canceled. The latest `main` run executes the full integration baseline; manual dispatches retain independent concurrency groups. This follows the [workflow concurrency settings](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency). A superseded intermediate commit has no newly completed integration evidence; a release candidate must have its own successful result. If integration fails, retain the failure, repair or revert the cause, and verify the combined source before further dependent delivery.

Freeze the candidate head while final review/checks run. Retry a failed job on unchanged inputs when that addresses a diagnosed transient failure; do not restart successful independent jobs merely to obtain a new all-green attempt. Code, dependency, workflow or generated-input repairs require the affected checks on the repaired head. Repeated failures require investigation rather than an automatic retry-until-green loop. Timing summaries are development/build records and introduce no application telemetry.

### Dependency maintenance ownership

Renovate's `npm` manager covers JavaScript manifests, pnpm workspace settings, lockfiles and the package-manager pin. Renovate also covers Cargo, the Rust/Node toolchain files and digest-pinned GitHub Actions. Its configuration enables a Dependency Dashboard and separate compatibility groups for Specta, Tauri, Storybook, Router, React/types and Tailwind. The maintained `group:vitePlus` preset owns Vite+/Vitest membership. The TypeScript dependency for component metadata and Vite plugins retain separate groups. Routine proposals remain available throughout the week, limited to three concurrent PRs and one new PR per hour. `rebaseWhen: "conflicted"` avoids resetting checks for unrelated base advances; the delivering reviewer still checks relevant interactions before merge. Lockfile maintenance runs in the Monday-before-6-a.m. `America/New_York` window. Automerge remains disabled.

For Vite+ updates, run the target release's `vp migrate` from the workspace root and check the Vite alias, Vitest/browser-provider pins and pnpm overrides against its bundled versions. Use the target CLI, not the old project-local executable. Existing-project upgrades preserve workflow configuration; request full integration setup only when deliberately changing hooks, editor or agent guidance. Review dependency build-script permissions with lockfile changes. The [official upgrade guide](https://viteplus.dev/guide/upgrade-project) explains why a grouped bot PR may still need alignment.

The [dependency policy](DEPENDENCIES.md#dependency-policy) records Storybook's TypeScript API requirement. Its separate Renovate group excludes TypeScript 7.0 and allows stable 7.1 or newer proposals. Verify generated Button/Sheet metadata and working Controls, plus the existing Storybook and Vite+ checks, when upgrading that API dependency. Keep the default server-side metadata engine; Vite+ owns application and tooling type checking independently.

Vulnerability-alert fixes remain enabled and use Renovate's built-in exemption from ordinary scheduling and rate limits; they still require review and applicable CI. This depends on GitHub's dependency graph/alerts and the bot's actual read access. [Renovate's official options](https://docs.renovatebot.com/configuration-options/#vulnerabilityalerts), reviewed on 2026-12-02, define those exceptions; config alone is not proof of an active security feed. Verify repository access and an observed run/dashboard/update before claiming the bot is operational; [#36](https://github.com/boburning/rabbitden/issues/36) owns activation and remaining maintenance acceptance. Routine limits control workload, not a mandatory delay before a ready fix can merge.

The separately provisioned SQLx CLI lock and checksum record must be updated and validated together with SQLx changes. They are not an ordinary standalone Cargo workspace automatically covered by the Cargo manager. SQLx's [upstream release notes](https://github.com/transact-rs/sqlx/blob/main/CHANGELOG.md#cargolock-removed-from-tracking) explicitly recommend owning a lockfile when reproducible CLI builds are required after removal of their tracked lock. Preserve the reviewed SQLite resolution and use the shared local/CI provisioner and schema checker. Copied shadcn component sources also require reviewed upstream diffs against their provenance; updating Base UI alone cannot update those files. Follow the [capability-ownership review](DEPENDENCIES.md#capability-ownership-and-reuse) for both cases.

## Working on a feature

During the current pre-release foundation, the owner requires a clean starting point without backward-compatibility scaffolding. Change internal APIs directly and remove replaced code; do not retain unused exports, old aliases or adapters solely for hypothetical consumers. This does not remove accepted product behavior such as the shared RADen/full-name CLI or original-file preservation. Establish external compatibility and upgrade contracts before durable releases accumulate user data.

1. Read the [GitHub issue](https://github.com/boburning/rabbitden/issues), its dependencies and acceptance criteria, then the relevant [PRODUCT-SCOPE.md](PRODUCT-SCOPE.md) rows, [ROADMAP.md](ROADMAP.md) milestone, and source contract.
2. Identify the owner of the domain state and consult the [dependency capability map](DEPENDENCIES.md#capability-ownership-and-reuse). Inspect the installed-version API and release notes before building custom infrastructure or adding a second owner. Extend the shared domain implementation instead of duplicating it in a UI event handler.
3. Define the public contract and error/freshness behavior before parallel shell/UI changes. Keep camelCase JSON consistent across consumers.
4. Add representative fixture or integration coverage for consequential state transitions. Keep synthetic evidence labeled and deterministic.
5. Implement UI empty/loading/error/unknown/success states using actual core results. Native-only actions stay unavailable in the browser preview.
6. Run the smallest sufficient verification set, review the diff, and update the issue and [Project](https://github.com/users/boburning/projects/2) with actual evidence and remaining limits. Update durable docs when their contracts change.

Complete the [independent agent review](#independent-agent-review) required for the change. Cosmetic changes do not need a new test harness. Prefer fixture-based invariants over hardcoded production inventory counts or per-game source assertions so routine metadata changes stay data changes. Do not count prototype test totals as validation of the new implementation.

Merge confidence, feature completion and publication have separate scopes. A passing `Required` result and completed consequential review permit normal guarded merging. Keep an issue in Verification while its explicit native/device/recovery acceptance remains open; those gaps do not block unrelated work. [ADR 0004](architecture/decisions/0004-platform-delivery.md#release-candidate-and-publication-boundary) requires exact candidate/channel/artifact qualification before publication. Provisional identity, disabled bundling and unimplemented channel isolation mean that current checks do not yet constitute a release pipeline.

### Independent agent review

Every substantive PR authored or materially modified by a coding agent must receive review from a **fresh, independent subagent at high reasoning effort before merge**. The reviewer must not have helped design or implement the candidate and must not write to it. This implements the owner's decision in [D24](DECISIONS.md#confirmed-direction). The implementation owner retains integration, CI waits, issue updates and delivery; the delegated reviewer returns findings and ends. A single continuous implementation runner can use this review workflow.

**Scope.** Assess consequences, not line count, labels or file extensions. Behavior, identity, persistence, source/save preservation, permissions, credentials, accessibility, native integration, normative requirements, and validation/merge authority need independent review. This review-policy change is itself substantive. The only lightweight exception is clearly inert prose corrections or mechanical formatting with no material behavior, trust or policy consequence: delivering-agent review plus applicable CI is sufficient, and the PR briefly explains that scope. Human-authored consequential changes still need independent review under [CONTRIBUTING.md](../CONTRIBUTING.md).

**Reasoning and capability.** Choose an available coding/review model within the session's provider, account and spending boundaries; no specific model name or subscription is required. Explicitly select `high` through the client's native reasoning/effort setting when supported. Inherited effort qualifies only when the client reports it as high; a model name or a prompt asking the reviewer to think harder is not evidence of that setting. Record the requested model/effort and any effective model/effort the client reports; when it accepts the request without reporting the effective settings, state that they are unreported. If delegation or the required effort cannot be supplied, record the limitation as a review blocker, complete useful implementation/checks, and keep the PR unmerged until a supported review session supplies the requirement. Do not silently substitute self-review or lower effort.

**Review packet.** Give the reviewer the owning issue and acceptance criteria, exact candidate commit and target base, the complete diff and relevant contracts, consequential design decisions, checks actually run with their results, and known limitations or skipped checks. Let the reviewer inspect additional source when needed. Focus on identity, source preservation, permission boundaries, partial failures, stale evidence, and migration/recovery risks. The reviewer reports what it examined, concrete findings with supporting paths or reproductions, unresolved questions, and the result. A missing or empty review is not a pass.

Assess whether new abstractions or configuration serve the current acceptance criteria and reuse the existing capability owners. For tests and verification, identify the behavior or failure boundary protected, missing coverage, and any redundant expensive checks. A simplification finding should name the concrete cost and a smaller alternative that preserves required behavior. Classify findings by their effect on acceptance under the repair policy below. Do not add numerical scores, line-count thresholds or a separate review round.

**Repair and reassessment.** Repair confirmed correctness, security, data-loss, compatibility or acceptance defects, or document evidence that refutes them. Return the repair delta and affected interactions to the same reviewer where practical, retaining high effort; otherwise supply a fresh independent reviewer with the updated packet. Resolve questions material to acceptance with evidence before merging. Cosmetic preferences and unrelated improvements are advisory. One completed review-and-repair loop is sufficient unless a remaining finding or changed boundary needs reassessment; no additional reviewer-count or review-round quota applies.

**PR evidence and final head.** Use the [PR template](../.github/PULL_REQUEST_TEMPLATE.md) to record the reviewer identity/model, requested effort and any reported effective settings, reviewed commit, findings and disposition, and final outcome. Confirm the candidate head and worktree were not changed by the reviewer. Material changes after review need reassessment of the delta and affected interactions on the new head; for a harmless amendment, record why the prior review still applies and identify the final head. Keep that head steady during final checks and merge against its exact SHA. This is a contributor requirement: GitHub's `Required` check does not attest that an agent review occurred or which reasoning setting ran. No separate receipt framework, fixed approval count or additional CI service is introduced.

### Continuous runner lifecycle

One implementation owner can deliver consecutive PRs in the same runner. Give each PR a separate branch and disposable worktree where the client supports them. Keep any persistent coordinator outside disposable worktrees. Use the agent client's lifecycle for its managed worktrees and Git for worktrees created directly. Worktrees share repository metadata and configuration, so separate paths alone do not establish exclusive ownership. [Git worktrees](https://git-scm.com/docs/git-worktree)

#### Start or resume a task

1. Read the current issue, PR state, relevant instructions and changed contracts. Inspect the repository, branch, local changes and `git worktree list --porcelain`. Confirm which worktree and processes belong to this task. If an earlier run stopped, follow the recovery procedure below before reusing its resources.
2. Fetch the intended base from the correct remote. Start new independent work from refreshed `origin/main`. A dependent branch needs an explicit dependency. Update an idle, owned local `main` only by fast-forward. Preserve a divergent or shared checkout and create a separate worktree instead of resetting it. Refresh existing PRs for conflicts or relevant interactions under the merge contract.
3. Keep temporary files, test databases and application profiles within the task's disposable paths. Identify background processes when starting them, using the client's process/session handles or the OS process group/job facility. Keep installed dependencies and generated outputs specific to their checkout. Use `vp install --frozen-lockfile` when dependencies are needed, and install the isolated native-smoke graph only for its checks.

Keep useful pnpm/Cargo download stores, reviewed tools and the existing supported build caches. Do not share one mutable `node_modules` tree across worktrees or clear all caches after each PR. Cache pruning is separate maintenance prompted by disk pressure or a diagnosed problem. Never prune a cache while another task uses it. A continuing implementation conversation is supported, but its prior assumptions do not replace current source and issue state.

Before a planned pause or context compaction, retain a concise checkpoint in the client's existing task state. Include the current issue/PR, branch/worktree and candidate commit, review and check status, active owned resources, unfinished work and next authorized action. Keep private operational details in client state and safe delivery evidence in the existing issue/PR. Reconcile the checkpoint with current source and GitHub state when resuming.

#### Coordinate delegated work

Delegate independent work when another agent can help complete or assess it. Give each worker a concrete objective, acceptance criteria, relevant source and decisions, ownership of files it may change, and a completion condition. State whether the task is read-only and which neighboring work is out of scope. Supply task-relevant context and let the worker inspect additional source. Use full conversation history when the task depends on it. The independent reviewer still receives the complete [review packet](#independent-agent-review).

Choose worker capabilities for the task within existing account and spending limits. A shared worker default must preserve the independent reviewer's required high reasoning effort. The implementation owner retains integration, examines the combined diff and orders shared mutations. Workers return concise findings or changes, checks actually run, unresolved questions and blockers. Reuse their findings unless integration or a concrete concern requires further investigation.

Prefer the client's completion notifications and interruptible wait operation. Continue useful independent work while a worker runs. When its result is needed, match the wait to the expected work and the client's communication requirements. Avoid repeated status requests that cannot change a decision. Inspect state to diagnose a missing notification, interruption or unexpected delay, or when the client lacks a suitable event mechanism. A side question does not end the original task unless the user cancels or replaces it.

The implementation owner coordinates expensive shared checks so workers do not repeat the same suite on unchanged inputs. Combine related changes at a coherent validation checkpoint, with early focused checks when they resolve a concrete uncertainty. Workers can validate their changes, and the independent reviewer can inspect source and run focused reproductions. Record the inputs or commit covered by reused evidence and reassess affected checks after changes. Complete required validation before declaring the work done.

#### Complete a merged PR

1. Use the reviewed head constraint when merging, such as GitHub CLI's `--match-head-commit`, or the connector's expected-head argument. Then confirm GitHub reports the candidate as merged into the intended repository and base. An auto-merge or queue request is not a completed merge. Retain the reviewed head and resulting merge commit in the existing PR evidence. Fetch the target branch and confirm it contains that merge result. If the remote outcome is uncertain, preserve the branch and worktree. [GitHub CLI merge](https://cli.github.com/manual/gh_pr_merge)
2. Record actual verification and remaining acceptance on the existing PR/issue. Preserve necessary logs or reproduction material before deleting their directory. Keep private diagnostics and credentials out of public evidence. Observe the existing `main` integration policy: a superseded run does not verify its commit, and failed integration blocks further dependent delivery until repaired. Cleanup does not require a duplicate full local suite.
3. Finish delegated work and stop only this task's servers, watchers, browsers, native applications and test processes. Use their existing shutdown/session controls and confirm they exited. After a restart, verify process identity and start time before using a saved PID. Do not kill all processes with a common name, clear another task's locks, or remove files while a writer still uses them.
4. Inspect tracked changes, untracked files and ignored content, including local configuration and databases. `git status --short --untracked-files=all` and `git status --short --ignored=matching` help locate these files without exposing their contents. A clean tracked diff does not prove the directory is disposable. Preserve unexpected changes and valuable files in an appropriate private location before removal. Original games, saves, normal application profiles and another contributor's files are never cleanup targets.
5. Before removing the worktree, confirm its current `HEAD` still equals the captured merged candidate, including for a detached worktree. Preserve the worktree if that commit differs, cannot be established, or a merge/rebase remains in progress; a clean diff does not account for extra commits. Then leave the worktree and confirm its resolved path, owning repository and lack of active users. For a directly created worktree, use `git worktree remove <owned-path>` from a stable checkout. For a client-managed worktree, use that client's completion/archive flow after preserving required files. If removal refuses or a file remains open, retain the worktree and report the pending cleanup. Do not substitute a broad recursive delete, `git reset --hard`, `git clean -fdx`, or forced worktree removal.
6. Remove only the completed task's branch after the checks below. Refresh stale remote-tracking refs with `git fetch --prune origin`. Under the normal fetch refspec this does not remove local branches. `git worktree prune` only removes stale worktree metadata, so use it after inspection when needed, not as a substitute for removing a live worktree. [Git fetch pruning](https://git-scm.com/docs/git-fetch#_pruning)
7. Report cleanup as complete or identify the retained resource and reason in the existing task handoff. Keep merge outcome, integration evidence and feature acceptance explicit. Re-read current instructions and fetch the base before selecting the next task. No new conversation, approval stage, state database or full test run is required solely to cross this boundary.

Before manually deleting any local or remote branch, confirm all of these conditions:

- It is the task's exact repository/ref, and GitHub confirms the reviewed candidate merged.
- Its current tip still matches the merged PR head. Preserve later commits or a reused branch name.
- It is not the default branch, a protected branch or the base of this delivery.
- No open PR uses it as its head or base, and no active worktree or contributor still needs it.

Keep GitHub's [automatic deletion of merged head branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-the-automatic-deletion-of-branches) enabled. Resolve any shared use of the head branch before merging, and start later work on a new branch. If GitHub retains a branch, inspect the reason instead of bypassing protections.

For manual remote deletion, use an expected-tip lease for the exact ref when available. The GitHub UI and some connectors do not offer atomic deletion against an expected SHA. If the client lacks that guard, recheck the exact tip, protections and all open PR head/base uses immediately before the scoped deletion. Preserve the branch if exclusive ownership or any of those checks is uncertain.

Local `git branch -d` checks commit reachability, which can fail after a squash/rebase merge or succeed against the configured upstream. It does not establish GitHub merge status. Use `git branch -D` only for the exact owned branch after every condition above is satisfied and its tip is rechecked. Otherwise preserve the ref and explain why. [Git branch deletion](https://git-scm.com/docs/git-branch)

Git and GitHub references in this procedure were reviewed on 2026-12-04.

#### Recover an interrupted run

Check GitHub and local ownership again before repeating a step. If the PR is still open, preserve its branch, worktree and evidence for continuation. If it merged, resume only the unfinished cleanup. A closed unmerged PR does not authorize discarding recoverable work. Stop owned processes after failures too, while retaining files needed to investigate or resume.

Treat an already removed owned resource as a completed cleanup step, not evidence that the PR merged. If a path, process or ref has uncertain ownership, preserve it and record the blocker. Continue unrelated work in a separate clean worktree when the leftover cannot affect it. Retry cleanup after resolving the cause without re-merging the PR or changing issue acceptance. Use existing client task state and the PR/issue handoff for recovery. This workflow adds no cleanup daemon, general receipt system or paid service.

## Documentation and provenance

- `DECISIONS.md` records accepted choices and unresolved decisions.
- ADRs explain material boundaries and their consequences.
- `PRODUCT-SCOPE.md` keeps feature continuity with stable IDs.
- GitHub Issues and the RAbbitDen Project own live priorities, dependencies, and delivery status.
- `IMPLEMENTATION-STATUS.md` records the dated bootstrap handoff, including actual commands/results and remaining limits.
- `INTEGRATIONS.md` owns upstream data/authority contracts and refresh policy.
- `DEPENDENCIES.md` owns selected-tool adoption, deferred gates, and the dynamic/scaling adherence matrix.
- `PLANNING-ADHERENCE.md` maps the authoritative user attachment to evidence and the original incomplete foundation acceptance.
- `FRONTEND-GUIDANCE.md` reconciles web-platform guidance with the selected component owners and target engines.
- `WRITING-GUIDANCE.md` applies the pinned STE80 Humanizer reference to interface text, CLI help, and maintained explanations while preserving product terms and evidence.
- `docs/research/prototype/` is an immutable historical snapshot; its manifest records hashes.
- `SOURCE-PROVENANCE.md` identifies the private planning evidence without publishing raw dialogue or internal account identifiers.

Preserve the historical files rather than renaming their content to make it look current. When external guidance changes, add the new source/revision and update the maintained contract. A future source refresh must not silently rewrite the previous evidence.

## Environment limits for this bootstrap

The bootstrap host initially lacked Linux GUI development prerequisites. A task-local SDK using official Debian GTK/WebKit development packages was provisioned without changing host system packages; a C include/link/run smoke passed. Native contract drift, two MockRuntime IPC tests, and full native compilation passed with that SDK. The original local Storybook attempt was blocked by unavailable Chromium; hosted [run 46955855385](https://github.com/boburning/rabbitden/actions/runs/46955855385) subsequently executed all five stories and eight application-contract tests successfully. See [implementation status](IMPLEMENTATION-STATUS.md) for the dated evidence and remaining original acceptance.

Successful native compilation and MockRuntime IPC tests are distinct from launching a window, exercising the real WebView bridge/native folder dialogs/OS permissions, packaging, or qualifying Windows/macOS/Android. Normal contributors should provision the official Tauri prerequisites for their own host; the temporary SDK is not a bundled application dependency or a claim of a supported release environment.

The original bootstrap was a local source snapshot with no hosted CI. The owner subsequently authorized the public [boburning/rabbitden repository](https://github.com/boburning/rabbitden) and GitHub backlog. Portable, dependency-policy and Chromium-story checks now have the hosted evidence above. Bot activation, package publication, and native release qualification still require separate evidence.

## Cost and release boundaries

Keep ordinary local development useful without network services. Dependency installation and future explicit metadata refresh are separate from application telemetry. Do not add paid tooling, hosted services, or store/signing purchases. The owner selected [GPL-3.0-or-later](architecture/decisions/0006-project-license.md); preserve third-party notices and complete the actual dependency, packaging, signing, and platform review before a public release.
