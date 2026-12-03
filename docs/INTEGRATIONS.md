# Integrations, automation, and source authority

The bootstrap has **no live RA account, RA identification, emulator launch, patch, Studio runtime, RomM, or RAOfflineProxy adapter**. Its capability report says so. This document is the maintained contract for adding those integrations. [Implementation status](IMPLEMENTATION-STATUS.md) identifies what is actually implemented and tested.

Primary sources were spot-checked on **2026-12-02**. The full earlier prototype research remains pinned and dated in [the archive](research/prototype/ARCHIVE.md); that snapshot is not relabeled as a fresh exhaustive crawl.

## Integration boundaries

| Integration | Planned use | Authority and implementation boundary |
| --- | --- | --- |
| Official RA web/API | Systems, game/set metadata, supported files, progress, awards, permitted social/event/request data. | Read the documented endpoint's scope/auth/privacy. Metadata access is not runtime authentication, executable achievement logic, or write permission. |
| rcheevos | System-specific game identification; canonical supported logic/runtime validation where needed. | Pin reviewed release code. Library does not supply the application's HTTP transport; console enum membership alone does not certify support. |
| Supported emulators | Installed-build detection, launch/configuration, mode and runtime observations when actually exposed. | Integrate per platform/build/capability. Process existence/version/content title alone cannot establish account, RA identity, initialization, or loaded sets. |
| Libretro core metadata | Import supported-format, system, firmware, and feature declarations. | Combine source declarations with official RA support rules and local observations; declarations are not achievement certification. |
| Native companion | Typed local observation bridge and optional focused companion view. | Preserve pairing, connection/session epochs, observation sequence/freshness, and declared scope. Separate transport success from RA state. |
| RAOfflineProxy | Optional Casual offline preparation, lifecycle, queue/status visibility, and supported outcome reporting. | Use the real native provider/CLI. Proxy support is not RAbbitDen certification, a generic REST dashboard, or a Hardcore route. |
| RAPatches / patch tools | Reviewed compatible-copy preparation with input/output verification and RA re-identification. | Download patch material from a trusted declared source; never acquire/distribute ROMs or overwrite originals implicitly. |
| RATools / RAIntegration / AutoCR | Native authoring, compilation, runtime testing, and review handoff. | Use actual tool output and supported platform paths. A local draft or static check does not grant claims, approval, or promotion. |
| RomM / other user-selected sources | Library/source discovery, selected download-on-play, keep-local copies, and later qualified save continuity. | Optional user-owned provider; RomM is the historical first-provider recommendation. Metadata does not prove local bytes or RA compatibility. Local backup/restore/export precedes broad sync; see WF-02. |
| Guides / collections | Credited versioned content exchange and optionally existing provider-backed discovery. | Keep public revisions separate from private notes/participation; no mandatory hosted community service. |
| OS services | Credential protection, file/document selection, process/lifecycle, notifications, native capture, and packaging. | Platform-specific adapters with narrow access; no universal assumption that settings or another app's private data are accessible. |

## Dynamic data contract

The earlier design separates four kinds of input. No adapter should collapse them into a single `supported` flag or overwrite one with another:

| Input | Owner and examples | Required distinction |
| --- | --- | --- |
| Upstream facts | RA IDs/linked hashes, official set metadata, emulator release assets, documented capabilities. | What a named source says, with source revision/digest and fetch time; not proof of this device's current state. |
| Device observations | File fingerprint, installed build, process/session, exposed account/mode/initialization, cache state. | What a specific adapter observed, on a specific device/session, at a known time; not inferred from launch intent. |
| User choices | Selected roots, preferred emulator, requested mode, selected set, spoiler level, approved patch plan. | User intent and local preferences; not official state or technical certification. |
| Versioned application rules | Source precedence, capability conditions, supported operation semantics, readiness derivation. | A reviewed rule version that explains the result; not a mutable undocumented UI heuristic. |

Use stable `providerId` plus provider/entity IDs instead of titles as identity. Retain origin, source revision where available, source digest, fetched/observed timestamps, schema version, adapter version, and applicable device/account/session scope. A source's update time differs from the time we fetched it. Record both only when known; do not manufacture one from the other. Credentials and secret-bearing source URLs are excluded from this metadata.

