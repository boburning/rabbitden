# Frontend implementation guidance

Recorded **2026-12-02** after the user's request to adopt [Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance/). This guidance supplements the agreed React, Vite+, TanStack, and shadcn/Base UI architecture. It does not replace the [authoritative planning decisions](PLANNING-ADHERENCE.md) or imply that a browser preview qualifies a native release.

## Development workflow

The original prototype request explicitly selected **Impeccable** for design and review. Continue that workflow for frontend design/implementation, using this repository's [PRODUCT.md](../PRODUCT.md) and [DESIGN.md](../DESIGN.md). Modern Web Guidance supplies current web-platform patterns and compatibility information alongside it; it does not supersede the design requirement. These are development tools, not product AI or additional runtime services. Record actual use and evidence rather than treating a document link as a completed review.

The repository pins **`modern-web-guidance` 1.0.3** as a development dependency. Use its local search and retrieval commands when implementing or reviewing a relevant web-platform interaction:

```sh
vp run guidance:search "accessible responsive table"
vp run guidance:read "responsive-table"
vp run guidance:read "spinner,dialog"
```

The supported package scripts use Vite+'s [project-local `vpx`](https://viteplus.dev/guide/vpx) to run the installed guidance binary and fail if it is missing. Vite Task's [portable environment prefix](https://viteplus.dev/guide/run#environment-variable-prefixes) forces `DISABLE_TELEMETRY=1`, including when the calling shell supplies a conflicting value. This applies the upstream [telemetry opt-out](https://github.com/GoogleChrome/modern-web-guidance) while Vite+ preserves command arguments and failures across platforms. The package remains a development tool outside the shipped application.

Search for the actual interaction, read the relevant guide and browser support information, then apply the useful pattern within the existing component owners. Record any material compatibility decision with the change. The official [getting-started guide](https://developer.chrome.com/docs/modern-web-guidance/get-started) explicitly supports searching and retrieving guidance without installing an agent skill. The repository uses that route; no global skill installation, automatic skill updater, Origin Trial, volatile-feature opt-in, or runtime AI integration is required.

The package pin makes the local tooling version reproducible. It is not a promise that every remotely retrieved guide is immutable. Record the source URL and review date when a recommendation changes an architectural or platform decision. Version-aware library documentation still comes from Context7 when available and the relevant primary documentation.

## Interface language

Apply [Writing for RAbbitDen](WRITING-GUIDANCE.md) when editing labels, help, empty states, progress, errors, and recovery messages. It uses the owner's STE80 Humanizer reference alongside Impeccable's copy review. Read the surrounding interaction and preserve its actual conditions and consequences. Keep accessible names aligned with visible labels, domain terms consistent, and sample results distinct from native evidence. Update existing text assertions when wording changes.

## Compatibility policy

Prefer **Baseline Widely available** web features for core functionality. For newer features, establish the supported-engine behavior and provide an appropriate fallback or harmless progressive enhancement. Do not copy an entire example merely because it appears in the guide. The [cross-browser guidance](https://developer.chrome.com/blog/cross-browser-by-default) explains the distinction between widely available, newly available, and limited features and the use of feature detection where required.

Production builds use the browser target supplied by the pinned Vite+ toolchain. This controls output transformation; minimum supported Tauri WebView versions still require platform qualification before release. See the [Vite build target](https://v8.vite.dev/config/build-options#build-target) and [Tailwind browser requirements](https://tailwindcss.com/docs/compatibility#browser-support).

RAbbitDen's release qualification is more specific than a Baseline label: test the actual Tauri WebKit engine on macOS/Linux, WebView2 on Windows, and Android WebView versions selected for support. A Chrome browser pass is useful development evidence, not proof for all these engines. Record minimum supported platform/WebView versions before durable external releases. Keep useful fallback behavior when an operating system supplies an older engine.

## React and TypeScript correctness

The following conventions apply to maintained application code, browser scenarios, and tooling. The [Vite+ configuration](../vite.config.ts), TypeScript projects, generated contracts and [Fallow boundaries](../.fallowrc.json) enforce the parts that tools can check. Use the existing owners and commands; a new framework, linter, global store or test service is not needed.

### State ownership

| State                                            | Owner                                               | Implementation convention                                                                                                             |
| ------------------------------------------------ | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| Durable facts, policy and operations             | Rust/core and persistence                           | The desktop and RADen use the same domain behavior. A view unmounting must not decide a durable job's outcome.                        |
| Asynchronous reads, mutations and cached results | TanStack Query through the typed application client | Keep complete query keys, operation-owned invalidation and explicit local/remote policies. Do not copy snapshots into React state.    |
| Navigation and shareable view state              | TanStack Router                                     | Validate search inputs; keep routes, filters and navigation history with Router.                                                      |
| Temporary interaction state                      | Local React state                                   | Keep open panels and unsaved edits near their owner. An editable draft has an explicit save/cancel lifecycle.                         |
| Values calculated from existing inputs           | Derived values                                      | Derive filtered rows, counts, selected records and available actions. Store selection identity rather than a second copy of a record. |

Keep components and hooks pure during rendering: do not mutate props or Query data, invoke native commands, start operations or write persistence while rendering. Use stable record IDs for changing lists. Extract components and hooks for an understandable responsibility or actual reuse, without arbitrary line limits or wrappers that merely rename an existing API. Prefer readonly inputs where a component does not own mutation.

React's primary guidance on [state structure](https://react.dev/learn/choosing-the-state-structure) and [list identity](https://react.dev/learn/rendering-lists) explains the duplicate-state and unstable-key failures these conventions prevent.

### Effects and asynchronous work

An effect must identify the external system it synchronizes, such as a browser listener, native event subscription or imperative widget. Calculate derived values during rendering and start user-requested actions in event handlers through the application layer. Keep effect dependencies complete; restructure a stale closure rather than suppressing the dependency rule to force an execution schedule.

Keep root `StrictMode` enabled. Subscription setup must have matching cleanup, including when asynchronous registration completes after the view has unmounted. Cancel supported reads or ignore obsolete completions when their identity changes. Do not hide lifecycle defects with a run-once ref. Query cancellation does not cancel an already-running Rust mutation; use the core's explicit operation contract.

Local reads that do not need connectivity use `networkMode: 'always'` and the adapter's explicit retry policy. Remote reads retain the appropriate remote policy. Include every changing result input in the query key, including client/account identity and query scope. Required cache invalidation belongs in mutation options; callbacks passed to an individual `mutate` call are for view-specific actions because they may not run after unmount. Keep rejected promises within a known error owner. `void` marks a deliberately unawaited promise but does not catch rejection.

After workspace replacement or undo, reset the affected inventory, activity, history, and issue queries. An earlier read may still be in flight, and its records may have been removed by the new publication.

References: React's [effect guidance](https://react.dev/learn/you-might-not-need-an-effect) and [StrictMode](https://react.dev/reference/react/StrictMode), plus TanStack's [query keys](https://tanstack.com/query/latest/docs/framework/react/guides/query-keys), [mutation callbacks](https://tanstack.com/query/latest/docs/framework/react/guides/mutations) and [network modes](https://tanstack.com/query/latest/docs/framework/react/guides/network-mode).

### Types and runtime boundaries

Retain the strict compiler settings, safer indexed access and exact optional-property handling. Production WebView source has a browser-only type scope. Browser stories and preview annotations have a separate browser project so Storybook's transitive tooling declarations cannot widen production types; Node build configuration and unit tests have their own project. The browser lint boundary also rejects Node globals and built-in module imports in production source, stories and preview annotations. Keep every maintained source/configuration in an appropriate check; type scopes alone do not enforce runtime portability.

Use `unknown` for untrusted input and narrow it at the boundary. An assertion or non-null assertion is not runtime validation. Validate external files, URLs and provider responses at their owning adapter, and preserve Rust validation for native operations. Generated Specta command/result/error types remain authoritative; do not hand-maintain equivalent DTOs or repeat validation in each component. Generated files keep their generator/drift checks and deliberate lint exclusions.

Represent mutually exclusive domain outcomes with generated tagged variants and handle meaningful variants exhaustively. Keep unknown, unsupported, failed, requested and observed outcomes distinct. Use inferred types for local calculations and explicit contracts at public boundaries. An exceptional cast or lint suppression must be narrow and explain the proven invariant; it must not silently replace a missing contract.

The existing linter enforces Hooks/dependencies, promise handling, unsafe-any usage, exhaustive union switches and selected JSX accessibility rules. Rules and plugin selection live in configuration; retain existing plugins when adding an explicit plugin list. React Compiler optimization and experimental compiler diagnostics are separate adoption decisions, not prerequisites for these correctness rules. See [TypeScript assertions](https://www.typescriptlang.org/docs/handbook/2/everyday-types.html#type-assertions), [narrowing](https://www.typescriptlang.org/docs/handbook/2/narrowing.html), [global type scope](https://www.typescriptlang.org/tsconfig/types.html) and [Oxlint plugin configuration](https://oxc.rs/docs/guide/usage/linter/plugins.html).

### Failure and recovery

Derive presentation from the query's actual result and retained data, without maintaining another fetching state machine.

| Situation                          | Required behavior                                                                                                  |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| First read pending                 | Show an appropriate loading state.                                                                                 |
| First read failed                  | Show the failed-read explanation and retry action; do not present empty-library onboarding as an established fact. |
| Successful empty result            | Show the empty state and its relevant next action.                                                                 |
| Existing data refreshing           | Retain usable records and distinguish refresh from the first load.                                                 |
| Refresh failed with retained data  | Keep the records usable and explain that the refresh failed.                                                       |
| Mutation or capability read failed | Identify that failure separately; do not erase a successfully loaded library.                                      |
| Route/render failure               | Use the router's error boundary with working retry and navigation recovery.                                        |

Use semantic controls and accessible names for recovery, and avoid announcing the same failure twice. Critical asynchronous failures need appropriate live feedback; a loading state need not produce a stream of repeated announcements. Error boundaries handle render/route failures; expected command failures remain with the Query/client error path. Follow React's [error-boundary limits](https://react.dev/reference/react/Component#catching-rendering-errors-with-an-error-boundary).

### Performance and review

Keep heavy scanning, hashing and persistence outside the renderer. Complete bounded core queries before making large-library claims; rendering fewer rows cannot bound a full database snapshot. Scope changing subscriptions to their consumers and measure the actual bottleneck before adding memoization or another abstraction. `useMemo` is an optimization, not a correctness guarantee. Feature-time Table/Virtual adoption remains governed by [dependency ownership](DEPENDENCIES.md#capability-ownership-and-reuse).

Desktop and Android Library browsing keep one current Query page with `gcTime: 0`. Router owns the current cursor and the previous cursors needed to return through visited pages; file records stay in Query. Shared page controls preserve keyboard focus during loading and at the end of the list. Android keys include the client, folder, folder publication time and cursor. The core validates the opaque cursor's folder and inventory revision; a stale or invalid cursor returns the view to the first page with an explanation. Changing folders or reconnecting a folder starts from its first page. This bounds retained file pages without imposing a library-size limit or adding a virtual list dependency.

On desktop, a confirmed prepared-copy open keeps the current Library details mounted through its inventory refresh. When an earlier scan first appears during that refresh, the opened copy keeps its selection and focus. If the player already chose another file or closed the details, the response refreshes the inventory and leaves that choice in place. A later scan or change of Library scope uses the usual selection reset.

Use Base UI Button's `disabled` and `focusableWhenDisabled` props for unavailable actions that should keep keyboard focus. Do not recreate its pointer and keyboard suppression with `aria-disabled` plus a click guard. Keep live mutation checks, review-consumption guards and core validation: those protect operation ordering beyond a rendered control. A native select retains its own native-control policy.

Review state ownership, effect necessity/cleanup, truthful errors, runtime boundaries and the risk actually introduced by the change. Use the existing frontend checks, architecture/unused gates and representative stories. Add a focused regression check for a consequential failure or recovery defect. Reuse applicable evidence and useful Windows native checks for changed IPC/window/storage behavior; do not require every platform/scenario combination or a duplicate full local suite. The [proportionate verification policy](https://github.com/boburning/rabbitden/issues/37) and [independent agent review](DEVELOPMENT.md#independent-agent-review) remain in force.

For visible UI or interaction changes, inspect the rendered flow in the running application or relevant Storybook scenario. Exercise the changed actions and affected states, including related screens when the same defect can occur there. Check layout, keyboard access, focus and motion where the change affects them. Record the environment, scenarios actually inspected, findings and repairs. Include screenshots when they help assess the result. Report unavailable checks and distinguish browser/sample evidence from native or device verification. Apply the existing Impeccable and Modern Web Guidance workflow without a fixed mockup count or exhaustive viewport matrix.

## Patterns applied to the foundation

| Concern               | RAbbitDen implementation rule                                                                                                                                                                                       | Review evidence required                                                                                                                                                                                                      |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Inventory table       | Preserve semantic headers and a caption. Give the overflow region a name and keyboard focus. Let the table respond to its available container width while keeping its data/header relationships understandable.     | Narrow and desktop layouts, long filenames, keyboard scrolling, visible focus, and accessible name. See the [responsive-table guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-atoms/responsive-table). |
| Unknown-duration work | Use an accessible native indeterminate `progress` element without a fabricated percentage, plus meaningful text. Respect reduced motion. Styling must preserve a usable indicator if an enhancement is unsupported. | Loading/scan fixture states, accessible label, reduced-motion behavior, and a clear completion/error transition. See the [spinner guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-components/spinner). |
| Modal navigation      | Keep one interaction owner: the repository's shadcn/Base UI Sheet. Its underlying primitive owns modal semantics, focus containment, dismissal, and focus return.                                                   | Initial focus, forward/backward Tab containment, Escape, close control, focus return, and no interaction with the page behind the modal.                                                                                      |
| Forms and actions     | Use real buttons, labels, input semantics, and clear disabled/busy/error states through shared controls. Preserve keyboard and touch access.                                                                        | Relevant interaction scenarios through the same typed application client used by the app.                                                                                                                                     |
| Layout and motion     | Prefer CSS for responsive layout and nonessential motion. Keep content and controls usable with reduced motion and at constrained widths.                                                                           | Real viewport/container checks; native-engine checks remain separate release gates.                                                                                                                                           |

### Why the Sheet remains the modal owner

The [dialog guide](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-components/dialog) recommends native `dialog` semantics instead of rebuilding modal behavior by hand. RAbbitDen already selected a maintained Base UI primitive through its shadcn foundation. Keeping that single owner satisfies the intent to avoid duplicated focus/dismissal machinery while preserving the agreed component architecture. Do not layer a second manual trap, Escape listener, or native modal lifecycle around it. Evaluate native `dialog` for future controls deliberately, with engine support and interaction tests, rather than silently replacing the chosen foundation.

When navigation opens a different page, focus its heading, bring it into view, and update the document title. A page change from Back or Forward also closes the compact drawer. Escape and dismissal on the same page return focus to the menu button. Base UI makes that choice when the drawer closes. A search or filter change keeps focus in the current interaction.

### Controller navigation

A controller with the browser's standard mapping can move among visible buttons, links and checkboxes with the D-pad. The bottom button uses the focused control. In compact navigation, the right button uses the Sheet's close control. Each action requires a fresh press after release. The app stops reading buttons when its window loses focus and waits for release when it resumes.

Controller movement uses the current layout and scrolls the focused control into view. The inventory table accounts for its sticky header when it reveals a row. Closing file details returns focus to the control that opened it, the visible file button in the same row, or Library results. Keyboard focus and modal behavior stay with the existing controls. Text entry and native select menus use their existing inputs. See [#21](https://github.com/boburning/rabbitden/issues/21) for checks on specific runtimes and devices.

## Palette integration — 2026-12-03

The current [design system](../DESIGN.md#final-palette--2026-12-03) applies the reviewed palette through the existing `tokens.css` owner. The pinned CLI's `color` and `dark-mode` guides informed paired text/fill tokens, system appearance, early HTML color-scheme metadata, actual control borders, blue focus with a surface gap, and system-color fallbacks in forced colors. Impeccable's colorize/craft guidance informed restrained semantic color and the treatment of selected, warning, empty and error states.

To check forced colors in the Windows WebView2 engine without changing the system contrast theme, start a tauri-driver session. Then send `Emulation.setEmulatedMedia` with `forced-colors: active` through msedgedriver's `/session/{id}/ms/cdp/execute` endpoint, and pair it with `prefers-color-scheme` for light and dark palettes. WebDriver pointer moves do not produce `:hover` in WebView2; CDP `Input.dispatchMouseEvent` does. This is engine emulation; a real contrast theme on the device remains separate evidence.

The color form of [`light-dark()`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/color_value/light-dark) is Baseline Widely Available as reviewed on this date. The retrieved dark-mode guide still calls that color form Newly Available; current MDN support data takes precedence for that label. This implementation does not use the newer image form. No duplicate JavaScript theme state or compatibility shim is introduced. Actual platform/WebView support remains a release qualification boundary.

## Evidence and limits

Use focused Vitest checks for state/error contracts and Storybook scenarios for representative UI states. Run browser interaction checks where a real browser is available; a static Storybook build alone does not execute its play functions. Native window, permission, storage, and emulator behavior require their own native tests.

Report measured performance separately from design choices. No Core Web Vitals, accessibility certification, frame-rate, large-library scalability, or cross-platform guarantee follows merely from using these patterns. [Implementation status](IMPLEMENTATION-STATUS.md) records what actually ran and what remains open.

The [recorded CLI retrieval and heuristic scan](verification/modern-web-guidance-2026-12-02.json) found zero legacy-pattern matches in 41 files across 52 rules/38 guides. That scan covers approximately 20% of the guidance corpus. It is a bounded static check, not a substitute for interaction, accessibility, performance, or native-engine verification.
