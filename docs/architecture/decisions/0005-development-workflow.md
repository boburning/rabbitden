# ADR 0005: Agent-friendly development and verification

- Date: 2026-12-02
- Status: Implementation baseline
- Related decisions: D05, D11, D24, A07

## Decision

Treat coding agents as contributors using a documented build and review workflow. Keep domain boundaries small, contracts typed, errors structured, and fixtures representative. GUI and CLI call one implementation. Record decisions and limits in the repository so a new session can begin from current code and status rather than hidden conversation state.

Use task-based delegation with explicit file ownership. Parallelize independent research, code, and review; keep integration and mutations ordered. Under the owner's D24 decision, substantive PRs authored or materially modified by an agent require a fresh, independent, non-writing reviewer subagent at **high reasoning effort** before merge. The reviewer must not have helped design or implement the candidate. The [development guide](../../DEVELOPMENT.md#independent-agent-review) owns scope, capability limitations, the review packet, repair/reassessment and PR evidence. One continuous implementation owner retains integration and delivery. Avoid idle polling, repeated whole-repository orientation, and a heavyweight process for every small reversible edit.

Pin the toolchain and dependency lockfiles. Run formatting/type checks and the tests that cover changed behavior. Expand verification for a concrete remaining risk or required release target; do not chase arbitrary coverage percentages, mirror implementation in tests, or repeat the whole matrix after a prose change. Native file operations, migrations, identity, recovery, and IPC contracts deserve meaningful failure tests.

The [authoritative planning audit](../../PLANNING-ADHERENCE.md) preserves the original early gates: Vite+ formatting/type-aware lint/Vitest; Storybook through the typed fixture client; generated command/result/error/event evidence; SQLx checked queries and offline metadata; Fallow architectural boundaries; rustfmt/Clippy/Cargo tests and cargo-deny; dependency-maintenance configuration; real native automation and early Android validation. An omitted gate remains incomplete acceptance. It is not made optional by a smaller preparatory slice or by a passing browser build.

Use version-matched primary library documentation and Context7 when available. Apply the repository's [Modern Web Guidance policy](../../FRONTEND-GUIDANCE.md) through its pinned development commands; review support for the actual native web engines. A tool's installation advice does not authorize a global auto-updater, experimental feature opt-in, paid service, or runtime AI feature.

No specific model, provider, or subscription is required by the product or hardcoded into this repository's rules. Choose coding/review tools by the task and available budget while satisfying the required high-effort independent agent review; model independence does not waive that setting. If the client cannot supply it, preserve the candidate and report the review blocker rather than merging with a weaker substitute. No in-app model calls, telemetry, or mandatory hosted agent service is introduced. Public-repository CI uses standard GitHub-hosted runners under the no-additional-spending constraint; local commands remain usable independently.

## Merge, feature, and release evidence

Use one stable `Required` merge result backed by the checks relevant to the complete change. Known inert prose can take the documentation path; shared, executable or unknown inputs select broader checks. The result must reject failed, canceled or unexpectedly missing selected work. It must still appear when expensive work is deliberately unnecessary. Keep the selector small and conservative; do not introduce a custom risk-scoring, approval-receipt or generalized evidence-reuse system.

Ordinary merge checks establish confidence in the changed source. Feature completion also requires the owning issue's actual native, device, recovery or integration acceptance. Public release requires qualification of the exact channel and distributable artifact under [ADR 0004](0004-platform-delivery.md#release-candidate-and-publication-boundary). Neither a portable green check nor an unqualified native compilation closes those wider boundaries. Missing original early acceptance remains open on its existing issue and does not become a prerequisite for every unrelated change.

Local checks provide focused feedback; duplicating the entire hosted suite locally is optional. Independent review covers consequential behavior and authority changes. Reviewers identify concrete defects and reassess affected repairs; beyond the required independent review, there is no fixed quota of reviewers or review rounds. Record the reviewer/model, requested effort, reviewed commit and outcome in the existing PR description. Only clearly inert prose corrections and mechanical formatting qualify for delivering-agent review plus applicable CI; normative policy changes do not. Freeze the final source head during checks and merge against the exact SHA covered by review and any documented amendment assessment. Refresh the base for conflicts or meaningful interactions, rather than requiring every branch to track unrelated `main` advances. The hosted `Required` result does not itself verify reviewer independence or reasoning effort.

Full portable integration on `main` checks the combined source. Let an active integration run finish while newer pushes coalesce into the latest pending run. A canceled or superseded intermediate run is not evidence for its commit. Investigate and repair or revert a broken integration before dependent delivery; retain the failure and the repaired result. Release candidates require their own successful verification, even if a newer `main` run passed.

The implementation owner also completes the [continuous runner lifecycle](../../DEVELOPMENT.md#continuous-runner-lifecycle). Give each PR its own branch and disposable worktree where supported. Confirm the remote merge, preserve evidence, stop owned processes, and inspect local files before removal. Keep reusable caches and recover interrupted cleanup from actual Git/GitHub state. Cleanup status, merge status and feature acceptance remain separate. Use existing agent, Git and GitHub facilities without another receipt framework, background service or mandatory full test run.

Test stable domain contracts using representative fixtures and invariants. Avoid coupling live catalog counts or one-game expectations to compiled application sources. Data updates should pass their data/schema contracts; adapter or engine behavior changes select the corresponding consumers. Native platform checks remain explicit and bounded, with the actual OS/architecture and runtime boundary visible.

Treat feedback latency as an engineering budget, not another merge gate. Separate queue, setup, compilation, test execution and cancellation cost using GitHub's existing run/job timings. Cache verified tool inputs within the included storage allowance, preserve cold-run correctness, and add parallelism only for measured work. The [development guide](../../DEVELOPMENT.md#feedback-cost-and-retries) owns operational targets and retry rules. CI timing records contain build data only; they add no product telemetry.

## Documentation contract

Each feature change updates its [GitHub issue](https://github.com/boburning/rabbitden/issues), [Project status](https://github.com/users/boburning/projects/2), and any affected durable product/architecture contract. Distinguish implemented, reviewed, verified, planned, and blocked. Use source links and reviewed dates for upstream claims. Keep historical evidence rather than changing an old test report to describe new code. Prefer one maintained reference per concept; live work belongs in GitHub rather than duplicate Markdown task lists.

## Consequences

There is enough structure for autonomous work without a large governance framework. The price is disciplined ownership and honest evidence. A large prototype feature inventory can be implemented in cohesive cohorts without losing smaller user-facing details.
