## Problem and resulting behavior

Explain the concrete problem, what this change does, and the resulting behavior.

## Linked work and scope

Refs #

List affected scope IDs / WF clauses and any prerequisite or follow-up issues. Keep closure keywords out while required verification remains.

## Dependency and capability ownership

For dependency or reusable-infrastructure changes, identify the existing owner/API reused, relevant release-note behavior, and any duplicate code removed. Explain a concrete gap for a new dependency or custom implementation. State affected platform/features/permissions and copied-source or generated-contract follow-through. Omit this section when unrelated.

## Verification

Record the commands or workflows actually exercised, their results, and meaningful failure/recovery evidence. Identify native versus browser/sample boundaries and any unavailable check.

For test changes, explain the behavior or failure protected and the evidence added or retained after consolidation. Apply the [testing standard](https://github.com/boburning/rabbitden/blob/main/docs/DEVELOPMENT.md#testing-standard), including incidental assumptions removed and any remaining native qualification.

For visible UI or interaction changes, record the rendered flows, environment and findings under the [frontend review guidance](https://github.com/boburning/rabbitden/blob/main/docs/FRONTEND-GUIDANCE.md#performance-and-review). Include visual evidence when useful.

## Independent review

Follow the [review contract](https://github.com/boburning/rabbitden/blob/main/docs/DEVELOPMENT.md#independent-agent-review). For substantive PRs authored or materially modified by an agent, record the fresh non-writing reviewer, requested model and **high** reasoning effort, any effective settings reported by the client (otherwise say unreported), reviewed commit, findings/repairs and final outcome. Confirm the reviewer did not help design/implement the candidate or change its head/worktree. Identify any later amendment and its reassessment. For an inert-prose/mechanical-formatting exception, explain why no consequential behavior or policy changed. An unavailable required reviewer/effort remains a blocker; a green CI result does not supply review evidence.

## Remaining limits and review focus

State material platform, data, migration, recovery, or integration limits relevant to this change. Link changed durable contracts when behavior changes. Keep private diagnostics and credentials out of the PR.

For backend changes, identify the existing domain/transaction owner, how partial failure preserves published and user data, and how reads/work remain bounded. State any schema/contract migration or revision/invalidation consequence. Explain a new abstraction or lint exception through the concrete behavior it protects; do not repeat unrelated checks.
