# Frontend implementation guidance

Recorded **2026-12-02** after the user's request to adopt [Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance/). This guidance supplements the agreed React, Vite+, TanStack, and shadcn/Base UI architecture. It does not replace the [authoritative planning decisions](PLANNING-ADHERENCE.md) or imply that a browser preview qualifies a native release.

## Development workflow

The original prototype request explicitly selected **Impeccable** for design and review. Continue that workflow for frontend design/implementation, using this repository's [PRODUCT.md](../PRODUCT.md) and [DESIGN.md](../DESIGN.md). Modern Web Guidance supplies current web-platform patterns and compatibility information alongside it; it does not supersede the design requirement. These are development tools, not product AI or additional runtime services. Record actual use and evidence rather than treating a document link as a completed review.

The repository pins **`modern-web-guidance` 1.0.3** as a development dependency. Use its local search and retrieval commands when implementing or reviewing a relevant web-platform interaction:

```sh
npm run guidance:search -- "accessible responsive table"
npm run guidance:read -- "responsive-table"
npm run guidance:read -- "spinner,dialog"
```

The supported commands resolve the installed CLI's declared entry point and force `DISABLE_TELEMETRY=1`, including when the calling shell supplies a conflicting value. This applies the upstream [telemetry opt-out](https://github.com/GoogleChrome/modern-web-guidance#telemetry) through the repository's [Node launcher](../scripts/guidance.mjs), without a shell-specific environment prefix or another dependency. Command arguments and failures are preserved. The package remains a development tool outside the shipped application.

Search for the actual interaction, read the relevant guide and browser support information, then apply the useful pattern within the existing component owners. Record any material compatibility decision with the change. The official [getting-started guide](https://developer.chrome.com/docs/modern-web-guidance/get-started) explicitly supports searching and retrieving guidance without installing an agent skill. The repository uses that route; no global skill installation, automatic skill updater, Origin Trial, volatile-feature opt-in, or runtime AI integration is required.

The package pin makes the local tooling version reproducible. It is not a promise that every remotely retrieved guide is immutable. Record the source URL and review date when a recommendation changes an architectural or platform decision. Version-aware library documentation still comes from Context7 when available and the relevant primary documentation.

## Compatibility policy

Prefer **Baseline Widely available** web features for core functionality. For newer features, establish the supported-engine behavior and provide an appropriate fallback or harmless progressive enhancement. Do not copy an entire example merely because it appears in the guide. The [cross-browser guidance](https://developer.chrome.com/blog/cross-browser-by-default) explains the distinction between widely available, newly available, and limited features and the use of feature detection where required.

RAbbitDen's release qualification is more specific than a Baseline label: test the actual Tauri WebKit engine on macOS/Linux, WebView2 on Windows, and Android WebView versions selected for support. A Chrome browser pass is useful development evidence, not proof for all these engines. Record minimum supported platform/WebView versions before durable external releases. Keep useful fallback behavior when an operating system supplies an older engine.

## Patterns applied to the foundation

| Concern | RAbbitDen implementation rule | Review evidence required |
| --- | --- | --- |
| Inventory table | Preserve semantic headers and a caption. Give the overflow region a name and keyboard focus. Let the table respond to its available container width while keeping its data/header relationships understandable. | Narrow and desktop layouts, long filenames, keyboard scrolling, visible focus, and accessible name. See the [responsive-table guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-atoms/responsive-table). |
| Unknown-duration work | Use an accessible native indeterminate `progress` element without a fabricated percentage, plus meaningful text. Respect reduced motion. Styling must preserve a usable indicator if an enhancement is unsupported. | Loading/scan fixture states, accessible label, reduced-motion behavior, and a clear completion/error transition. See the [spinner guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-components/spinner). |
| Modal navigation | Keep one interaction owner: the repository's shadcn/Base UI Sheet. Its underlying primitive owns modal semantics, focus containment, dismissal, and focus return. | Initial focus, forward/backward Tab containment, Escape, close control, focus return, and no interaction with the page behind the modal. |
| Forms and actions | Use real buttons, labels, input semantics, and clear disabled/busy/error states through shared controls. Preserve keyboard and touch access. | Relevant interaction scenarios through the same typed application client used by the app. |
| Layout and motion | Prefer CSS for responsive layout and nonessential motion. Keep content and controls usable with reduced motion and at constrained widths. | Real viewport/container checks; native-engine checks remain separate release gates. |

### Why the Sheet remains the modal owner

The [dialog guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-components/dialog) recommends native `dialog` semantics instead of rebuilding modal behavior by hand. RAbbitDen already selected a maintained Base UI primitive through its shadcn foundation. Keeping that single owner satisfies the intent to avoid duplicated focus/dismissal machinery while preserving the agreed component architecture. Do not layer a second manual trap, Escape listener, or native modal lifecycle around it. Evaluate native `dialog` for future controls deliberately, with engine support and interaction tests, rather than silently replacing the chosen foundation.

## Evidence and limits

Use focused Vitest checks for state/error contracts and Storybook scenarios for representative UI states. Run browser interaction checks where a real browser is available; a static Storybook build alone does not execute its play functions. Native window, permission, storage, and emulator behavior require their own native tests.

Report measured performance separately from design choices. No Core Web Vitals, accessibility certification, frame-rate, large-library scalability, or cross-platform guarantee follows merely from using these patterns. [Implementation status](IMPLEMENTATION-STATUS.md) records what actually ran and what remains open.

The [recorded CLI retrieval and heuristic scan](verification/modern-web-guidance-2026-12-02.json) found zero legacy-pattern matches in 41 files across 52 rules/38 guides. That scan covers approximately 20% of the guidance corpus. It is a bounded static check, not a substitute for interaction, accessibility, performance, or native-engine verification.
