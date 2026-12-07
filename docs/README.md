# RAbbitDen documentation

RAbbitDen is the application. RADen is its CLI, invoked with `raden`. This repository is the durable implementation record. The prototype is a product/design reference, not proof that a native integration works.

## Live work

Use [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) for current priorities, dependencies, assignments, blockers, and delivery status. The documents below specify retained requirements, architectural decisions, and dated evidence; they are not a parallel issue tracker. Start with the relevant issue, then read the matching scope IDs, workflow contract, and implementation owner.

The [scope-to-issue map](SCOPE-ISSUES.json) connects all 93 retained requirements to their primary delivery issue. [F1 acceptance](https://github.com/boburning/rabbitden/issues/37) tracks the original production foundation across workstreams.

## Read in this order

Use the root [domain glossary](../GLOSSARY.md) for shared vocabulary. It follows current official RetroAchievements naming, with RAbbitDen terms for local workflows. Definitions do not establish whether a feature has shipped.

1. [Implementation evidence](IMPLEMENTATION-STATUS.md): a dated current-source review and retained historical verification. Use linked GitHub issues for live status.
2. [Prototype alignment](PROTOTYPE-ALIGNMENT.md): the current published version 30 reference, accepted player/operations/Creator refinements, remaining comparative gaps and retained scope ownership.
3. [Decision register](DECISIONS.md): confirmed choices, implementation defaults, and genuinely open decisions.
4. [Product scope and traceability](PRODUCT-SCOPE.md): the complete feature inventory carried forward from the prototype.
5. [Architecture](architecture/README.md): shared core, application boundaries, persistence, and platform adapters.
6. [Roadmap](ROADMAP.md): dependency-ordered delivery with observable exit criteria.
7. [Development](DEVELOPMENT.md): how a person or coding agent changes and verifies the repository, including the [testing standard](DEVELOPMENT.md#testing-standard).
8. [Integrations and evidence](INTEGRATIONS.md): source contracts, authority limits, and update strategy.
9. [Dependency decisions and adherence audit](DEPENDENCIES.md): the recovered tool choices, actual adoption, deferred gates, and dynamic/scaling evidence matrix.
10. [Authoritative planning adherence](PLANNING-ADHERENCE.md): original statements mapped to evidence, corrected interpretations, missed early acceptance, and the incomplete F1 milestone.
11. [Frontend guidance](FRONTEND-GUIDANCE.md): Modern Web Guidance, supported-engine policy, semantic UI patterns, and the shadcn/Base UI interaction boundary.
12. [Writing guidance](WRITING-GUIDANCE.md): STE80 Humanizer conventions for interface text, CLI help, and maintained documentation.

For the planning review, use the [conversation continuity audit](CONVERSATION-AUDIT.md) and its [44-request traceability ledger](verification/conversation-traceability-2026-12-02.json). Raw private conversations are excluded from the public source; [source provenance](SOURCE-PROVENANCE.md) records the reviewed material and its limits. Before implementing a mapped workflow, read the relevant [retained workflow contract](WORKFLOW-CONTRACTS.md); it preserves detailed state, ownership and recovery behavior that a feature name alone cannot express. [WF-13](WORKFLOW-CONTRACTS.md#wf-13--ra-account-participation-and-support-follow-through) maps the December 5 RA account, participation, awards and support refinements to the existing owners. The [December 6 follow-through](ROADMAP.md#comprehensive-capability-follow-through) adds checklist interoperability, official advisories/groups, creator feedback and precise privacy/claim/time requirements. Its [integration reference](INTEGRATIONS.md#ra-capability-follow-through--2026-12-06) distinguishes supported contracts, conditional native reads and official destinations.

For design, read the repository's [PRODUCT.md](../PRODUCT.md) and [DESIGN.md](../DESIGN.md). For exact public data shapes, use the generated contracts, their Rust owners, and the [bootstrap contract](BOOTSTRAP-CONTRACT.md). Source-controlled types and migrations outrank examples in prose when describing the current build.

For code-level ownership and exact first-slice contracts, see [the implementation map](architecture/IMPLEMENTATION-MAP.md).

## Architecture decisions

- [ADR 0001 — Shared Rust core and thin application shells](architecture/decisions/0001-shared-core.md)
- [ADR 0002 — Local storage, evidence, and reversible operations](architecture/decisions/0002-local-data-and-evidence.md)
- [ADR 0003 — Dynamic integrations with explicit capabilities](architecture/decisions/0003-dynamic-integrations.md)
- [ADR 0004 — Platform delivery and Android boundaries](architecture/decisions/0004-platform-delivery.md)
- [ADR 0005 — Agent-friendly development and verification](architecture/decisions/0005-development-workflow.md)
- [ADR 0006 — GPL-3.0-or-later project license](architecture/decisions/0006-project-license.md)
- [ADR 0007 — Tracked RetroArch sessions through the emulator's own sign-in (Proposed)](architecture/decisions/0007-tracked-retroarch-sessions.md)

## Historical research

Three private conversation excerpts covered the original launcher proposal, early prototype/proxy iterations, and naming/implementation handoff. Their [source hashes and review limits](SOURCE-PROVENANCE.md#private-planning-sources) are retained without publishing the raw dialogue. They are not a complete transcript of every assistant response. The [RA-source continuity map](verification/ra-document-continuity-2026-12-02.json) accounts for the 132 entries in the earlier official-doc ledger without relabeling that historical review as a fresh crawl.

The private planning attachment corrected omissions and mistaken interpretations in the initial bootstrap. Its accepted requirements remain in [planning adherence](PLANNING-ADHERENCE.md), the [dependency register](DEPENDENCIES.md), and the [workflow contracts](WORKFLOW-CONTRACTS.md); its [SHA-256 provenance](SOURCE-PROVENANCE.md#private-planning-sources) remains public. Later explicit naming, budget, and license-status decisions still take precedence.

The [prototype archive guide](research/prototype/ARCHIVE.md) explains the preserved research and source fingerprints. It contains the original Studio/proxy research, community findings, iteration reports, product history, and the 132-document official-RA coverage ledger. The archive retains its old name and original wording deliberately; statements such as “implemented,” “passed,” or “ship” refer to the named prototype revision only.

The original archive preserves version 14 at `32cffdea331302570df415fc1fb95d39a089d797`. The [version 24 supplement](research/prototype/v24/ARCHIVE.md) preserves the later achievement, copy, whole-interface and Home-flow reports at `1164c4cea10243fad17705b0a86f094281538fa3`. [Prototype alignment](PROTOTYPE-ALIGNMENT.md) carries their accepted behavior into current contracts. The [version 26 supplement](research/prototype/v26/ARCHIVE.md) preserves the game-type/set/preparation and refined play-flow reports at `7a74dc544243c88a0f0dbc8d125f7b00b40a1726`. The [version 28 supplement](research/prototype/v28/ARCHIVE.md) preserves the catalog/API audit, shared game-page design and research-informed UX refinement at `759f13e9f3e9059671a8dd34a217ef7e76fdbb3b`, published December 4, 2026 (America/New_York). Original wording and hashes remain intact. Naming and implementation ownership come from the maintained glossary and decision register.

The [version 30 reference](research/prototype/v30/ARCHIVE.md) records published source `28e4643ac360fec6896fda32c3f0ebfebda9866b`, released December 6, 2026 (America/New_York). It summarizes the second comparison with the supplied Next2 design, source hashes, accepted behavior and seven remaining advantages. The private artifact was not refreshed. Its 475 passing Node entries are prototype checks, and its 94 route/state entries are an inventory. Neither is application acceptance. Raw private comparison material and screenshots are excluded.

## Keeping this useful

Keep domain definitions in [GLOSSARY.md](../GLOSSARY.md). Follow Matt Pocock's [domain-modeling skill](https://github.com/mattpocock/skills/blob/58af1d77d729302e277e034758973e42561a63f8/skills/engineering/domain-modeling/SKILL.md) and [glossary format](https://github.com/mattpocock/skills/blob/58af1d77d729302e277e034758973e42561a63f8/skills/engineering/domain-modeling/GLOSSARY-FORMAT.md). Keep definitions concise, identify aliases, and show the relationships between terms. Apply the [STE80 Humanizer writing guidance](WRITING-GUIDANCE.md) while preserving official names, meaning, certainty, and external identifiers.

Use current RA site labels for player-facing names and official documentation for definitions. API field names retain their documented spelling. Check the relevant source when changing a term and record unresolved source conflicts instead of inventing a new meaning. Keep architecture decisions and implementation details in their existing documents.

Update the GitHub issue and Project when work changes state, and attach verification evidence and material limits before completion. Update the relevant durable decision or integration contract when behavior changes; add dated evidence when a capability becomes real. Preserve history through Git without restoring private archives. New features receive scope traceability and an issue, rather than another competing plan document. A future coding session can start with the relevant issue and this index.
