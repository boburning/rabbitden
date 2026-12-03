# ADR 0003: Dynamic integrations with explicit capabilities

- Date: 2026-12-02
- Status: Implementation baseline
- Related decisions: D07, D08, D12, A05, A12, A13

## Context

The application must grow across games, systems, emulators, and platform versions without hand-maintaining an app release for each data change. Upstreams do not provide a uniform API, and a generic “supported” label would hide material limitations.

## Decision

Separate four kinds of input: **upstream facts, device observations, user choices, and versioned application rules**. Fetch authoritative facts through documented APIs or versioned project sources. Normalize them in the core with stable provider/entity IDs, origin, source revision/digest, fetch or observation timestamps, schema version, and adapter version. Preserve unavailable fields as unknown. Requested mode remains user intent; observed mode remains device evidence; an app rule explains how the evidence becomes a result.

Derived identity, readiness, and compatibility records retain their input references and the adapter/rule versions that produced them. A changed file, linked-hash snapshot, installed build, account/session, or rule invalidates its dependent result rather than triggering an unbounded global refresh. The local SHA-256 inventory is one input; it is not an RA hash or source-catalog signature.

Use **declarative integration manifests** for stable data and a small number of compiled adapter families for behavior. Manifests carry identity, systems/formats, conditional capabilities, release channels/assets, installation ownership, configuration/launch recipes, observable fields, required permissions, verification evidence, and supported engine/schema/rule versions. They cannot supply arbitrary scripts, shell interpolation, dynamic library code, or a generic “run this command” escape hatch. A new executable behavior requires a reviewed application/adapter change.

Installation ownership distinguishes RAbbitDen, package manager, app store, and user. Account identity uses stable provider IDs such as RA ULIDs; display-name changes do not create a new account. Newly imported systems remain visible as metadata even without implemented support. Filename-sensitive algorithms and hash-engine versions belong in identity dependencies.

Cache usable snapshots locally. Validate app-distributed manifest snapshots against schema and engine compatibility, verify their signatures through an explicit trust root, stage them, then atomically activate a version. Retain the last-known-good version and an explicit rollback path. Signature verification establishes publisher/integrity trust, not the correctness of a compatibility claim. Do not imply that ordinary RA API responses are signed; those imports retain their actual origin, digest, and transport/source evidence. Failed refreshes and validation errors must not erase the previous snapshot or fabricate an empty catalog.

Runtime evidence refines a manifest claim; neither a release name nor a system enum alone certifies a setup. Hold reviewed operation inputs stable while an operation runs. If changed inputs invalidate a prepared plan, surface the change before execution instead of silently applying a new recipe to old approval.

Pin third-party runtime/compiler code to reviewed published releases/commits. Automated dependency tooling can discover changes, prepare a concrete update, and run relevant contracts/fixtures; it cannot infer semantic compatibility from a green version bump alone. The [dependency register](../../DEPENDENCIES.md) preserves the chosen toolchain and exact adoption gates. Live source discovery, remote manifests, and recurring refresh are future operations, not enabled jobs in the bootstrap.

## Scaling requirements

Persist cached RA indexes and import detailed records on demand. Use actual bulk/paged endpoints and conditional requests where supported. Batch work, deduplicate identical fetch/download requests within the correct account/privacy scope, coalesce observable events, and bound disk/network/CPU concurrency with battery/power-aware scheduling. Apply backoff and upstream limits; a responsive UI does not justify aggressive polling. Use bounded periodic reconciliation to recover missed filesystem/provider events, reusing the core job owner. Refresh cadence follows source scope and use; a single modification timestamp need not cover every metadata dependency.

Expose paged, indexed SQL queries and aggregate counts rather than sending the whole database across IPC. Stream file enumeration and bytes into checkpointed work; keep job queues bounded and stage results without sacrificing atomic published snapshots. Durable jobs own cancellation, retry, interrupted-state recovery, and progress. Android schedules native background work through its platform adapter; a persistent React component is not a worker strategy.

These are required before broad catalog or account imports, large-library guarantees, or automatic download and preparation flows. Initial F0 streamed file bytes, accumulated metadata, and read complete snapshots. Later foundation work adds durable scan attempts and bounded staging. The first milestone still requires a real index, scan, discovered-patch, and emulator loop, along with changed-upstream reprocessing without per-game edits. See the [original acceptance](../../PLANNING-ADHERENCE.md#original-foundation-acceptance), [adherence matrix](../../DEPENDENCIES.md#dynamic-and-scaling-adherence-audit), and [detailed integration contract](../../INTEGRATIONS.md#refresh-and-scale-rules).

Classify unresolved work as user, maintainer, upstream, or temporary. Group by cause/source revision/adapter version and automatically reprocess affected populations after relevant changes. Preserve user choices and unknown records across refreshes. Measure results across all requested inputs, including unresolved cases, using local/development diagnostics rather than telemetry. Maintenance monitors upstream semantic/schema/availability drift and grouped repair evidence as well as dependency versions.

## Derive automatically

Catalog identities and relations, supported file metadata, upstream release candidates, installed build information, file changes, compatibility matches, dependency references, stale evidence, migration status, and UI counts should derive from their owning source. Each claim must retain a provenance trail and a meaningful next step when unknown.

## Keep human judgment explicit

Game/set identity ambiguity, source trust, new adapter semantics, nuanced compatibility, save conversion, policy exceptions, scoring, fairness, spoiler labeling, authorship, official review, and public publication need appropriate review. Automation can prepare evidence and suggest a path; it cannot silently grant authority. A new upstream API shape still requires adapter maintenance. See [integration responsibility matrix](../../INTEGRATIONS.md#automatic-derived-and-human-work).

## Consequences

Catalog content can refresh without a binary release, and most new data should be handled in cohorts. A broken upstream becomes a visible degraded adapter, not a global outage. Stable evidence and manifests make changes explainable and reversible. We accept some manual connector, trust, and policy work instead of promising a universal self-maintaining system. No new hosted backend or paid service is required by this architecture.

## Sources

- [Supported game files API](https://api-docs.retroachievements.org/v1/get-game-hashes.html)
- [rcheevos runtime and hash library](https://github.com/RetroAchievements/rcheevos)
- [Preserved proxy API analysis](../../research/prototype/RAOFFLINEPROXY-INTEGRATION.md)
