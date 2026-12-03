# RAbbitDen documentation

RAbbitDen is the application. RADen is its CLI, invoked with `raden`. This repository is the durable implementation record. The prototype is a product/design reference, not proof that a native integration works.

## Live work

Use [GitHub Issues](https://github.com/boburning/rabbitden/issues) and the [RAbbitDen Project](https://github.com/users/boburning/projects/2) for current priorities, dependencies, assignments, blockers, and delivery status. The documents below specify retained requirements, architectural decisions, and dated evidence; they are not a parallel issue tracker. Start with the relevant issue, then read the matching scope IDs, workflow contract, and implementation owner.

The [scope-to-issue map](SCOPE-ISSUES.json) connects all 93 retained requirements to their primary delivery issue. [F1 acceptance](https://github.com/boburning/rabbitden/issues/37) tracks the original production foundation across workstreams.

## Read in this order

Use the root [domain glossary](../GLOSSARY.md) for shared vocabulary. It follows current official RetroAchievements naming, with RAbbitDen terms for local workflows. Definitions do not establish whether a feature has shipped.

1. [Current implementation and verification](IMPLEMENTATION-STATUS.md): what exists, what ran, and the next concrete slice.
2. [Decision register](DECISIONS.md): confirmed choices, implementation defaults, and genuinely open decisions.
3. [Product scope and traceability](PRODUCT-SCOPE.md): the complete feature inventory carried forward from the prototype.
4. [Architecture](architecture/README.md): shared core, application boundaries, persistence, and platform adapters.
5. [Roadmap](ROADMAP.md): dependency-ordered delivery with observable exit criteria.
6. [Development](DEVELOPMENT.md): how a person or coding agent changes and verifies the repository.
7. [Integrations and evidence](INTEGRATIONS.md): source contracts, authority limits, and update strategy.
8. [Dependency decisions and adherence audit](DEPENDENCIES.md): the recovered tool choices, actual adoption, deferred gates, and dynamic/scaling evidence matrix.
9. [Authoritative planning adherence](PLANNING-ADHERENCE.md): original statements mapped to evidence, corrected interpretations, missed early acceptance, and the incomplete F1 milestone.
10. [Frontend guidance](FRONTEND-GUIDANCE.md): Modern Web Guidance, supported-engine policy, semantic UI patterns, and the shadcn/Base UI interaction boundary.
11. [Writing guidance](WRITING-GUIDANCE.md): STE80 Humanizer conventions for interface text, CLI help, and maintained documentation.

For the planning review, use the [conversation continuity audit](CONVERSATION-AUDIT.md) and its [44-request traceability ledger](verification/conversation-traceability-2026-12-02.json). Raw private conversations are excluded from the public source; [source provenance](SOURCE-PROVENANCE.md) records the reviewed material and its limits. Before implementing a mapped workflow, read the relevant [retained workflow contract](WORKFLOW-CONTRACTS.md); it preserves detailed state, ownership and recovery behavior that a feature name alone cannot express.

For design, read the repository's [PRODUCT.md](../PRODUCT.md) and [DESIGN.md](../DESIGN.md). For exact public data shapes, use the generated contracts, their Rust owners, and the [bootstrap contract](BOOTSTRAP-CONTRACT.md). Source-controlled types and migrations outrank examples in prose when describing the current build.

For code-level ownership and exact first-slice contracts, see [the implementation map](architecture/IMPLEMENTATION-MAP.md).

## Architecture decisions

- [ADR 0001 — Shared Rust core and thin application shells](architecture/decisions/0001-shared-core.md)
- [ADR 0002 — Local storage, evidence, and reversible operations](architecture/decisions/0002-local-data-and-evidence.md)
- [ADR 0003 — Dynamic integrations with explicit capabilities](architecture/decisions/0003-dynamic-integrations.md)
- [ADR 0004 — Platform delivery and Android boundaries](architecture/decisions/0004-platform-delivery.md)
- [ADR 0005 — Agent-friendly development and verification](architecture/decisions/0005-development-workflow.md)
- [ADR 0006 — GPL-3.0-or-later project license](architecture/decisions/0006-project-license.md)

## Historical research

Three private conversation excerpts covered the original launcher proposal, early prototype/proxy iterations, and naming/implementation handoff. Their [source hashes and review limits](SOURCE-PROVENANCE.md#private-planning-sources) are retained without publishing the raw dialogue. They are not a complete transcript of every assistant response. The [RA-source continuity map](verification/ra-document-continuity-2026-12-02.json) accounts for the 132 entries in the earlier official-doc ledger without relabeling that historical review as a fresh crawl.

The private planning attachment corrected omissions and mistaken interpretations in the initial bootstrap. Its accepted requirements remain in [planning adherence](PLANNING-ADHERENCE.md), the [dependency register](DEPENDENCIES.md), and the [workflow contracts](WORKFLOW-CONTRACTS.md); its [SHA-256 provenance](SOURCE-PROVENANCE.md#private-planning-sources) remains public. Later explicit naming, budget, and license-status decisions still take precedence.

The [prototype archive guide](research/prototype/ARCHIVE.md) explains the preserved research and source fingerprints. It contains the original Studio/proxy research, community findings, iteration reports, product history, and the 132-document official-RA coverage ledger. The archive retains its old name and original wording deliberately; statements such as “implemented,” “passed,” or “ship” refer to the named prototype revision only.

The archive comes from [RetroAchievements Hub — Launcher Prototype](https://retroachievements-hub-concept.boburning.chatgpt.site), source commit `32cffdea331302570df415fc1fb95d39a089d797`. The live prototype continues separately. Its later copy pass informs the maintained [writing guidance](WRITING-GUIDANCE.md); the archived wording and hashes remain intact. Naming is settled by the decision register; the archive's older open-name/framework statements are historical.

## Keeping this useful

Keep domain definitions in [GLOSSARY.md](../GLOSSARY.md). Follow Matt Pocock's [domain-modeling skill](https://github.com/mattpocock/skills/blob/58af1d77d729302e277e034758973e42561a63f8/skills/engineering/domain-modeling/SKILL.md) and [glossary format](https://github.com/mattpocock/skills/blob/58af1d77d729302e277e034758973e42561a63f8/skills/engineering/domain-modeling/GLOSSARY-FORMAT.md). Keep definitions concise, identify aliases, and show the relationships between terms. Apply the [STE80 Humanizer writing guidance](WRITING-GUIDANCE.md) while preserving official names, meaning, certainty, and external identifiers.

Use current RA site labels for player-facing names and official documentation for definitions. API field names retain their documented spelling. Check the relevant source when changing a term and record unresolved source conflicts instead of inventing a new meaning. Keep architecture decisions and implementation details in their existing documents.

Update the GitHub issue and Project when work changes state, and attach verification evidence and material limits before completion. Update the relevant durable decision or integration contract when behavior changes; add dated evidence when a capability becomes real. Preserve history through Git without restoring private archives. New features receive scope traceability and an issue, rather than another competing plan document. A future coding session can start with the relevant issue and this index.
