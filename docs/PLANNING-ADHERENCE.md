# Adherence to the authoritative implementation plan

Implementation statements in the original audit sections are dated evidence. For the December 3 source comparison and current prototype requirements, use [implementation evidence](IMPLEMENTATION-STATUS.md#source-review-for-prototype-alignment--2026-12-03) and [version 24 alignment](PROTOTYPE-ALIGNMENT.md). Linked GitHub issues own subsequent delivery status. The original requirements and recorded results remain intact.

Audited **2026-12-02** against the private planning attachment: **1,352 lines, 92,091 bytes**, SHA-256 `8d9cd1e1ef2bb671a6e7d655dcb76c8b18513636516b727ccaf810d3b34aad4b`. The raw dialogue stays private; [source provenance](SOURCE-PROVENANCE.md#private-planning-sources) identifies the reviewed evidence. `L…` below is a historical line locator in that privately retained original. Each row states the requirement directly so the public contract does not depend on access to the conversation.

The later [conversation continuity audit](CONVERSATION-AUDIT.md) extends this review to the complete visible user-request sequence, recovered early excerpts and prototype research. It restores detailed workflow contracts and corrects roadmap/contributor wording; it does not supersede or mark the original foundation acceptance complete.

Later explicit user choices still apply: **RAbbitDen**, **RADen / `raden`**, rabbit branding, and **no additional spending now**. Those supersede the attachment's working-title and potential-future-spending suggestions. The public repository is settled as [boburning/rabbitden](https://github.com/boburning/rabbitden), and the owner approved **GPL-3.0-or-later** during public setup on 2026-12-02; [ADR 0006](architecture/decisions/0006-project-license.md) resolves the earlier pending state. The owner subsequently approved stable/preview identities and isolated channel data in D23/[ADR 0004](architecture/decisions/0004-platform-delivery.md#identity-before-durable-external-builds); implementation and signing/distribution qualification remain open. GitHub owns live work status; this audit preserves original acceptance and dated implementation evidence.

## Audit conclusion and status vocabulary

The repository implements a useful **F0 preparatory inventory slice**. It does **not** complete the original production-foundation milestone. The original plan required an end-to-end player/recovery path, an automatically refreshing integration loop, and early native platform proofs. A scanner, mock IPC tests, and a responsive preview cannot stand in for those outcomes.

The attachment also exposed real implementation/documentation drift: the first scaffold did not establish all the selected foundation tools, and earlier documentation incorrectly described some omissions as original deferrals. In particular, the “plain Vite is an explicitly allowed alternative” claim was incorrect. At L129, plain React/Vite describes a frontend without a full-stack framework; L14/L31 explicitly select **Vite+** as the initial development toolchain.

Use these distinctions when reporting progress:

- **Implemented / exercised:** code exists and the stated check actually ran; the platform and test-runtime boundary remains explicit.
- **Correction in progress:** the agreed behavior is being restored, with new checks still required.
- **Incomplete early acceptance:** the plan required it in the initial foundation, but it has not been proved. This is not an originally agreed later feature.
- **Originally feature-time / conditional:** the plan explicitly placed it at the relevant feature or distribution need.
- **Owner decision / blocked access:** an actually unresolved credential-custody, spending, or unavailable-platform issue; routine engineering choices do not go back to the user. The license, public repository, stable/preview application identities, and channel-isolation policy are settled.

Current correction and verification results belong to [implementation status](IMPLEMENTATION-STATUS.md), the [verification record](verification/2026-12-02-bootstrap.json), and the [dependency register](DEPENDENCIES.md). Prior-scaffold successful checks remain useful history; they must not certify later Vite+/SQLx/Specta/client changes automatically.

## Foundation dependency traceability

| Original statement | Evidence and current disposition |
| --- | --- |
| L14/L31/L43: Vite+ in the first scaffold, including formatting, type-aware linting, strict checking, and tests. | Corrected through the official Vite+ 1.8.0 migration. Formatting/type-aware lint/strict checking, eight meaningful frontend tests, and the application build pass. [PR #41](https://github.com/boburning/rabbitden/pull/41) records the current execution evidence. The original plain-Vite interpretation was incorrect. |
| L15/L78/L86/L88: exact compatible Specta cohort; typed result objects for expected errors; a command/event/error example; generation isolated at the application boundary. | Result-object commands, tagged errors, client translation, regenerated bindings, and two MockRuntime tests now pass. Normal core/CLI dependencies exclude Specta/Tauri. A meaningful event example remains unproved. |
| L96/L111/L113: Query around the generated client, local operations work offline, typed Rust errors translate once into Query's error model. | Corrected local `networkMode: "always"`, central typed application/transport error handling, client-keyed caches, and failed-scan refresh have focused Vitest evidence. Remote network defaults remain unchanged. |
| L125: file-based TanStack Router with generated relationships. | Corrected route files/plugin-generated tree are checked in and pass strict checks/build. Native platform deep links are not implied by frontend routing. |
| L17/L133/L139: shadcn/Base UI shared components and centralized tokens before porting screens. | Repository-owned Button/Input/NativeSelect/Sheet controls now exist with upstream MIT notice/source provenance and retained design tokens. Direct Base UI alone had been partial adherence. |
| L19/L164/L171/L177: Storybook, the same typed fixture client, Vitest integration, and version-matched development guidance. | Five Storybook scenarios and eight application-contract tests passed in [CI run 46955855385](https://github.com/boburning/rabbitden/actions/runs/46955855385). The full-app stories cover offline/error/partial-scan behavior through the typed fixture client. [PR #41](https://github.com/boburning/rabbitden/pull/41) removes redundant Storybook 11 annotation setup and configures the exercised, locked `storybook skills` guidance. This supersedes earlier zero-story/blocked browser attempts; optional MCP/global skills are not required. |
| L20/L187/L202: native application automation through WebdriverIO/Tauri, test-only plugins. | The [Linux native inventory smoke](DEVELOPMENT.md#linux-native-inventory-smoke-test) exercises the real GTK picker, WebKit IPC, storage retry, scan, CLI parity, and restart through the official external driver. The Windows run in #19 supplies representative native evidence on one Windows WebView2 host. The same issue tracks generated events and support limits. |
| L214: Fallow enforces a few concrete dependency boundaries, alongside compiler checks. | Import/call/cycle rules pass with zero cycles; a forbidden-native-import negative probe fails as expected and is removed afterward. Subsequent cleanup reuses Query/Router behavior, separates component responsibilities, removes all six unused findings, and adds the native unused-code gate. Eighteen estimated-coverage health findings remain advisory; no metric suppression or clean-health claim. [Cleanup evidence](IMPLEMENTATION-STATUS.md#dependency-cleanup--2026-12-02). |
| L22/L229: cargo-deny from the first Rust workspace. | Configured and executed; SQLite/app Chrono/yanked-pin findings were corrected. The dated cleanup and [PR #43 review](https://github.com/boburning/rabbitden/pull/43) removed avoidable SHA-256/Windows versions. [Duplicate warnings remain informational](DEPENDENCIES.md#duplicate-version-warnings), without a count target or standing inventory. Advisory/source/license policy stays enforced. This was missed early acceptance, not originally release-time work; a policy pass does not imply a warning-free graph. |
| L249/L250/L251: SQLx checked queries, committed offline metadata, one schema refresh/check command. | Corrected SQLx/CLI 0.9.1 has ten real metadata records; prepare/check, fresh explicit-offline core compilation, and intentional-schema-drift rejection with metadata preservation pass. Six core/two CLI tests, Clippy, and native compile also pass. Runtime tests still own semantic correctness. |
| L25/L304: Renovate once initial dependencies exist, with compatibility-based groups. | Local configuration exists and Renovate 45.12.1 validation passed. Bot installation/access and activation still require verification on the public repository; no active bot, recurring paid service, or automerge is implied. |
| L24/L294/L298: current version-matched documentation access via Context7 and official fallback. | Preserve this development convention and use installed-version evidence. It is not an application dependency or permission to add an in-app agent. |
| L23/L152/L154/L156: CodeMirror, Table/Virtual, and form helpers at their actual feature boundary. | These are legitimately feature-time additions. Table/Virtual cannot replace paged SQL or justify loading an entire library. |
| L230/L327: nextest, custom plugins, distributed jobs, extra global state, and large orchestration only when useful. | Correctly unintroduced. Local durable application jobs remain required by the scale plan; they are distinct from distributed job infrastructure. |

## Dynamic behavior and scale traceability

These contracts are specified in [INTEGRATIONS.md](INTEGRATIONS.md) and [ADR 0003](architecture/decisions/0003-dynamic-integrations.md). Most remain **unimplemented**, because this slice has no live RA/catalog/emulator/patch adapters.

| Original statement | Preserved requirement and current evidence |
| --- | --- |
| L383/L399: separate facts, observations, choices, and rules; preserve source/ID/time/revision/digest/adapter version. | Local IDs/fingerprints/timestamps exist. Full provider evidence and derived dependencies are not implemented. |
| L397/L416: stable RA account ULID; renamed accounts keep identity; unknown/new systems remain visible as catalog data. | Add to account/catalog contracts before their implementation. Unknown support is distinct from absent metadata. |
| L405/L409: cached system game/hash indexes, on-demand detail imports, account-specific sync layered over shared catalog. | No live cache/index exists yet. Routine new games/hashes must enter through imports rather than per-game code changes. |
| L493/L497: import Libretro core metadata, combine it with official support and actual observations. | Required integration source contract; declarations alone cannot establish compatibility. No such adapter exists yet. |
| L518/L527: installation owners are app, package manager, store, or user; one integration failure covers its affected population. | Preserve all four owners in manifests/operations. Current fixed unavailable-capability flags are not a manifest engine. |
| L533/L537/L562: follow official patch references and supported archive/readme conventions; match full-file input requirements, stage output, verify expected RA identity, retry when underlying data improves. | Required reusable patch-discovery pipeline; no patch adapter exists. A missing prerequisite is not automatically permanent per-game maintainer work. |
| L577/L590: validate/sign/version our distributed integration artifacts, retain last working snapshot; a shared feed is optional and local caching comes first. | Required if app-distributed feeds are introduced. This is not a mandatory hosted backend or a claim that upstream API payloads are signed. |
| L607/L613/L615: name-sensitive hashing and hash-engine versions participate in cache invalidation. | Required future RA identity cache keys. Current whole-file SHA-256 is only inventory evidence. |
| L643/L647: proxy ContentObserver notifications and aggregate-only provider boundaries. | Preserve event-driven observations where exposed; an empty queue does not establish per-game cache readiness. No native proxy adapter exists. |
| L655: `MemAddr` and `RichPresencePatch` public fields are hashes, not editable source. | Do not turn metadata into source imports. Use permitted authoring files/tools for source-level Studio work. |
| L669/L674/L678: classify user/maintainer/upstream/temporary exceptions, group by cause/source revision/adapter version, reprocess affected records after a fix. | Exception ownership/grouping/reprocessing is a missing implementation capability, retained as foundation acceptance. |
| L736/L747: maintenance monitors upstream release/docs/schema/patch availability, fixtures, generated outputs, and grouped repair work. | Local compiler/contract checks exist. Dependency updates alone do not fulfill this broader pipeline; no recurring service is active. |
| L757/L767: visible whole-population denominators and maintenance/recovery measures. | No full identity/preparation population metrics exist. Measures stay local/development-side and do not require user telemetry. |

The scanner streams file bytes. The shared core persists job state, progress, cancellation, and retry. It stages file and diagnostic observations in bounded batches and writes the inventory at publication. Reports contain counts and an attempt ID; diagnostic pages retain the full saved evidence. The desktop uses indexed inventory/search pages and revisioned overview counts. The scanner still hashes every present file. Remaining scale work includes resumable checkpoints, representative memory/latency qualification, deduplicated downloads, filesystem/provider event reconciliation, and dependency invalidation for future derived state. Preserve content integrity, concurrent scan ordering, and incomplete-scan semantics as that work lands.

## Product, platform, and operating defaults

| Original statement | Agreed default / actual state |
| --- | --- |
| L809/L828: identify existing games, prepare supported copies, launch and observe **external emulators**. | Product boundary is external-emulator management, not an embedded emulator. RA identity/preparation/launch/progress remain unimplemented. |
| L1115/L1117/L1127: player workflow first, portable Studio in parallel, RetroArch first then a verified standalone family. | Preserve that order and RetroArch default. Exact supported build/format/OS cohort is an engineering qualification task; it is not a fresh user preference to solicit. |
| L1135/L1137: real builds/native paths on all four platforms early; Android storage/handoff while the codebase is small. | Linux native compilation and MockRuntime tests exist. Real native window automation, Windows/macOS native operations, and Android native build/storage/handoff remain incomplete early acceptance. |
| L853/L961: Android retained folder access, Rust identification, permitted prepared output, real emulator handoff/re-entry, actual native dependencies and page-size compatibility. | No Android implementation/build proves these yet. A browser iframe is not evidence for any of them. Include 16 KB native-library qualification in the Android spike. |
| L1154/L1160/L1171: direct distribution first, conventional Windows installer, signed/notarized public macOS build, one Linux package with AppImage as candidate, direct APK, preserve F-Droid compatibility. | No package/release has shipped. Keep channel-specific install/update adapters and FLOSS-friendly choices; store inclusion is not promised. Later no-spending instruction blocks purchases, not documentation of release requirements. |
| L967/L977/L1330: settle package/channel/signing ownership before durable external builds accumulate data. | D23 approves stable `io.github.boburning.rabbitden`, preview `io.github.boburning.rabbitden.preview`, and separate channel data/config/cache under the verified `boburning` account. The desktop and CLI resolve separate channel paths. Android and release packages, explicit bootstrap adoption and transfer, and signing custody remain open in #39/#10/#36. |
| L990: distinguish replaceable cache from user work; define migration backup/recovery/schema-reader compatibility. | Initial SQLx migration/persistence and failure handling exist. A real application/schema upgrade with backup/restore/downgrade compatibility is still unproved. |
| L1209: free application, public-source direction, local data, no required app account/activity telemetry; deliberate diagnostics and optional later donations/sync. | Local-first/no-account/no-telemetry code and policy align. The public repository is authorized under boburning/rabbitden, GPL-3.0-or-later is selected, and D23 approves stable/preview identities. Signing and package-distribution qualification remain open. |
| L1227/L1243/L1254: routine maintenance automatic after root selection; prepare launched games within policy; one batch action, grouped exceptions, no per-game prompts. | No background/prepare/update operations are implemented. Preserve these defaults in the operation policy instead of adding repeated confirmation to ordinary supported work. |
| L1262/L1269: original files stay, separate prepared lineage, save/config backups, keep conflicts, separate save states, coordinate with active sessions. | Read-only source preservation is exercised. Save/patch/config/update operations and recovery remain planned; local backup/restore/export precedes broad cross-device save sync. |
| L1278/L1282: ask mode once, recommend Hardcore for supported online use, remember it, allow per-game override, preserve imported choices, show requested versus observed. | Policy is retained; no onboarding/account/emulator mode implementation exists yet. Proxy routes remain explicitly Casual. |
| L1299/L1301: Studio starts with user-authored/permitted imports, public metadata, supported tools, validation/export; no dependency on a general archive of published trigger logic. | Source-reuse permission is an explicit product gate. Broad source import is not authorized merely because metadata is public. Portable Studio remains planned. |
| L1313/L1314: keyboard/touch baseline, early core controller browsing/selection/launch; dense Studio keyboard/mouse first, television layout later. | Browser keyboard/focus and narrow-layout checks exist. Real controller navigation and device/touch/screen-reader qualification remain incomplete. |
| L1016/L1040: workflow outcomes/contracts/capabilities/failures/completion evidence, plus actual player/creator validation. | The scope inventory and archived prototype preserve reference material. Full per-workflow implementation contracts and real participant validation are not yet completed. |
| L1048/L1059: actionable local diagnostics and representative mixed/disc/removable/interrupted/Android workloads. | Structured local errors/basic doctor exist. A redacted support package and measured workload suite are planned; no large-library performance claim is made. |

## Original foundation acceptance

**Overall status: incomplete.** F0 is a preparatory sub-step. The original first milestone crosses the foundation, identity, preparation, emulator, and platform tracks; it is not complete merely because those tracks are written down.

The dynamic-loop acceptance at L775 requires all of the following:

1. Routine new games/hashes/artwork references/conforming releases flow through data without application-code changes.
2. Readiness is traceable to current facts and observations.
3. One rule fix reprocesses every affected record.
4. User preferences survive refreshes.
5. Partial upstream failures preserve usable cached data.
6. Unknown cases stay discoverable and can resolve automatically later.
7. Completion accounts for the entire requested collection, including unresolved cases.

The concrete proof at L783 is **a real system index → local scan → automatically discovered patch path → actual emulator integration**, followed by a changed upstream fixture/refresh that updates affected records without individual game edits. None of the upstream/patch/emulator portion is implemented yet.

The full production-foundation acceptance at L1082 adds complete collection accounting, actual content handoff/observable emulator state, preservation through interruption, shared native/fixture contracts, a real desktop workflow plus Android storage/handoff and other desktop native operations, and reopening/migration/update durability. The initial typed SQLite/UI/Storybook/native/Android combination at L333 and L946 is also part of this proof.

Existing persistence, source preservation, generated contracts, fixture isolation, corrected frontend tooling, and five passing Chromium Storybook scenarios contribute to that milestone. Real native application automation, the Android path, the meaningful event proof, the dynamic integration loop, and broader recovery/update behavior remain open and must be reported as such. Portable Creator authoring can proceed in parallel once its own contracts are ready; advanced live tools keep their separate platform gates.

## Later frontend guidance request

The user subsequently required [Modern Web Guidance](FRONTEND-GUIDANCE.md). It is recorded as a later addition, not retroactively attributed to the attachment. The repository pins the development CLI, exposes search/retrieval commands, and applies semantic table/progress and compatibility guidance. Shared shadcn/Base UI controls remain the interaction owners. Chromium story execution now has the evidence above; cross-engine qualification and measured performance remain separate requirements that guidance adoption does not supply automatically.

## Reconciliation rules

Update the relevant GitHub issue and attach actual evidence when a capability is completed; update this contract when its meaning changes. Do not rename a missed early requirement into an optional future feature, substitute a different test boundary without saying so, or change the user's defaults to avoid implementation work. Engineering details such as compatible versions, fixtures, parsers, migration code, and adapter mechanics remain the implementation team's responsibility. The public repository, GPL-3.0-or-later grant, stable/preview identities, and channel-isolation policy are settled. Preserve the separate signing-custody/distribution qualification and no-spending boundaries.