Resolve account usernames to stable RA ULIDs and retain display names separately, so a rename does not create a second identity. Import newly available systems/games as catalog records even when their identification format or emulator adapter is unavailable. Catalog visibility and local support are separate capabilities. [Account identity](https://api-docs.retroachievements.org/v1/get-user-completion-progress.html), [system game/hash index](https://api-docs.retroachievements.org/v1/get-game-list.html).

A derived result references its inputs and the rule/adapter versions used. Changes invalidate only the affected dependency graph: a new linked-hash record, a changed local file, a new emulator build, or a session reset can make different parts of a readiness result stale. Preserve the previous result as historical evidence when useful, while visibly withdrawing its current validity. Explain unknown or stale claims instead of treating them as false or verified.

Preserve field-level source precedence from the [planning attachment](SOURCE-PROVENANCE.md#private-planning-sources): official RA identity/set facts retain their authority; supplied artwork/guide references and identity-matched optional enrichment keep their own provenance; local presentation overrides survive refresh without becoming official identity. Record conflicts and fallback reasons instead of silently choosing whichever source arrived last.

The current local inventory implements root/entry IDs, file fingerprints, and observation timestamps. It does **not** yet implement this provider evidence graph. Add the source envelope and invalidation contract with the first real metadata/identity adapter, before storing a compatibility result as authoritative.

### Declarative integration manifests

Manifests describe stable integration data; reviewed compiled adapters perform bounded operations. The minimum contract covers:

| Manifest area | Data it must preserve |
| --- | --- |
| Identity and compatibility | Stable manifest/provider IDs, revision, schema version, compatible adapter/engine versions, applicable rule versions. |
| Systems, formats, and capabilities | Supported identifiers/formats, platform/build/mode conditions, observation requirements, explicit unknown/experimental/unavailable status. |
| Releases and assets | Known upstream release channels, OS/architecture selection, source asset identity/URL, available digests/signatures, declared prerequisites and license/notice references. |
| Installation ownership | RAbbitDen, package manager, app store, or user ownership; detection method, writable scope, appropriate update authority, and restore ownership. Detection does not transfer ownership. |
| Configuration and launch | Typed configuration changes and supported launch argument fields interpreted by a named compiled adapter; expected backups/receipts and rollback behavior. |
| Observations and permissions | Fields the adapter actually exposes, freshness/session conditions, required document/process/provider permissions, native credential boundary. |
| Verification | Source references, known limitations, tested platform/build cohort, fixture/result references, and distinction between upstream assertion and RAbbitDen execution evidence. |

Reject unsupported schema/engine combinations and unknown operation types. Do not place executable scripts, arbitrary shell fragments, downloadable plugin code, or hidden fallback commands in remote manifests. New semantics require a reviewed adapter release. Updating a game label or known asset within a supported schema should not require one.

For **app-distributed remote manifest/catalog snapshots**, establish signature trust, schema/version validation, staging, atomic activation, and last-known-good rollback before enabling refresh. Retain the accepted source digest and revision. Treat explicit rollback separately from silently replaying an older fetched response. Raw upstream API imports retain the source's actual guarantees; this design does not claim RA signs ordinary API responses. A valid signature proves the snapshot's publisher/integrity, not empirical emulator compatibility.

During a prepared patch, install, travel-pack, or launch operation, pin the relevant evidence/manifest versions. A refresh can invalidate the plan and request a new reviewable plan; it cannot silently change the reviewed input, output, or operation. See [ADR 0003](architecture/decisions/0003-dynamic-integrations.md) and the [adherence matrix](DEPENDENCIES.md#dynamic-and-scaling-adherence-audit).

Stable and preview release discovery require explicit selectors in the source adapter. Verify the selected provider's release/list semantics instead of assuming a generic “latest” response includes preview candidates. Retain source/channel/OS/architecture identity and install ownership throughout detection and updates.

If a shared integration feed becomes useful, the original default is an optional cacheable static artifact containing our adapter definitions and permitted normalized public release data. Account state, credentials, local paths, game/save bytes and private projects never belong in that public artifact. Redistributing RA metadata requires its applicable usage arrangements; public API access is not a blanket redistribution grant. Existing local caches remain usable when the feed fails. This is conditional design, not a new service to operate now.

## Identity and compatibility

Official RA game identification varies by system, sometimes hashing a normalized or selected part of content rather than the complete file. The production identification adapter therefore uses the corresponding rcheevos algorithm and authoritative linked-hash metadata. The first slice's SHA-256 remains local inventory/integrity metadata. A filename, extension, title, cover, and generic digest cannot by themselves establish a supported set. [Game identification](https://docs.retroachievements.org/developer-docs/game-identification.html), [rcheevos](https://github.com/RetroAchievements/rcheevos).

The supported-files API returns a game's linked hashes and can supply labels/patch links. Preserve those fields and their source/revision, but validate applicable earning eligibility and exact runtime capability separately. Do not assume every supported file has a patch or that a proposed alternative can be produced from the user's input. [Supported game files API](https://api-docs.retroachievements.org/v1/get-game-hashes.html).

RADen can refresh one page of games and compatible hashes for a RetroAchievements system. The local index records where each game row came from, when it was captured or requested, and the source digest. The same saved hash can match a newly indexed game without reopening the local copy. Neither an empty page nor a missing row removes previously saved games. A newer row can remove that game's old hash links. [Game index and pagination](https://api-docs.retroachievements.org/v1/get-game-list.html)

Use stable source IDs for games, sets, systems, achievements, and hashes. Maintain explicit relationships for translations, hacks, editions, parallel releases, and subsets. Ambiguous matches require a visible choice or source correction. Do not merge identities merely because titles normalize to the same text.

Identification dependencies include the hashing implementation/version and any filename-sensitive input, not only file bytes. Arcade identification's case-sensitive filename stem must participate in the relevant cache key/invalidation. A renamed copy may require re-identification even when its content fingerprint is unchanged. [Game identification](https://docs.retroachievements.org/developer-docs/game-identification.html).

### Emulator and patch discovery

The initial family is **RetroArch**, followed by a verified standalone emulator family. Manage external emulators; do not silently add an embedded emulator or achievement-submitting client to fill an observation gap. Import structured Libretro core information and qualify it against official support and the actual installation instead of copying extension/firmware lists into application source. [Core metadata example](https://github.com/libretro/libretro-core-info/blob/master/snes9x_libretro.info).

Patch discovery starts with the official supported-file `PatchUrl`, then uses reusable archive/readme handlers. Match the declared source-copy requirements, stage a separate output, apply the supported transformation, verify output integrity and expected RA identity, and retain lineage. RAPatches distinguishes its whole-file source MD5 from the RA hash; multi-variant archives need an explicit intended output. Unknown conventions, missing source copies/checksums, unsupported formats, and mismatched output become specific unresolved reasons. They are reconsidered when upstream data, a parser, or local source availability changes. Overrides stay small, source-linked, and separate from imported facts. [RAPatches conventions](https://github.com/RetroAchievements/RAPatches).

## Account and session model

Keep application-local use independent of RA sign-in. RADen can store a user-supplied Web API key in the native OS credential store. An explicit RADen metadata refresh reads that key to request one game’s supported-file list. It stores the credential-free endpoint and response evidence. An explicit profile lookup uses the same Web API transport and caches the stable ULID, display name, Casual and Hardcore points, and the reported untracked flag. A named lookup does not identify the owner of the Web API key. Local key storage does not establish a valid account session. The frontend receives safe account display/status. API keys/tokens never belong in shipped JavaScript, local-storage preview records, analytics, example files, or logged query URLs. Runtime login and metadata Web API access are different contracts; no universal emulator password injection is planned.

RADen can select a saved profile for game progress using its stable ULID. The choice is local to the workspace. Refreshing a profile updates that account's saved facts. Only an explicit selection changes the account used for progress. A full backup retains the selection and its profile. Credentials remain in the device's native store.

The saved achievement-set catalog uses the links and game-scoped types from a captured V2 game response. It keeps the owning game and achievement-set IDs separate. The `core` wire type appears as Base in RADen. Planned `will_be_*` values remain distinct from active set types. A catalog row supplies metadata for local set choices. Hash compatibility, account preferences, and loaded sets each require their own evidence. [RetroAchievements achievement-set resource](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/app/Api/V2/AchievementSets/AchievementSetResource.php)

An explicit refresh requests one complete V2 game response. It uses the device-local Web API key in the `X-API-Key` header and saves the credential-free endpoint. The catalog records whether it came from an offline capture or the Web API. A failed or incomplete response preserves the last complete list. [RetroAchievements V2 set tests](https://github.com/RetroAchievements/RAWeb/blob/1c22ea314ee40118a357593f36bc2b5b765d65eb/tests/Feature/Api/V2/AchievementSetsTest.php#L154-L191)

The local subset preference stores a Bonus set default per saved account ULID and an optional choice per account, game and set. A Bonus or Challenge override applies before the default. Without an explicit Challenge set choice, RADen reports Exclude under the opt-in rule. Withdrawn or retyped sets retain their saved choices until the user clears them. Applying an effective choice to a launch requires separate copy and runtime checks.

Requested launch mode, observed mode, game identity, account state, set selection/loading, and initialization each need their own evidence. Local planning and manual acknowledgements cannot certify them. A legitimate direct runtime can have disconnect/reconnect handling; this does not turn offline cold-start proxy play into Hardcore. The official requirements also constrain resume and mode transitions, so an adapter must retain restart requirements instead of merely flipping UI labels. [Hardcore compliance](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html).

The agreed product default is one setup choice: recommend Hardcore for supported online use, keep Casual available, remember the choice, permit per-game overrides, and preserve imported emulator choices. Show requested mode before launch and observed mode separately. Ask for a clear decision when a workflow would change the meaningful preference; do not choose a mode on behalf of every future player.

Official milestones use their own semantics: Beaten depends on progression/win typing, while completion/mastery and account point history represent different concepts. Display actual upstream results or derive only where the necessary typed data exists; unknown/missing typing cannot become a percentage threshold. [Progression and win conditions](https://docs.retroachievements.org/guidelines/content/progression-and-win-condition-guidelines.html), [glossary](https://docs.retroachievements.org/general/glossary.html).

## RAOfflineProxy contract

The preserved analysis is pinned to upstream commit `8dbc28fb9092dc519306205e8969caec93296fa2` and includes file-level sources, failure checks, and documentation/code discrepancies. Read [that integration plan](research/prototype/RAOFFLINEPROXY-INTEGRATION.md) before implementing; it is a proposal based on inspected upstream behavior, not a shipped RAbbitDen adapter.

The current maintainer README describes Casual-only operation. The platform guide qualifies Windows as experimental and distinguishes particular Android emulators and Linux handheld environments. Support lists must be refreshed from sources and validated against the actual installed build; macOS/SteamOS or any unnamed target is not inferred supported from shared implementation language. [Upstream project](https://github.com/misantronic/RAOfflineProxy), [platform guide](https://raofflineproxy.com/platforms.html).

On Android the documented automation surface is a ContentProvider accessed through native APIs, with scoped control permission and status observations. Desktop/handheld paths use actual CLI/lifecycle facilities. Aggregate caching and pending-award counts do not supply absent per-game/per-award detail. Never invent `/status`, `/prepare`, `/sync`, or other localhost HTTP dashboard calls because the UI needs them. [Pinned API analysis](research/prototype/RAOFFLINEPROXY-INTEGRATION.md#what-upstream-actually-exposes).

Use the provider's `ContentObserver` notifications where available to refresh actual status instead of inventing a tight polling loop. Provider state remains aggregate; an empty queue does not prove that each game in a travel pack is cached. [Android automation API](https://raofflineproxy.com/automation-api.html).

Readiness needs the relevant identity/account/device/cache/settings evidence. Record preparation/refresh times and upstream state; do not invent a universal expiry. Before a direct route, observe proxy stop and routing restoration. A local queued acknowledgement remains pending; queue deletion/decrease alone is not server acceptance. Correlate native outcomes when exposed, preserving blocked/authentication/stale/duplicate distinctions. Keep credentials and integrity material with the native owner. Refresh the pinned contract before selecting a release for implementation.

## Creator tooling and official authority

Use portable project schemas for organization, original-source preservation, notes, plan/coverage, evidence, and review packets. Production validation integrates the canonical runtime/compiler or clearly labels a narrower supported subset. Unsupported native syntax must survive import and yield explicit diagnostics rather than approximation.

The initial source policy is **user-authored projects, permitted imports, public metadata, supported authoring files/tools, validation, and export**. A general archive of published achievement trigger logic is not an initial dependency. RA's terms distinguish reusable presentation metadata from trigger-logic reuse requiring explicit permission; establish applicable rights before implementing broader source reuse or redistribution. [RA terms](https://retroachievements.org/terms).

Public extended metadata does not supply editable trigger/Rich Presence source: the inspected RAWeb endpoint emits `MemAddr` and `RichPresencePatch` as hashes. Source-level work requires the appropriate permitted files/tool integration. [API implementation](https://github.com/RetroAchievements/RAWeb/blob/master/public/API/API_GetGameExtended.php).

Shared memory-note edits, claims, review requests, promotion, announcements, ticket responses, maintainership, and credit assignment are separate official operations. The first implementations prepare local changes, show evidence/diffs, and hand off to supported official tooling. No contact or publishing action follows merely from viewing/exporting a project. Human/official decisions bind to the revision and purpose they actually reviewed. See [Studio research](research/prototype/CREATOR-STUDIO-RESEARCH.md) and [source audit](research/prototype/AUDIT-IMPLEMENTATION.md).

## Workflow acceptance details

The [retained workflow contracts](WORKFLOW-CONTRACTS.md) carry the consequential cross-feature rules: player compatibility requests versus tester assignment and accepted hashes; optional remote-source transfers; scoped preferences; spoiler/set-change transitions; separate observation/overlay/developer controls; companion mismatch/restart recovery; travel trust reset; collection merge and deleted-shelf recovery; and distinct Creator evidence categories. Read the relevant clause before implementing that workflow. The detailed proxy analysis and companion trust reference remain required; the concise clauses do not replace their failure cases.

## Automatic, derived, and human work

| Area | Automate or derive | Human/maintainer responsibility |
| --- | --- | --- |
| Local library | Enumeration, fingerprints, changes, missing history, search/counts, proven identity matching. | Select roots; resolve genuine ambiguous identities or inaccessible files. |
| Catalog metadata | Versioned fetch/cache, source IDs, available hashes/labels, changed records, stale status. | Define source precedence; repair parsers when schemas/semantics change. |
| Emulator releases | Discover candidates from known upstreams, normalize version/OS/architecture, verify declared integrity, inspect installed version. | Trust/bootstrap a source and validate new installation/configuration families. |
| Compatibility | Match exact verified identity, apply documented capability/version constraints, explain blockers. | Unpublished hashes, empirical incompatibility, exceptions, and official testing approval. |
| Patches | Applicable-recipe selection, input/output verification, separate output creation, RA re-identification, receipts. | Curate a trusted recipe format/source; resolve missing/ambiguous prerequisites or changed patch semantics. |
| Saves and handoff | Fingerprints, provenance, comparisons, backup/keep-both plans, format checks where supported. | Resolve conflicts and select intent; validate conversions that cannot be proved generically. |
| Runtime/companion | Fresh supported observations, invalidation, correlated operation outcomes, recovery prompts. | Add an actual integration when an emulator exposes no required observation. |
| Offline | Read actual preparation/queue/lifecycle state and enforce supported transitions. | Obtain native permissions and perform any upstream-required user setup; investigate unsupported devices. |
| Studio structure | References, deterministic validation, fixture replay, source diffs, evidence freshness, export completeness. | Memory meaning, stable game coverage, fair scoring, design, wording, rights, external review/approval. |
| Guides/events/community | Revision history, source links, current event metadata when exposed, private/public export separation. | Attribution, editorial accuracy, spoilers, moderation, and official event submission. |
| Dependency maintenance | Discover changes, produce reviewable updates, run affected contracts/fixtures, summarize release implications. | Review consequential semantic/platform changes and unresolved failures. |
| Release qualification | Reproducible commands, artifact digests, generated notices, smoke-test collection. | License/distribution choices and actual unsupported-platform validation; no fabricated device evidence. |

“No manual updates” is not a promise. The goal is to make routine content changes data-driven and concentrate human work on real ambiguity, external authority, and adapter changes. New data should not require a per-game code path or PR. New upstream semantics may require one.

### Agreed automation defaults

Once the user selects library locations, routine metadata refresh, changed-file identification, unknown-hash rechecks, patch discovery, emulator-update checks, readiness/progress refresh, and condition-based retry should run automatically. The current F0 slice does not implement those background adapters/jobs yet.

| Operation | Default when its supported integration exists |
| --- | --- |
| Prepare a launched game | Automatic within the user's established library policy, preserving originals and verifying the output. |
| Prepare selected games | One batch action with progress and grouped exceptions, not repeated per-game confirmations. |
| Prepare every alternate copy | Optional setting. |
| Check/download eligible emulator updates | Automatic where supported; application obeys the recorded installation owner. |
| Apply updates or configuration changes | Coordinate with active sessions, backups, ownership, and recovery. Preserve unrelated settings. |
| Change a meaningful preference | Ask once at the relevant decision, remember it, and preserve subsequent explicit choices. |

Reviewed operation inputs and receipts make automation explainable; they do not impose a new approval dialog for every supported operation already authorized by policy. Rebuild an invalidated plan when its inputs change, and ask only when the change exceeds the established policy or changes meaningful intent.

### Exception ownership and reprocessing

| Owner | Examples | Resolution path |
| --- | --- | --- |
| User | Missing folder access/source copy, account interaction, conflicting saves. | One focused local action. |
| Maintainer | Parser defect, changed package/configuration convention. | One shared adapter/rule repair. |
| Upstream | Missing accepted hash, broken patch link, incomplete metadata. | Source correction or a documented bounded fallback. |
| Temporary | Rate limiting, network/device unavailability. | Retry when relevant conditions permit. |

Group exceptions by root cause, source revision, and adapter version, with an affected population. When a rule or source changes, automatically revisit dependent records. A newly accepted hash can resolve an old unknown without reimporting the game. Preserve the specific cause and next action while unresolved; do not manufacture hundreds of unrelated game tasks from one integration failure.

### Maintenance pipeline and local measures

Development maintenance covers upstream releases/documentation/API-schema drift, patch-link and artifact availability, representative adapter fixtures, generated bindings/schema consistency, dependency updates, structural rules, and grouped repair work. Conforming data changes can update imported data; behavioral drift creates a focused repair task with an affected family and reproduction evidence. No recurring hosted task is currently active.

Measure complete populations locally or in development runs: identified/all scanned copies; preparation candidates, eligible inputs, successful outputs and unresolved reasons; imported/all discovered records; release-detection delay; fresh/stale observations; routine user actions; maintainer interventions per integration family; affected records resolved by a rule change; and interrupted-work recovery. Keep denominators visible and include difficult cases. These measures do not require user-library telemetry.

## Refresh and scale rules

These rules are adoption gates, not a claim that the current scanner is already optimized for arbitrary library sizes.

| Workload | Required architecture | Gate and evidence |
| --- | --- | --- |
| RA indexes and detail records | Persist a reusable index; import detailed records on demand; use documented bulk/paginated endpoints and conditional requests where supported. Refresh by data type/use, not one universal timestamp. | Before catalog-wide matching/account refresh. Verify offline cache reads, partial refresh, failed schema parsing, and last-known-good retention. |
| Derived state | Reference input/file/source/adapter/rule versions and invalidate only affected results. | Before caching identity/readiness. A size/mtime match alone cannot certify unchanged bytes, and a UI cache cannot own official state. |
| File scans | Stream enumeration and content into staged/checkpointed work; bound metadata memory and outstanding work. | Before large-library/background-scan claims. Preserve complete versus incomplete scan semantics, identity, and atomic published results when a job cancels or restarts. |
| SQL and IPC | Indexed filter/sort queries with stable page/cursor contracts and separate aggregate counts. | Before broad imports or large-library UI claims. Avoid full-table arrays crossing IPC for each filter or progress event. |
| Fetches/downloads | Deduplicate requests and content transfers by appropriate source/account/input key; batch when supported; enforce disk/network/CPU budgets with battery/power-aware scheduling. | Before automatic refresh/install/travel preparation. Keep private account scopes isolated and honor upstream backoff/rate limits and platform constraints. |
| UI observation | Coalesce progress and entity updates; invalidate affected Query keys; render bounded pages/windows as needed. | Before continuous jobs or companion streams. Avoid one event/render per byte/file condition and avoid duplicate polling owners. |
| Durable jobs | Persist states, attempt identity, input versions, checkpoints, cancellation requests, retry policy, and interrupted recovery. | Before long-running remote refresh/download/patch/preparation work. Confirm cancellation and restart behavior without claiming a canceled write completed. |
| Android work | Native storage handles and lifecycle-aware scheduling with resumable core operations. | Before Android background-work support. A desktop path or long-lived web view does not meet this gate. |

An initial job model should distinguish queued/running/completed/failed/canceled/interrupted work, with explicit waiting/retry state when needed. Do not add a separate queue per feature. Core-owned jobs coordinate the same identity/cache/download owners used by library, companion, travel packs, and Studio. Keep the amount of queued work bounded; persistence is not a reason to enqueue an unlimited catalog at once.

Use coalesced filesystem/provider notifications for prompt invalidation, plus bounded periodic reconciliation to recover changes when events are missed. Reuse the core job owner; an always-running daemon or external scheduler is not required. Select cadence from source support, usage, power state and measured workload. Refresh relevant account/progress data after play or on view opening when stale; frequently used details and broad indexes can have different schedules. Recheck unresolved identities when relevant hash indexes change.

One upstream modification timestamp may not cover hash, art, guide and achievement changes. Treat cursors and conditional responses according to their documented scope, compare source digests where useful, and reconcile uncovered data within rate limits. A fetched timestamp never proves every dependency is unchanged. These retained rules come from the [attached refresh/scaling plan](SOURCE-PROVENANCE.md#private-planning-sources); no background job or source monitor is active in F0.

The current writer transaction spans scanning to serialize concurrent updates. A staged implementation must define per-root generations and publish ordering before shortening that lock; simply moving the transaction after the scan can reintroduce stale overwrite races. Measure writer occupancy and preserve first-seen identity, incomplete-scan retention, and deterministic reconciliation while moving long I/O out of publication transactions. Incremental discovery may use size/mtime as hints, but those hints cannot by themselves certify unchanged content.

A buffer size is not a maximum game-file size. A UI page size is not a catalog limit. Keep user-adjustable operational preferences distinct from protocol/integrity invariants. Define and measure representative memory, query latency, cancellation latency, responsiveness, and recovery on the qualified platform cohort before making performance claims.

The bootstrap currently streams file bytes but accumulates scan metadata, performs complete rehashes, returns whole snapshots, and has no durable job, cancellation, or progress stream. Those limitations are also documented in the [core README](../crates/rabbitden-core/README.md). They must not quietly become the final scaling architecture as new integrations are added.

Distribution/update trust and dependency licensing must be resolved before shipping external artifacts. [Dependency/tooling adoption](DEPENDENCIES.md) remains distinct from product capabilities. The current bootstrap configures no recurring cloud task or hosted service.

## Primary-source register

| Source | Reviewed scope on 2026-12-02 |
| --- | --- |
| [RA game identification](https://docs.retroachievements.org/developer-docs/game-identification.html) | Per-system hash behavior; generic digest distinction. |
| [rcheevos README](https://github.com/RetroAchievements/rcheevos) | Canonical runtime/hash library, client-owned HTTP, release/master preference, console enum qualification. |
| [Supported files API](https://api-docs.retroachievements.org/v1/get-game-hashes.html) | Documented read endpoint, credential type, linked hashes/labels/patch fields. |
| [Game/hash index](https://api-docs.retroachievements.org/v1/get-game-list.html) and [account progress](https://api-docs.retroachievements.org/v1/get-user-completion-progress.html) | Cached catalog import and stable account ULID. |
| [Libretro core metadata](https://github.com/libretro/libretro-core-info/blob/master/snes9x_libretro.info) and [RAPatches](https://github.com/RetroAchievements/RAPatches) | Importable declarations and archive/source-checksum conventions. |
| [RA terms](https://retroachievements.org/terms) and [extended metadata implementation](https://github.com/RetroAchievements/RAWeb/blob/master/public/API/API_GetGameExtended.php) | Source-reuse boundary and hash-only public source fields. |
| [Hardcore compliance](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html) | Runtime obligations, resume/mode transitions, disconnected queueing distinction. |
| [Progression/win policy](https://docs.retroachievements.org/guidelines/content/progression-and-win-condition-guidelines.html) | Typed beaten semantics. |
| [RA glossary](https://docs.retroachievements.org/general/glossary.html) | Terminology reference. |
| [RAOfflineProxy README](https://github.com/misantronic/RAOfflineProxy) and [platforms](https://raofflineproxy.com/platforms.html) | Casual-only project scope and qualified platforms; no new native execution. |
| [Tauri architecture](https://v2.tauri.app/concept/architecture/) and [prerequisites](https://v2.tauri.app/start/prerequisites/) | Shell/core model and host native prerequisites. |
| [Android SAF](https://developer.android.com/guide/topics/providers/document-provider) and [background work](https://developer.android.com/develop/background-work/background-tasks) | Native document handles and lifecycle-specific work boundaries. |
| [Proxy Android automation](https://raofflineproxy.com/automation-api.html) and [Android page sizes](https://developer.android.com/guide/practices/page-sizes) | ContentObserver update mechanism and early native-library compatibility proof. |

The earlier complete documentation snapshot and all other linked research claims retain their own dates/commits in the archive. Release-specific facts need a refreshed primary-source check when implementing the associated adapter.
