# ADR 0005: Agent-friendly development and verification

- Date: 2026-12-02
- Status: Implementation baseline
- Related decisions: D05, D11, A07

## Decision

Treat coding agents as contributors using a documented build and review workflow. Keep domain boundaries small, contracts typed, errors structured, and fixtures representative. GUI and CLI call one implementation. Record decisions and limits in the repository so a new session can begin from current code and status rather than hidden conversation state.

Use task-based delegation with explicit file ownership. Parallelize independent research, code, and review; keep integration and mutations ordered. A reviewer should evaluate consequential state/error boundaries independently of the implementer. Avoid idle polling, repeated whole-repository orientation, and a heavyweight process for every small reversible edit.

Pin the toolchain and dependency lockfiles. Run formatting/type checks and the tests that cover changed behavior. Expand verification for a concrete remaining risk or required release target; do not chase arbitrary coverage percentages, mirror implementation in tests, or repeat the whole matrix after a prose change. Native file operations, migrations, identity, recovery, and IPC contracts deserve meaningful failure tests.

The [authoritative planning audit](../../PLANNING-ADHERENCE.md) preserves the original early gates: Vite+ formatting/type-aware lint/Vitest; Storybook through the typed fixture client; generated command/result/error/event evidence; SQLx checked queries and offline metadata; Fallow architectural boundaries; rustfmt/Clippy/Cargo tests and cargo-deny; dependency-maintenance configuration; real native automation and early Android validation. An omitted gate remains incomplete acceptance. It is not made optional by a smaller preparatory slice or by a passing browser build.

Use version-matched primary library documentation and Context7 when available. Apply the repository's [Modern Web Guidance policy](../../FRONTEND-GUIDANCE.md) through its pinned development commands; review support for the actual native web engines. A tool's installation advice does not authorize a global auto-updater, experimental feature opt-in, paid service, or runtime AI feature.

No specific model, provider, or subscription is required by the product or hardcoded into this repository's rules. Choose coding/review tools by the task and available budget. No in-app model calls, telemetry, or mandatory hosted agent service is introduced. Hosted CI is not assumed to be configured or free; local commands remain the baseline.

## Documentation contract

Each feature change updates its [GitHub issue](https://github.com/boburning/rabbitden/issues), [Project status](https://github.com/users/boburning/projects/2), and any affected durable product/architecture contract. Distinguish implemented, reviewed, verified, planned, and blocked. Use source links and reviewed dates for upstream claims. Keep historical evidence rather than changing an old test report to describe new code. Prefer one maintained reference per concept; live work belongs in GitHub rather than duplicate Markdown task lists.

## Consequences

There is enough structure for autonomous work without a large governance framework. The price is disciplined ownership and honest evidence. A large prototype feature inventory can be implemented in cohesive cohorts without losing smaller user-facing details.
