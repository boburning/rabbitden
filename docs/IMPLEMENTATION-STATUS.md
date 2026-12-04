# Implementation evidence

Original bootstrap recorded 2026-12-02. Product: **RAbbitDen**. CLI: **RADen**, invoked as **`raden`**. The earlier `rden` name is superseded; no old alias ships. F0 is the original preparatory baseline. Later slices are summarized below and in their linked issues. The original F1 production-foundation milestone requires its own integrated acceptance evidence.

## Source review for prototype alignment — 2026-12-03

Reviewed repository source at **`7efe4329e56220f4dee4191c3b40a71f3972ab7f`** against prototype **version 24**, source **`1164c4cea10243fad17705b0a86f094281538fa3`**, on December 3, 2026 (America/New_York). This is a dated source/requirements audit. It does not rerun or extend the original implementation checks. [GitHub Issues](https://github.com/boburning/rabbitden/issues) own later changes, current status and acceptance evidence.

| Area | Present in the audited source | Remaining product boundary |
| --- | --- | --- |
| Inventory and Recovery | Shared core/RADen and desktop support durable scan jobs, revisioned pages/search, saved diagnostics, workspace backup, reviewed restore/replacement/undo and portable desktop folder identity transfer. See [#9](https://github.com/boburning/rabbitden/issues/9), [#10](https://github.com/boburning/rabbitden/issues/10) and [Recovery](../apps/desktop/src/screens/WorkspaceRecovery.tsx). | Representative scale, later derived-state invalidation and each issue's remaining recovery/platform acceptance are separate. |
| Identity and media | Selected cartridge identification and bounded archive handling exist, with captured/refreshable official indexes, supported-file records and set catalogs. See [#11](https://github.com/boburning/rabbitden/issues/11) and [the identification owner](../crates/rabbitden-core/src/store/ra_identity.rs). | System-specific reader/hash coverage, broader formats and changed-upstream reprocessing remain explicit acceptance. A container reader does not qualify every system inside it. |
| Accounts and progress | RADen/core store native-protected Web API credentials, stable account profiles with separate Hardcore/Casual totals, selected-account progress, highest reported awards, and local mode/set preferences. Desktop File details renders saved per-game progress. See [#12](https://github.com/boburning/rabbitden/issues/12), [profile owner](../crates/rabbitden-core/src/store/ra_account_profile.rs) and [desktop progress](../apps/desktop/src/components/RetroAchievementsProgress.tsx). | The persistent account score, full award history/rail, overlapping Library filters and richer achievement workspace are not present. The audited profile model does not expose RetroPoints. Saved profile selection does not sign into an emulator. |
| Preparation, saves and emulators | Core/RADen provide selected-copy preparation, catalog-backed BPS routes, receipt re-verification, local save snapshots and separate-file restoration, playlist review/verification, RetroArch inspection/probes and PPSSPP artifact inspection. See [#14](https://github.com/boburning/rabbitden/issues/14), [#15](https://github.com/boburning/rabbitden/issues/15), [#16](https://github.com/boburning/rabbitden/issues/16), [#17](https://github.com/boburning/rabbitden/issues/17). | These are bounded capabilities. They do not establish the complete desktop launch/setup flow, authenticated achievement tracking, all-media support or the full F1 loop. |
| Android | Native retained-storage, selected identification and verified-output slices exist. See [#20](https://github.com/boburning/rabbitden/issues/20) and its dated evidence. | An open handoff PR or a browser view does not qualify the final Android path. Preserve actual platform and lifecycle limits. |
| Appearance, copy and terminology | Palette [#119](https://github.com/boburning/rabbitden/pull/119), writing guidance [#124](https://github.com/boburning/rabbitden/pull/124), and glossary refinements [#135](https://github.com/boburning/rabbitden/pull/135) are in the audited source. | Apply these existing owners to new screens. The latest custom mascot/wordmark has no verified integration in this prototype or application baseline. |
| Full player, community and Studio experience | [Version 24 alignment](PROTOTYPE-ALIGNMENT.md) retains the approved behavior and maps it to existing issues. | Home/Play continuation, shared Working on, richer achievements, companion/proxy, travel, guides, play-alongs, social/history features and Studio still require their native/persistent owners. Prototype demonstrations do not complete them. |

The implementation roadmap now uses this source review as its entry point. The sections below retain historical verification and original limits. Their test counts, pending results and “next” recommendations apply to their recorded candidates, not automatically to the current tree. Resolve current completion in the linked issue and implementing PR.

## Public source and live backlog

The owner authorized the public [boburning/rabbitden repository](https://github.com/boburning/rabbitden) and [RAbbitDen Project](https://github.com/users/boburning/projects/2). [Issues](https://github.com/boburning/rabbitden/issues) now own the live backlog, dependencies, blockers, and delivery status. This document preserves the dated bootstrap evidence and its limits. The separately dated CI setup below records the subset rerun for publication; it does not relabel all historical checks as new executions or complete any native product capability.

The public source is a reviewed snapshot of the existing foundation and conversation audit. Accepted decisions, all 93 scope entries, workflow contracts, and verification history remain; raw private dialogue and internal account identifiers are excluded. See [source provenance](SOURCE-PROVENANCE.md). The owner approved **GPL-3.0-or-later** on 2026-12-02; [ADR 0006](architecture/decisions/0006-project-license.md), LICENSE, and first-party package metadata record the grant. The owner also approved stable `io.github.boburning.rabbitden`, preview `io.github.boburning.rabbitden.preview`, and isolated channel data/config/cache; D23/[ADR 0004](architecture/decisions/0004-platform-delivery.md#identity-before-durable-external-builds) record that choice. Package/channel/storage implementation, migration proof, and signing/distribution qualification remain open in [#39](https://github.com/boburning/rabbitden/issues/39). Portable CI was locally validated and its first hosted run subsequently passed as recorded below. No bot activation, paid service, or release is claimed by this source-publication record.

## Reviewed palette integration — 2026-12-03

This frontend slice contributes to [#21](https://github.com/boburning/rabbitden/issues/21) (`UX-04`/`UX-05`). It applies the finalized [RAbbitDen palette](../DESIGN.md#final-palette--2026-12-03) to the existing token and shared-control owners: automatic light/dark appearance, gold primary actions with explicit foregrounds/boundaries/pressed state, blue focus and selection, neutral selected text and links, orange attention text, stronger necessary control borders, and system-color mappings in forced colors. Browser metadata and the small existing SVG mark use the same palette. Runtime workflows, state, domain contracts and the historical prototype archive are unchanged.

Local `check:frontend`, production `build`, and `check:docs` passed. A calculation against the exact implemented sRGB tokens passed **92 intended foreground/background pairs** across light and dark themes: minimum normal-text contrast **4.611:1** and minimum necessary-control/focus contrast **3.154:1**. This measures declared pairings; it does not certify arbitrary compositing, disabled opacity, artwork, the complete application, or a native engine.

The pinned Modern Web Guidance search/retrieval and installed Storybook component documentation were consulted. The shared managed preview was running newer in-progress prototype work in another source context, so it was preserved rather than restarted for this candidate. Local browser rendering and native High Contrast behavior remain unverified for this change; the PR records its independent review and exact hosted frontend/Storybook results. This does not close controller, touch, screen-reader, persisted-preference or broader native qualification acceptance in #21.

## Bounded backend and desktop inventory — 2026-12-02

Work for [#70](https://github.com/boburning/rabbitden/issues/70), alongside the existing [#9](https://github.com/boburning/rabbitden/issues/9) and [#36](https://github.com/boburning/rabbitden/issues/36) acceptance, moves complete scan diagnostics into retained SQLite attempt rows and bounded pages. Scan reports contain summary counts and an attempt ID. The private scan coordinator owns batching, failure recording, recovery, and atomic publication; native and CLI errors retain a secondary `recordingCode` when recording the original failure also fails. Cancellation must not hide that secondary failure.

The integration preserves [PR #72](https://github.com/boburning/rabbitden/pull/72)'s 50-row desktop pages, shared literal search across the selected inventory, revision matching, first-page recovery, and keyboard paging/search/retry focus contracts. The revisioned overview now includes the small `lastScan` summary, so the desktop needs no separate report read or full-snapshot command. Complete diagnostics are requested in pages for the relevant attempt. Explicit full inventory exports remain available through the core and RADen. These bounds do not establish measured large-library throughput or resumable traversal.

Local verification, including integration of [PR #73](https://github.com/boburning/rabbitden/pull/73)'s redacted workspace diagnostic export, passed **33 core/CLI tests**: seven core unit tests, ten library workflows, four scan-diagnostic workflows, and twelve CLI workflows. The CLI suite includes killing a real scanning child process, reopening its workspace, and retrying without publishing interrupted work. SQLx metadata preparation and offline compilation, both real contract exporters, native Clippy with warnings denied across the default runtime/binding targets, and both MockRuntime IPC tests passed during integration. The IPC checks cover current and prior attempt diagnostics and overview/page/summary revision agreement after a second publication. Targeted restriction lints, reasoned invariant/test-helper exceptions, and the default-feature normal/build dependency gate now enforce the documented backend boundaries; the boundary fixture verifies permitted optional/dev bindings and rejected normal/build/platform leakage.

The latest recorded frontend unit run passed **13 tests**. Local Chromium installation returned HTTP 403, so the browser stories have no new local execution result. The native smoke harness includes a **53-file** keyboard paging and second-page search scenario from PR #72, but that expanded real-window scenario has not been rerun. Hosted checks, browser-story execution, and fresh independent review of the final integrated candidate remain pending; the implementing PR owns their exact-head evidence and merge decision. Earlier sections below retain their historical results and limitations rather than being relabeled as checks of this candidate.

## Desktop channel paths — 2026-12-02

The Rust core supplies distinct defaults for stable and preview data, configuration, and cache paths. The desktop build selects its paths from its package identifier. RADen selects the same paths with `--channel`. The existing bootstrap directory remains available for explicit recovery in [#10](https://github.com/boburning/rabbitden/issues/10).

On Linux, the real stable and preview desktop builds each passed the [native inventory smoke](DEVELOPMENT.md#linux-native-inventory-smoke-test) with the matching RADen channel. A separate isolation test wrote distinct inventories into both channels and checked that the bootstrap database bytes stayed identical. Package installation, signing, durable adoption, and transfer remain in [#39](https://github.com/boburning/rabbitden/issues/39) and [#36](https://github.com/boburning/rabbitden/issues/36).

## Linux F0 native inventory — 2026-12-02

On Ubuntu 26.04 x86_64 with WebKitGTK 2.52.6, WebKitWebDriver 2.52.6, and Tauri 2.13.0, the unbundled debug build ran under Xvfb with the real WebKit WebView and GTK folder picker. The [Linux smoke test](DEVELOPMENT.md#linux-native-inventory-smoke-test) verified storage failure and reload in one process, keyboard cancellation of the picker, folder selection and scan over native IPC, SQLite inventory parity with compiled `raden`, unchanged synthetic source bytes, and inventory restoration in a fresh process. The test uses the standalone WebdriverIO client and official Tauri driver.

This run covers one Linux GTK/X11 configuration. Windows and macOS window flows, Android, physical input and assistive-device qualification, Tauri service integration, scan-job cancellation/recovery, and generated progress events remain open in the corresponding delivery issues.

## CI feedback and integration — 2026-12-02

[PR #44](https://github.com/boburning/rabbitden/pull/44) adds conservative component selection, an always-present `Required` aggregate, verified SQLx installation reuse, and selective Linux native integration. [The final PR run](https://github.com/boburning/rabbitden/actions/runs/46971281901) passed all five jobs at `1a8d40bea52f279fb4915eb183a99c7afa3b9728`, after incorporating the Windows lock change from PR #43. It merged as `19a198349fb704ac54ed2ee860617d92ddddfd95`; the concurrent PR #45 documentation/policy-comment simplification is also preserved. [The merge contract](DEVELOPMENT.md#github-actions-checks) keeps merge readiness, feature acceptance and publication evidence separate.

The [cold run](https://github.com/boburning/rabbitden/actions/runs/46970360363) built and saved the reviewed SQLx tool. The next fresh runner restored its exact 5 MB cache, verified the receipt/tool lock/application version/executable, and reused it without Cargo installation. Tool provisioning fell from **88 seconds to under one second**, plus **13 seconds** for restoration; the core job fell from **3m 34s to 1m 57s**. These two observations are not a long-term performance percentile. Both runs still checked the disposable database, offline metadata, behavior, lint and generated contracts. Frontend/browser checks also passed. The new Linux native job passed generated binding drift, both MockRuntime IPC tests and default runtime compilation in **2m 48s** and **3m 08s** respectively.

The documentation-only verification in [PR #46](https://github.com/boburning/rabbitden/pull/46) first used an intentionally broken local link: [run 46972580921](https://github.com/boburning/rabbitden/actions/runs/46972580921) failed both documentation selection and `Required`. After removing the probe, [run 46972989240](https://github.com/boburning/rabbitden/actions/runs/46972989240) passed in **40 seconds** at `822d743a31039ad10e28c8a9212991cd220da2f5`, with core, frontend and native compilation explicitly skipped. The PR records the final head's follow-up result; no permanent failing fixture or repeated full application builds are required for prose changes.

The [first explicit desktop matrix](https://github.com/boburning/rabbitden/actions/runs/46972291216) passed Linux and macOS ARM64 but exposed a Windows-only IPC fixture error: its hardcoded Unix origin was rejected by Tauri's ACL. [PR #49](https://github.com/boburning/rabbitden/pull/49) uses the built window's actual URL, preserving production permissions and the real IPC assertions; the [follow-up matrix](https://github.com/boburning/rabbitden/actions/runs/46974013957) records each corrected host result. Compilation and MockRuntime do not establish actual windows, WebView/dialog/permission behavior, Android, installation/update recovery, signing or publishing; those remain existing acceptance work in #19, #20, #21, #36 and #39.

The active [main ruleset](https://github.com/boburning/rabbitden/rules/28605586) requires a PR, resolved review threads and `Required` from GitHub Actions, blocks deletion/force pushes, and has no bypass actors. It keeps zero mandatory approval counts and does not require branches to follow every unrelated main update. Ordinary PR auto-merge and release immutability are enabled; Renovate's own dependency automerge remains disabled. The repository retains its 10 GB cache setting and existing $0 Actions hard-stop budget. Observed bot activation and remaining release acceptance belong to [#36](https://github.com/boburning/rabbitden/issues/36); configuration text alone cannot establish a running bot.

## External dependency review follow-up — 2026-12-02

[PR #47](https://github.com/boburning/rabbitden/pull/47) implements the approved review follow-up: it removes `tailwind-merge` and the separate TanStack Router CLI, scopes Tokio's test macros to core dev-dependencies, enforces Modern Web Guidance's telemetry opt-out, and adopts Renovate's maintained Vite+ grouping preset. [Hosted run 46972888280](https://github.com/boburning/rabbitden/actions/runs/46972888280) passed all five jobs at `7185ce1e6a89535bff6a01695481aa7ab8a5a691`; the merge `9f27a7f1334ce07a5c88034d9499ed737df8b054` has the identical source tree. Existing CI selection, verified SQLx tool reuse and proportionate duplicate-warning policy remain intact. [Issue #36](https://github.com/boburning/rabbitden/issues/36) retains the broader maintenance acceptance.

Local verification on Node 24.22.3/Rust 1.100.1 passed: a disposable missing-tree/new-route/watched-rename probe through the real Vite plugin; frontend formatting/lint/types, eight unit tests and production build; all nine core unit/integration tests and normal CLI compilation; Rust formatting and normal core/CLI feature-tree isolation. The npm lock removes the two direct packages and CLI-only `cac`, with no other version changes. The Cargo lock is unchanged.

The real guidance search/retrieval and error path passed with an inherited `DISABLE_TELEMETRY=0`, a checked child environment of `1`, and a tripwire that would fail on an upstream telemetry-watchdog launch. Argument, nonzero-exit and signal forwarding also passed. Renovate 45.12.1 strict configuration validation passed. Temporary probes were removed; no new test framework or permanent inventory was introduced. These Linux checks do not establish native-window/device behavior, Windows execution of the launcher or actual Renovate activation; hosted checks belong to the implementing PR's exact head.

## Duplicate-version review — 2026-12-02

[PR #43](https://github.com/boburning/rabbitden/pull/43) reviewed the twelve remaining warning groups and found one supported overlap: dirs-sys can share windows-sys 0.61.2 with the other Windows consumers. Removing windows-sys 0.101.0 and windows-link 0.101.0 shrank the lock **481 → 479** entries and all-target duplicate warnings **12 → 11**. The changed dependency chain passed `cargo check --locked --offline --target x86_64-pc-windows-msvc -p directories` with Rust 1.100.1, and [hosted CI run 46969467525](https://github.com/boburning/rabbitden/actions/runs/46969467525) passed. This is type/API and regression evidence, not Windows runtime qualification or a measured performance gain.

The detailed one-time inventory is retained in PR #43's commit history. Following the owner's question about maintenance cost, the active guidance uses [proportionate duplicate review](DEPENDENCIES.md#duplicate-version-warnings): no count target, standing inventory, repeated audit of unchanged constraints, or requirement to preserve this lock selection through future supported upgrades. The policy still reports duplicates and the existing paste maintenance warning; security/unsoundness/source/license failures remain blocking. Historical checks below retain their original counts.

## Dependency cleanup — 2026-12-02

The cleanup following [PR #41](https://github.com/boburning/rabbitden/pull/41), based on `5752afa57fbfb149ae177f94fbe82c2a45f3ce3b`, addresses concrete maintenance work in [#36](https://github.com/boburning/rabbitden/issues/36) and frontend structure in [#19](https://github.com/boburning/rabbitden/issues/19).

- **Rust graph:** direct SHA-256 use now shares `sha2` 0.11.3 with the existing graph, disables unused direct defaults, and uses the already-resolved `hex` 0.4.3 encoder explicitly. Five obsolete package versions disappear (486 → 481 lock entries, no new versions). The same offline cargo-deny comparison reduces duplicate groups 17 → 12; the desktop's paste warning remains. Specta function introspection is scoped to desktop commands, so the standalone core exporter excludes function/paste. Both generated contracts remain unchanged. Empty/million-byte known vectors and an old-binary/new-binary persisted-library smoke preserve IDs, fingerprints, first-seen fields and original bytes.
- **Rust implementation:** already-resolved `same-file` compares the retained hash handle with a path reopened through the same no-follow checks, replacing the handwritten Unix comparator/non-Unix success placeholder. Deterministic equal-size/mtime replacement and symlink-back-to-original tests pass. `std::path::absolute` replaces manual path joining, with the CLI test exercising a relative data directory. All two scanner, seven core, two CLI and two native MockRuntime tests pass, as do Clippy, formatting, core/native drift and default native compilation. Windows/filesystem runtime qualification and ancestor races remain outside this Linux evidence.
- **Frontend structure:** the existing application context now owns client selection, actions and notification state; `ApplicationStatus` renders cross-route feedback, while App owns the shell/navigation. LibraryView consumes that context instead of ten pass-through props. Query mutation callbacks replace empty-catch async wrappers; Router owns active links/current-page semantics and typed route titles. Unused raw query returns and all six unnecessary exports are removed, with copied-component provenance/license retained. Eight unit tests, formatting/lint/types, architecture and app build pass. The existing five stories now additionally cover filtered selection, active links with search filters, and picker → scan → refreshed inventory → route/warning behavior; exact hosted execution belongs to the implementing PR and linked issues.
- **Analysis and prevention:** App cyclomatic/cognitive scores fall 22/35 → 9/16; LibraryView cognitive complexity falls 20 → 13, with props 12 → 2; navigation cognitive complexity falls 12 → 6. Dead-code findings fall 6 → 0. The native unused-code gate now runs locally and in CI. Total health findings remain 18 with static estimated coverage; these are responsibility/visibility improvements, not a measured-coverage or aggregate-health pass. No thresholds, suppressions or exclusions changed.
- **SQLx setup:** `npm run db:provision` verifies source/lock digests before installing into ignored `target/sqlx-cli`. The checker requires a matching local receipt/current lock and invokes the exact local binary, avoiding Cargo's global-subcommand precedence. Missing/corrupted/stale inputs and a same-version global shadow tool were checked; schema/offline verification passes without modifying tracked metadata. An explicit mode is required, so a bare script invocation cannot regenerate metadata. The dormant tool lock updates crypto-bigint 0.7.5 → 0.7.9 and ctutils 0.4.3 → 0.4.8; neither is active in the SQLite-only CLI graph. CI uses the same provision/check commands; [development setup](DEVELOPMENT.md#sqlx-checked-queries-and-offline-metadata) replaces the manual global-install recipe. LF checkout attributes preserve the byte-verified lock. Fresh hosted execution is recorded with [#36](https://github.com/boburning/rabbitden/issues/36).

Renovate activation, real native automation/device qualification, the meaningful generated event, platform data isolation and broader feature implementation remain open. Earlier sections below preserve their original checks and dependency resolutions; the later cleanup does not relabel historical runs.

## Dependency reuse audit — 2026-12-02

The follow-up audit against public baseline `263f60b1b4c7e70bbc54d2a995dc2af67e91713d` retains the selected stack and records its [capability ownership and feature-time reuse gates](DEPENDENCIES.md#capability-ownership-and-reuse). It corrects Query's global local-only retry/reconnect policy, gates the desktop TypeScript exporter behind `bindings`, replaces the custom Fallow architecture wrapper with the dependency's native command, and expands Renovate's action/alias/cohort/lockfile coverage. Actual browser execution also exposed redundant manual Storybook annotation setup, which is removed in favor of the addon's built-in behavior. Versions and package lockfiles are unchanged.

| Audit verification | Result and boundary |
| --- | --- |
| Portable aggregate | `npm run check` passed: SQLx schema/offline metadata, six core and two CLI integration tests, Rust formatting/Clippy, generated domain contracts, frontend lint/types, **eight** frontend contract tests, architecture and app build. Two new tests prove local-offline failure policy and remote retry/reconnect recovery using actual Query observers and fake timers. |
| Native exporter isolation | Locked normal/build feature trees exclude `specta-typescript` from default desktop and retain it for `bindings`; ordinary core/CLI builds still exclude Specta/Tauri. Full Linux native compilation, generated native drift and both MockRuntime IPC tests passed with the existing host SDK. No actual window/device claim follows. |
| Dependency policy | cargo-deny 0.22.2 passed with all features: 17 duplicate groups and the existing `paste` maintenance warning remain visible. Production `npm audit --omit=dev --audit-level=high` reported zero vulnerabilities. These are scoped policy results, not a claim about every development dependency or bundled artifact. |
| Maintenance configuration | Renovate 45.12.1 strict validation and actual npm/Actions extraction confirmed the TypeScript/Vite alias and action-digest rules. Configuration validation does not establish bot activation. Fallow's dependency-use scan found no unused package. |
| Fallow gate reuse | The direct architecture command passes and the same deliberately forbidden native import fails; the temporary probe was removed. Existing configured error categories are preserved; additional package/re-export cycle visibility remains advisory. |
| Browser execution | [Run 46955855385](https://github.com/boburning/rabbitden/actions/runs/46955855385) passed both jobs at `d0f89be9a24a98cfc07442753fd968f4f41a7900`, including all five Chromium stories and eight frontend tests. [PR #41](https://github.com/boburning/rabbitden/pull/41) merged as `5752afa57fbfb149ae177f94fbe82c2a45f3ce3b` with an identical source tree. This supersedes the zero-story local attempt and first hosted [run 46954955796](https://github.com/boburning/rabbitden/actions/runs/46954955796), which exposed duplicate annotation registration. |
| Version-matched Storybook guidance | Locked `storybook skills component-docs` and `write-stories` returned the installed 11.0.1 project's instructions. AGENTS and development guidance now use this entry point without a global skill, additional service or runtime package. |

CI also gains the pinned official cargo-deny action and production npm advisory gate while retaining public standard runners, read-only permissions and no additional service spending; both passed in run 46955855385 above. SQLx CLI provisioning/schema checks in hosted CI, Renovate activation, the meaningful generated event, native automation, Android/device qualification, larger-library jobs, and external integrations remain their existing issue acceptance. The historical sections below retain the earlier six-test/browser-blocked evidence at its original scope; those attempts are superseded by the successful browser execution above.

## Portable CI setup — 2026-12-02

The new [CI workflow](../.github/workflows/ci.yml) defines two public-repository jobs: **Portable core and contracts** and **Frontend and documentation**. It uses standard GitHub-hosted Ubuntu runners, read-only repository permissions, commit-pinned official actions, and repository-owned toolchain pins. It adds no schedule, secrets, publishing, cache/artifact storage, or paid runner. [Development guidance](DEVELOPMENT.md#github-actions-checks) defines its cost and verification boundaries.

The configured command sets were exercised locally against the reviewed public source using Rust 1.100.1, Node 24.22.3, and npm 11.19.1. The local validation reused cached Cargo dependencies and installed the locked npm graph offline; it does not prove a fresh hosted download or hosted runner execution.

| Local CI setup verification | Result |
| --- | --- |
| Workflow definition | YAML parsed; event/permission/public-runner/action-pin guards checked; all 14 shell steps passed syntax checking. |
| Core and contracts | Rust formatting, eight core/CLI integration tests, Clippy with warnings denied, and generated domain-contract drift all passed with `SQLX_OFFLINE=true`. |
| Frontend | Formatting/typed lint/types, six application-contract tests, Fallow boundary/cycle checks, and production build all passed. |
| Documentation | Maintained local links passed before and after the CI documentation update. |
| Hosted execution | **Passed** on 2026-12-02: manually dispatched [run 46944219068](https://github.com/boburning/rabbitden/actions/runs/46944219068) at `ceb54dc55ae7d83386f2b717d2d613b1c5231d9d`. Both Portable core and contracts and Frontend and documentation succeeded; total duration 1m 38s. This is evidence for that exact source commit, not a claim that subsequent changes ran automatically. |

This is **a subset of the portable aggregate**: it does not run SQLx schema/metadata regeneration (`db:check`). It also does not rerun dependency advisories, Storybook browser stories, native bindings/IPC/window/dialog/device checks, emulator sessions, or package/update qualification. Historical evidence for those checks remains separately attributed below; missing early acceptance remains open. No application behavior or dependency resolution changed during this CI setup.

## Whole-conversation continuity pass

The [conversation audit](CONVERSATION-AUDIT.md) now covers the 44 visible user requests, complete attached planning text, three recovered excerpts, archived prototype research and all 132 entries of its historical official-doc ledger. It restores a dedicated player-testing workflow and detailed player/Creator/companion/travel/collection contracts, preserves conditional RomM/live-data follow-ons, and fixes roadmap ordering and the core generation command. The scope inventory now has **93 rows**. These are documentation/traceability corrections, not newly implemented native features or a fresh crawl of the RA website.

The audit adds no application code, dependencies or services. Its own [verification record](verification/conversation-audit-2026-12-02.json) distinguishes documentation/source-integrity checks from the earlier runtime/build evidence below. Existing F0/F1, browser-story, native/platform and scaling limitations remain in force.

## Authoritative-plan reconciliation

The private planning attachment revealed additional concrete omissions. [PLANNING-ADHERENCE.md](PLANNING-ADHERENCE.md) maps every original requirement category to code/evidence or unfinished work; [source provenance](SOURCE-PROVENANCE.md) retains its digest. The earlier plain-Vite tooling exception and later timing assigned to some initial tools were incorrect interpretations. The selected foundation tools and behaviors now have corrective implementation. The recorded **`npm run check` portable aggregate, native generation/drift/MockRuntime/full compilation, and desktop/narrow browser reviews passed**. The configured dependency-policy gate passed with visible warnings documented below.

The official Vite+ 1.8.0 migration, file-based Router, offline-capable local Query, shared shadcn/Base UI controls, and typed full-app Storybook scenarios are implemented. Vite+ formatting/type-aware lint/strict checks, six meaningful frontend tests, the app build, and the Storybook static build pass. Storybook browser execution is **blocked**: its attempted run executed zero stories because Chromium was unavailable and the official browser download returned HTTP 403. The [Modern Web Guidance policy](FRONTEND-GUIDANCE.md) and semantic table/progress changes are also implemented; native-engine qualification remains separate.

Specta result-object errors and the central application-error/transport boundary are implemented; regenerated native bindings and two MockRuntime tests pass. Normal core/CLI dependencies exclude Specta/Tauri. Corrected SQLx/CLI 0.9.1 with SQLite binding 0.39.1 and Jiff 1.1.0 passes checked-query/offline preparation, fresh offline compilation, schema-drift rejection, six core/two CLI tests, Clippy, and native compilation. The initial SQLite vulnerability and app Chrono advisory are gone from the checked graph. The final `pin-project-lite` 0.2.19 update removes the yanked-package warning; cargo-deny passes its configured policy with one paste-maintenance warning and 17 duplicate-version groups. Renovate configuration validation passed without activating a bot.

Fallow import/call/cycle rules pass, and a deliberate forbidden-native-import probe was correctly rejected. Current health analysis still reports 18 advisory threshold findings. These are separate outcomes; the architecture gate does not make the codebase complexity-free.

The current portable aggregate and desktop preview have been rechecked after reconciliation. Historical review results remain scoped to the changes they inspected. Real native application automation, the command-event example, Android storage/handoff, other desktop native paths, and the original index/patch/emulator/reprocessing loop remain incomplete early acceptance.

## Published Specta cohort qualification — 2026-12-02

[PR #48](https://github.com/boburning/rabbitden/pull/48) upgrades the exact published cohort to Specta/macros **2.0.0-rc.28**, Tauri Specta **2.0.0-rc.29**, and the Serde/TypeScript/util exporters **0.0.15**. Only those six resolved versions change. The registry requirements resolve against unchanged published Tauri 2.13.0, without a Git patch or handwritten exporter/application adapter change. The standalone domain contracts remain byte-identical.

Regenerated native commands accept optional `InvokeOptions` and distinguish Serde output/input shapes. `getLibrary` returns the strict serialization shape, retaining required nullable fields. Explicit result-object errors and central expected-error/transport handling remain unchanged. The existing frontend success case now checks nullable fields and `Number.MAX_SAFE_INTEGER` through a mocked invoke; this proves JavaScript transport/type preservation, not end-to-end Rust numeric bounds or out-of-range rejection.

Local qualification passed both generators and drift checks, both native MockRuntime IPC tests, default Linux desktop compilation, all eight frontend unit tests, formatting/lint/types and Fallow's unused gate. Read-only dependency trees still exclude Specta/Tauri from normal core/CLI builds and the TypeScript exporter from default desktop builds. Cargo-deny's configured policy passed using cached advisory data; duplicate warnings and the existing `paste` maintenance warning remain visible. Hosted checks belong to the implementing PR's exact head. This evidence does not certify a real window, WebView/device, package or release; [#36](https://github.com/boburning/rabbitden/issues/36) and the existing native/event delivery issues retain their remaining acceptance.

## Dependency alignment and verification

The first scaffold used `ts-rs` and omitted Query/Router/Base UI seams. A first correction added them, but the authoritative attachment required more precise behavior and initial tooling. The [dependency register](DEPENDENCIES.md) now distinguishes implemented corrections, incomplete early acceptance, and genuine feature-time dependencies. Vite+ is the selected toolchain; its correction is not an optional future migration.

The standalone Specta exporter and native tauri-specta exporter compiled and ran successfully at the original alignment, and their drift checks passed. The native exporter generates `packages/contracts/src/native.ts` from the same `command_builder` registry used for Tauri dispatch; frontend wrappers call these generated bindings. That verification used the exactly pinned Specta/tauri-specta `rc.25` and exporter `0.0.12` cohort; the later published-cohort qualification above records its replacement.

The portable aggregate, native compilation/IPC, and desktop/narrow browser reviews pass after the authoritative-plan corrections and final `pin-project-lite` lock update. MockRuntime does not exercise an actual native window, WebView bridge, folder dialog, or OS permissions.

## Delivered source and exercised behavior

| Area | Current state | Verification boundary |
| --- | --- | --- |
| Shared core | Framework-independent Rust library; SQLite through SQLx; tracked initial migration; atomic scan snapshots/history. | Core workflow tests and independent CLI smoke exercised on Linux. |
| File inventory | Read-only recursive regular-file scan, streaming SHA-256, content rehash on every scan, changed/unchanged counts, retained missing-file history, explicit read issues. | Original bytes preserved; same-size/mtime content changes detected; normal symlinks and the inventory database/journals excluded. |
| Compatibility | Every current file is `not_checked`. | No RA identity adapter, account/API call, game match, or compatibility certification exists yet. |
| CLI | `raden scan PATH`, `raden library`, `raden doctor`; global `--json` and `--data-dir`; full-name `rabbitden` binary shares implementation. | Compiled and exercised across processes; explicit success/error/usage/partial-scan exits. |
| Contracts | Specta domain types and tauri-specta native command bindings; frontend calls generated wrappers. | Both exporters and nonmutating drift checks passed; strict frontend type checking passed. |
| Frontend | Vite+, offline-capable local Query, file-based Router, shared shadcn/Base UI controls, first-run empty state, filters/details, retained scans/issues, and truthful roadmap. | Formatting/type-aware lint/types, six application-contract tests, app build, Storybook static build, and current desktop/narrow browser reviews pass. Storybook browser tests remain blocked. |
| Browser preview | Starts empty; explicit temporary sample exploration; samples never write into the real database. | No native folder access, local-service probing, account request, or simulated compatibility success. |
| Native shell | Tauri 2 commands, narrow dialog capability, local CSP, shared core-owned data directory, lazy database initialization/retry, desktop icons. | Full native Rust `cargo check` and two MockRuntime IPC tests passed. Real window/WebView/dialog/permission and package execution remain unverified. |
| Project documentation | Decision register, dependency/adherence matrix, 93-row scope, workflow contracts, roadmap, six ADRs, dynamic integration/scale contracts, development guide, implementation map. | Maintained link and audit-integrity evidence are recorded separately; scope rows are not shipped-feature claims. |
| Research preservation | 27 original prototype text files, 729,428 bytes, plus provenance and archive guide; includes 132-document historical RA coverage ledger. | All archived file hashes match prototype commit `32cffdea331302570df415fc1fb95d39a089d797`. |

## Portable verification

The implementation has six meaningful core workflow tests and two CLI integration tests. They cover source preservation/persistence, rehash correctness, missing/reappearing files, self-database exclusion, invalid roots/corrupt or newer schemas without reset, symlinks and incomplete scans, JSON command behavior, and the full-name binary.

An independent CLI smoke used temporary first-party synthetic files and a separate data directory. It exercised read-only doctor, two-file scan, unchanged rescan, same-length content mutation, missing history, process-to-process persistence, `not_checked` identity, and structured invalid-root errors. No user ROMs or private files were needed.

The root verification entry point, **`npm run check`, passed on the current corrected source** on 2026-12-02, after the application lock moved from `pin-project-lite` 0.2.18 to 0.2.19:

| Check | Recorded result |
| --- | --- |
| Rust formatting | `cargo fmt --all -- --check` passed. |
| SQLx schema/offline metadata | `db:check` passed against the tracked migrations and ten metadata records. |
| Core and CLI behavior | `cargo test --locked` passed: six core workflow tests and two CLI integration tests. |
| Rust lint | `cargo clippy --locked --all-targets -- -D warnings` passed. |
| Generated core contracts | Specta Rust-to-TypeScript contract drift check passed without modifying generated output. |
| Frontend formatting/lint/types | Vite+ formatting, type-aware lint, and strict checking passed. |
| Frontend application contracts | Six meaningful Vitest checks passed. |
| Frontend architecture | Fallow import/call/cycle gate passed. |
| Frontend production build | Vite+ production build passed. |
| Maintained documentation | 202 local documentation links resolved in the aggregate run; the final documentation follow-up passed with 210 links. |

The independent CLI smoke passed before dependency alignment; the current aggregate reran the six core and two CLI tests afterward. The new frontend tests cover offline local operations, failed-scan evidence refresh, and the generated native client's success/application-error/transport-error paths. See [the verification record](verification/2026-12-02-bootstrap.json) for the machine-readable result. Native platform checks are separate; passing the portable command does not certify them.

## Native compilation and IPC verification

The host initially lacked Linux GUI development packages. A task-local SDK built from official Debian GTK/WebKit development packages matched the installed runtime without changing host system packages. A C include/link/run smoke passed before Rust verification.

| Check | Recorded result |
| --- | --- |
| Full native shell compilation | `cargo check --locked -p rabbitden-desktop` passed with the SDK. |
| Native command generation | `npm run contracts:native` compiled real Tauri dependencies and ran the MockRuntime exporter successfully. |
| Native command drift | `npm run check:native-contracts` passed against the committed generated output. |
| Native command behavior | `npm run test:native` passed two meaningful MockRuntime IPC tests. |

The final native drift check, two IPC tests, and full runtime compile all passed after the application lock update. The IPC tests dispatch through the registered `get_capabilities`, `get_library`, and `scan_library` commands, including the `rootPath` argument and preservation of source bytes. They confirm a typed `kind: application`/`filesystem_error` result and successful lazy-initialization retry after a storage failure. These tests exercise the command registry and real core/storage code through Tauri's test runtime. They do not exercise an actual WebView, native dialog, desktop permissions, packaging, or Android.

## Independent review

A reviewer inspected the shared core/CLI, migrations, native shell, contracts, and frontend state. Three concrete findings were addressed:

- Persisted incomplete-scan warnings now restore on startup/refresh, with a retained details entry after dismissal.
- Selected file details are scoped to the displayed filtered entries.
- Native SQLite initialization is lazy so storage/migration failures reach the frontend and failed initialization can retry, instead of terminating before the error view loads.

The reviewer confirmed these source changes. A final consequential review after dependency alignment also found no blocking issue within its scope: Specta command registration/arguments/errors, Query client keys/invalidation/reload, native/fixture isolation, restored partial-scan evidence, route filters/selection, Base UI integration, and narrow permissions. Source review does not replace real native-window execution or erase the advisory complexity findings below.

## Browser review

The current corrected desktop browser preview passed first-run empty state, explicit sample exploration, file details, search clearing a filtered-out selection, and file-based route navigation with browser Back restoring the search query. Restarting the development server after the toolchain migration resolved a stale blank preview. No application error was observed in the current reviewed state.

Current **390 × 844** review passed empty and populated layouts without horizontal clipping. The semantic table retains File/Availability columns, places size under the file, and exposes a named keyboard-focusable overflow region. DOM measurements found equal client/scroll widths for the document and table region. The Base UI Sheet aligned after its transition, initially focused its close control, wrapped Shift+Tab to the last navigation link and Tab back to the close control, and returned focus to the navigation trigger after Escape dismissal completed. The temporary iframe harness was removed.

These checks exercise the web preview and its temporary sample data. They do not verify native folder access, the real WebView IPC bridge, emulator integration, or Android execution.

## Fallow analysis and remaining cleanup

[The preserved current Fallow 3.52.0 health report](verification/fallow-2026-12-02.json) analyzed **55 files and 152 functions**, with **18 functions above its default thresholds**. The tool classified three findings as critical, five as high, and ten as moderate. The strongest direct complexity findings are `App` (cyclomatic 22, cognitive 35) and `LibraryView` (cyclomatic 13, cognitive 20). The [earlier pre-reconciliation snapshot](verification/fallow-2026-12-02-pre-reconciliation.json) remains available as history.

This is **an executed advisory analysis with remaining findings**, not a clean health pass. Many findings depend on the tool's estimated-coverage CRAP score, including inferred test reachability; no measured frontend coverage was supplied, so those scores do not prove actual test coverage or a functional failure. The concrete complexity hotspots remain cleanup targets before expanding those workspaces. No thresholds were suppressed to manufacture a pass, and no extra test suite was added merely to improve a metric.

The separate `check:architecture` gate passed its import/call/cycle rules with zero detected cycles. A [deliberate forbidden-native-import probe](verification/fallow-boundary-negative-2026-12-02.json) failed the gate as intended and was removed. This verifies enforcement rather than relying on an empty positive result alone.

## SQLx and dependency-policy correction

The [SQLx evidence record](verification/sqlx-2026-12-02.json) covers ten real checked-query metadata records, positive preparation/checking, explicit `SQLX_OFFLINE=true` compilation with a fresh core compile observed, and an intentional schema rename rejected without changing either original or copied metadata. The new timestamp implementation preserves existing UTC RFC3339 values with nine fractional digits.

The SQLx CLI is provisioned from unchanged official source using the repository's reviewed tool lock; [development setup](DEVELOPMENT.md#sqlx-checked-queries-and-offline-metadata) records checksums and commands. The [final CLI installation/migration smoke](verification/sqlx-cli-2026-12-02.json) passed after its own `pin-project-lite` update to 0.2.19. Its upstream Chrono maintenance advisory is a disclosed development-tool issue, separate from the application graph.

The [final dependency-policy evidence](verification/dependency-policy-2026-12-02.json) records cargo-deny 0.22.2 exiting zero with **18 warnings**: unmaintained paste from the published Specta binding cohort and 17 duplicate-version groups. No advisory is ignored; maintenance findings remain warnings while vulnerabilities, unsoundness, source, and license errors remain blocking. No yanked-package or security/license/source error was reported by the final configured check. This is a configured policy pass, not a warning-free dependency graph or redistribution approval. The project license was pending during that run and was subsequently approved as GPL-3.0-or-later during public setup; this does not relabel the old dependency check as a new execution.

## Original bootstrap limits (historical)

- No official RA hashing/game matching, account authentication, progress refresh, award submission, emulator install/login/launch, patch application, save mutation, native observer migration, proxy process, or Creator Studio backend has shipped.
- The core collects file metadata in memory and returns complete snapshots. Pagination, streamed results, cancellable jobs, progress events, and measured large-library throughput are next foundation work. The 64 KiB read buffer is an I/O chunk, not a file-size cap.
- Files are fully rehashed; unchanged size/mtime does not bypass content reads. Scans acquire a database writer transaction so another process may receive a contention timeout rather than corrupting state.
- Incomplete scans keep older unseen observations rather than claiming absence. Per-entry freshness/scan provenance will be expanded before compatibility results depend on it.
- Normal traversal skips symlinks. Post-read validation compares retained/reopened no-follow handles through `same-file`, with deterministic replacement/symlink tests on Linux. Adversarial ancestor replacement and actual Windows/filesystem qualification remain open; the library's documented platform identity limitations still apply.
- Non-UTF-8 paths return explicit issues instead of storing a lossy identity. The JSON-number contract reports sizes it cannot represent exactly rather than rounding.
- Native compilation, generated binding drift, and MockRuntime IPC passed. Real native-window/WebView/folder-dialog/permission behavior and packaged execution remain unverified. Windows/macOS/Android runtime verification is also pending; browser review is not Android qualification.
- The original bootstrap was local. Public setup subsequently added the repository, GitHub backlog, and portable CI; the exact first successful hosted run is recorded above. Signed installers, public release packages, and paid services remain outside the evidence recorded here.
- The GPL-3.0-or-later project grant is settled in [ADR 0006](architecture/decisions/0006-project-license.md); actual bundled-artifact, signing, and distribution qualification remains open.

## Original next-slice plan (historical)

1. Complete the original early native/event proofs: real desktop window/WebView and automation, dialogs/permissions, data-directory parity, failure/retry/restart, a meaningful generated event, and the Android storage/Rust/handoff/re-entry path. Linux compile success does not qualify the other operating systems.
2. Introduce paginated SQL inventory and a core-owned durable scan job with bounded/checkpointed work, progress/cancellation/retry, and restart recovery, retaining atomic and incomplete-scan semantics.
3. Add the official system index and bounded rcheevos identification with authoritative matching data, system-aware fixtures, and source/freshness records. Do not relabel generic SHA-256 as an RA hash. Connect automatic patch discovery and the first verified RetroArch route rather than treating inventory as a finished launcher.
4. Prove the original dynamic/player milestone: change an upstream fixture and reprocess affected records without per-game edits; account for the entire requested collection; preserve user choices and recovery evidence; complete actual content handoff, observation, and progress. Portable Studio can advance in parallel within its permitted-source contract.

The [current roadmap](ROADMAP.md) and [prototype alignment](PROTOTYPE-ALIGNMENT.md) supersede the historical next-slice sequence while retaining its acceptance requirements.

The [dynamic/scaling adherence matrix](DEPENDENCIES.md#dynamic-and-scaling-adherence-audit) is a required adoption checklist before broader integrations. Current full snapshots and synchronous scans are not the final scaling architecture; remote manifests, signed snapshot activation, dependency invalidation, cache/import jobs, and download/event coordination remain unimplemented.
