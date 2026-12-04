# UI and UX documentation audit

Prepared December 3, 2026 for RAbbitDen’s RetroAchievements Hub launcher prototype.

## Visual-review correction

The documentation and interaction work below did **not** establish whole-prototype visual quality. The user correctly identified an oversized Home empty state and asked for every section to be reviewed. The subsequent [whole-prototype visual review](WHOLE-PROTOTYPE-VISUAL-REVIEW.md) records rendered inspection, structural corrections and three independent reviewers' iterative rechecks. It supersedes this document's visual acceptance. The historical research, failure tests and scoped interaction results below remain useful evidence; their closure must not be read as a universal interface-quality claim.

## Outcome and scope

This review connected relevant guidance from 80 distinct primary documentation resources to the actual prototype. Research, implementation, source review, failure testing, and browser review were separate activities. The implementation was revised in response to independent findings until the reviewers closed their ledgers. The final integration also retains the concurrent Humanizer copy pass and the existing light/dark palette.

The initial implementation checkout opened at `5c50a3723c859c70607a8b3d9bfc34455d09bd29`. During the review, the copy pass advanced the remote source to `4cdad755411c376384dd09a6ef3de0263b607efc`. The final checkout was opened from that newer commit and the verified interaction changes were reconciled with its copy improvements. The original dirty workspaces were preserved.

“Reviewed” means the applicable substantive guidance or identified sections were retrieved and read. It does not mean every page on each organization’s website was read. The Material website exposed a JavaScript shell for some references, so the review used substantive official Google codelabs. Refactoring UI coverage is limited to its public overview, sample, and contents; the paid book was not accessed. Selected sections of Spectrum’s long grammar reference were read rather than claiming every house-style rule was relevant.

The acceptance statement is **no remaining actionable findings in the reviewed and tested scope**. This is an expert and independent-agent review, not representative-user research, a complete assistive-technology matrix, native emulator certification, or a claim that an interface can never contain another issue.

## Coverage and application

| Documentation family | Resources | Application to this prototype |
| --- | ---: | --- |
| Nielsen Norman Group | 8 | Navigation labels, disclosure, recognition, status, error recovery, and realistic review tasks |
| Adobe Spectrum | 10 | Attention, semantic colors, typography, states, spacing, motion, and accurate action language |
| Material Design, official Google codelabs | 2 | Semantic token roles and adaptive composition without replacing the RA identity |
| Refactoring UI, public material | 1 | Grouping and hierarchy through spacing and surfaces |
| IBM Carbon | 11 | Filters, search, empty states, loading, notifications, dialogs, forms, disclosures, and dense interfaces |
| GOV.UK Design System | 7 | Persistent field errors, input retention, validation, and clear success or failure outcomes |
| Windows design guidance | 4 | Keyboard interaction, navigation, responsive layouts, and dialog behavior |
| Apple Human Interface Guidelines | 5 | Desktop conventions, search, sidebars, modality, and progress feedback |
| KDE Human Interface Guidelines | 2 | Clear default experience with reachable advanced tools |
| Xbox Accessibility Guidelines | 11 | Input, focus, context, error messages, text, motion, timing, and feature documentation |
| W3C APG, WCAG Understanding, and Forms tutorial | 19 | Keyboard operation, focus, semantics, names, status messages, reflow, text spacing, contrast, and motion |
| **Total** | **80** | Distinct pages; repeated retrievals and alternate representations are not additional resources |

The additional Modern Web Guidance implementation guides used were accessibility, natural interactions, and IME-safe Enter submission. They are not included in the 80-document primary-source count.

## Implemented findings

### Orientation, focus, and keyboard operation

| Finding | Implemented behavior | Verification |
| --- | --- | --- |
| A workspace change could leave focus behind in navigation | Deliberate route navigation focuses the destination H1; initial loading does not force focus | Desktop and mobile route checks |
| In-place rerenders could lose the selected control, text caret, or disclosure state | A shared interaction helper captures the active control and selection, restores its replacement, and preserves native details state | Library search/filters, achievement controls, documentation, and source review |
| Typing the first global-search character could trigger navigation and steal focus | Library navigation caused by global search retains the search input and caret | Desktop Home-to-search check |
| Dialog updates and closing could leave focus on removed elements | Native dialog headings receive initial focus; updates preserve equivalent controls; close returns to the actual invoker or its replacement | Mode dialog, source validation dialog, and About dialog |
| A mobile drawer exposed background controls to keyboard navigation | The open drawer is modal, its background is inert, Tab wraps within it, Escape closes it, and focus returns to its actual opener | Independent 390px browser check, including More as opener |
| A rerendered mobile dock could discard focus | Dock markup is retained while its parent route remains unchanged | Source review and mobile navigation review |
| Focus and selected state were not consistently distinguishable | Mode, achievement, history, Studio, and hint controls expose their selected/pressed state | Source and browser review |
| Filter and sort changes on narrow screens jumped to a summary | Focus stays on the selected filter or sort control, while the disclosure stays expanded | Independent keyboard and pointer re-review |
| The command palette handled composition and arrow keys too broadly | Composition input is ignored by shortcut execution; Enter handles the composition fallback; result arrows are scoped to the query | Source review and command palette regression checks |
| Empty command results put an ordinary button inside a listbox | Empty-state recovery sits outside the hidden result listbox and reports the correct combobox expansion state | Desktop no-match/clear-search check |
| Blind-play and practice controls had incomplete or mismatched names | Controls reference the visible label text | Source review |
| Titles did not identify subviews reliably | Document titles reflect the active heading and Documentation or Studio subview; decorative Library counts are excluded | Desktop title checks and source review |

### Recovery, forms, and persistence

| Finding | Implemented behavior | Verification |
| --- | --- | --- |
| Source validation depended on disappearing notifications | Required name and path errors remain beside their inputs, link programmatically to the fields, and focus the first invalid field | Desktop missing-fields submission |
| Custom dates could update results before a valid range existed | Date edits remain drafts until Apply dates; invalid, blank, or reversed dates preserve the prior results and identify the field to correct | Automated date cases and desktop reversed-range check |
| Critical errors disappeared before recovery | Error notifications remain until dismissed; dialog errors remain available after closing; stable live regions announce status | Source review and notification mechanism review |
| Browser-storage failures could still produce a saved-success message | Persistence returns an outcome; success confirmations follow successful writes; failed authored notes remain in memory with an explicit status | Failure tests across collections, searches, game notes, history, recap, and plans |
| Retrying a failed play-plan wrap-up could duplicate history or discard the draft | A failed wrap-up retains the draft and pending entry; retry updates that entry and clears the draft only after success | Repeated failure, retry, and reload test |
| Achievement and handheld notes could imply unconditional saving | Their inline status follows the owner’s persistence result and remains accurate after rendering | Source review and note failure tests |
| Saved shelves and Discovery actions could report false durable success | Save confirmations are conditional; failed shelf writes retain dirty/error state | Source review and existing regression coverage |
| A failed search could resemble a new, empty collection | Empty-state messages distinguish collection membership from query/system refinements | Recovery tests and Library search checks |
| Clearing refinements could change the user’s collection | Clear filters keeps the chosen shelf; archive clear-search keeps Active or Archived selected | Unit and desktop archive checks |
| An empty shelf’s recovery button did not open its picker | A dedicated external action opens both organization and the add-games picker, clears its query, and focuses its search field | Independent isolated execution and collection regression test |
| The all-archived recovery route could show Active games | Browse archived games explicitly opens Archived and clears the query | Independent source check and recovery test |

### Accurate scope and information hierarchy

| Finding | Implemented behavior | Verification |
| --- | --- | --- |
| The global mode control did not explain its scope | A visible Launch default label separates launch preference from progress and confirmed session mode | Desktop/mobile inspection |
| Every navigation destination had similar visual weight | Visible task groups organize Play & progress, Library & setup, and Create & help; every destination remains reachable | Desktop and mobile inspection |
| Home’s disclosure label did not predict its contents | The label names plans, library, devices, and unfinished work | Source and layout review |
| File recognition was described as complete play readiness | Library, Compatibility, scan results, and activity use Verified/Files verified; launch checks remain a separate step | Research review, source review, and browser Library check |
| Scan progress lacked programmatic state | The scan exposes progress values and a named status | Source review and launcher tests |
| Sample workspace and Journey controls overstated persistence or transfer | Snapshot, restore, sync, advice, review marks, routes, and investigation notes describe their actual preview or visit lifetime near the action | Independent scope ledger and integration review |
| The Continue archive guard was tied to Chrono rather than the featured game | The guard uses the actual featured game ID | Source and regression review |
| Home shortcuts clipped with narrow width and increased spacing | Links wrap without horizontal clipping | Independent 320px check: 273px client and scroll width |

## Preserved design and behavior

The review retains the charcoal, gold, and blue RA identity, authentic game artwork, the current OS-aware light/dark palette, semantic color roles, and reduced-motion behavior. It preserves the v15 achievement model: shared Working on state, objective notes and checklist state, deliberate spoiler reveals, independent goal/set/mode choices, and the distinction between historical awards and current set requirements.

The concurrent copy pass remains in place, including task-oriented headings, consistent domain terms, distinctions among pending and confirmed outcomes, reference-only travel packs, native integration limitations, and the separate copy created by importing a plan. Detailed editorial decisions remain in [HUMANIZER-COPY-PASS.md](HUMANIZER-COPY-PASS.md).

## Review rounds

1. Three read-only research/review assignments examined design principles, enterprise/desktop/recovery patterns, and W3C interaction/accessibility guidance. The implementation owner mapped findings to the prototype.
2. The independent interaction reviewer reported F1–F15 covering route and update focus, dialogs, mobile navigation, disclosures, keyboard handling, control state/names, form validation, scan semantics, the featured-game archive guard, and titles.
3. A review of the shared helper caught stale announcements, heading priority, hidden-control fallback, heading restoration, subview titles, dock replacement, and stable live-region issues. Those mechanisms were revised and rechecked.
4. The recovery reviewer rechecked storage and sample boundaries, then identified three remaining defects: the shelf picker did not open, archive recovery could select Active, and scan completion overstated readiness. All three were fixed and that ledger was closed.
5. Browser review found two final narrow-layout problems: achievement filter/sort focus moved to the summary, and Home shortcuts overflowed under increased spacing. Both were fixed and independently reverified.
6. The newer published copy pass was merged into a fresh checkout. Reviewers rechecked preserved behavior and sample wording; the Compatibility description was tightened to file verification. They also caught unconditional “stay saved” preservation messages that could contradict a failed storage write. Those messages now say work is kept or unchanged; durable-save confirmations remain conditional. Release verification was rerun against this combined source.

## Verification record

- Automated suite: `node --test --test-reporter=tap tests/*.test.cjs`. Final combined-source result is recorded in the release closeout below.
- Added meaningful failure/recovery coverage for rejected storage writes, retained drafts and notes, single-entry retries, invalid and reversed date ranges, archive search recovery, and empty-shelf picker access.
- Updated existing test doubles for the actual DOM methods used by the shell and corrected prose/markup assertions after the heading and copy changes.
- Desktop browser checks covered route focus, global search across navigation, Library refinements, source-form errors, dialog update/return focus, command no-match recovery, Documentation search and selected-reader focus, invalid dates, and archive search recovery.
- Independent browser checks covered Home and achievement flows at 320px and 390px, additional layout checks at 760px and 1024px, light and dark appearance, and increased text spacing.
- Mobile drawer checks verified inert background content, Tab/Shift+Tab containment, Escape, and return to the actual More invoker. A native About dialog remained scrollable and within its 250px content width at 320px with increased spacing.
- Achievement review restored Hardcore, For my goal, and Set order. No browser storage reset was performed.
- Observed console errors came from browser-extension metadata reporting; no app-source exception was observed during the checked flows.
- The temporary viewport/theme/spacing QA wrapper is removed from the deliverable. The downloadable native companion is rebuilt from the matching final frontend sources.

### Release closeout

- Final combined-source regression suite: **314 passed, 0 failed, 0 skipped**.
- All **50 application JavaScript modules** passed syntax checks.
- An independent Acorn comparison found the verified UX checkout and integrated checkout identical in executable structure after excluding prose text and source locations. A separate check preserved selectors, storage keys, event names, route calls, machine-state strings, and structural HTML attributes. Stylesheets remained byte-identical to the reviewed version.
- The native companion archive contains **116 files**. Its packaging verifier checked integrity, portable paths, metadata, and every archived byte against the matching source.
- Archive SHA-256: `58b5967aa13b9c17b9cec70498daf92b60fdfed841c9f7a7d0ccde3366ddf8f4`.
- The integrated recovery/persistence reviewer renewed agreement after the final preservation-language corrections. The independent interaction reviewer then passed the final integrated browser check: Home, dialog heading/return focus, command no-match recovery, arrow/Enter navigation, destination H1 focus, specific page titles, and stable status hosts.
- Both independent ledgers are closed. The implementation owner and reviewers agree that no actionable findings remain within this documented review scope.

Publication uses the existing Site and preserves its owner-private audience. See the final task response for the release link.

## Primary-source ledger

### Nielsen Norman Group — 8

- [10 Usability Heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/) — substantive heuristic sections.
- [Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/) — labels, task frequency, and disclosure depth.
- [Recognition and Recall](https://www.nngroup.com/articles/recognition-and-recall/) — visible choices and context.
- [Error-Message Guidelines](https://www.nngroup.com/articles/error-message-guidelines/) — cause, recovery, location, and retained input.
- [Menu-Design Checklist](https://www.nngroup.com/articles/menu-design/) — visibility, labels, position, interaction, and orientation.
- [3 Common IA Mistakes](https://www.nngroup.com/articles/3-ia-mistakes/) — predictable destination labels.
- [Progress Indicators](https://www.nngroup.com/articles/progress-indicators/) — immediate feedback and credible progress.
- [Usability Testing 101](https://www.nngroup.com/articles/usability-testing-101/) — realistic tasks and the limits of expert review.

### Adobe Spectrum — 10

- [Attention hierarchy](https://spectrum.adobe.com/foundations/attention-hierarchy).
- [Color system](https://spectrum.adobe.com/page/color-system/).
- [Typography](https://spectrum.adobe.com/page/typography/).
- [Applying the type system](https://spectrum.adobe.com/foundations/typography/applying-the-type-system).
- [States](https://spectrum.adobe.com/page/states/).
- [Motion](https://spectrum.adobe.com/foundations/behavior/motion).
- [Spacing](https://spectrum.adobe.com/page/spacing/).
- [Grammar and mechanics](https://spectrum.adobe.com/content/grammar-and-mechanics) — selected sections on voice, capitalization, punctuation, pronouns, dates, and numbers.
- [Writing with visuals](https://spectrum.adobe.com/page/writing-with-visuals/).
- [Voice framework](https://spectrum.adobe.com/content/voice-and-tone).

### Material Design and Refactoring UI — 3

- [Create an accessible and personalized theme and brand with Material Design 3](https://developer.android.com/codelabs/m3-design-theming) — official Google codelab; substantive semantic-token, color-role, and typography guidance.
- [Design an Adaptive Layout with Material Design](https://developer.android.com/codelabs/adaptive-material-guidance) — official Google adaptive-layout guidance and exercises.
- [Refactoring UI](https://refactoringui.com/) — public overview, sample, and contents only.

### IBM Carbon — 11

- [Filtering](https://www.carbondesignsystem.com/building-blocks/core/patterns/filtering).
- [Search](https://www.carbondesignsystem.com/building-blocks/core/patterns/search).
- [Empty states](https://www.carbondesignsystem.com/building-blocks/core/patterns/empty-states).
- [Loading](https://www.carbondesignsystem.com/building-blocks/core/patterns/loading).
- [Notifications](https://www.carbondesignsystem.com/building-blocks/core/patterns/notifications).
- [Dialogs](https://www.carbondesignsystem.com/building-blocks/core/patterns/dialogs).
- [Disclosures](https://www.carbondesignsystem.com/building-blocks/core/patterns/disclosures).
- [Disabled states](https://www.carbondesignsystem.com/building-blocks/core/patterns/disabled-states).
- [Data table guidelines](https://www.carbondesignsystem.com/building-blocks/core/components/data-table/guidelines).
- [Forms](https://www.carbondesignsystem.com/building-blocks/core/patterns/forms).
- [Global header](https://www.carbondesignsystem.com/building-blocks/core/patterns/global-header).

### GOV.UK Design System — 7

- [Recover from validation errors](https://design-system.service.gov.uk/patterns/validation/).
- [Error summary](https://design-system.service.gov.uk/components/error-summary/).
- [Text input](https://design-system.service.gov.uk/components/text-input/).
- [Error message](https://design-system.service.gov.uk/components/error-message/).
- [Confirmation pages](https://design-system.service.gov.uk/patterns/confirmation-pages/).
- [Service unavailable pages](https://design-system.service.gov.uk/patterns/service-unavailable-pages/).
- [Problem with the service pages](https://design-system.service.gov.uk/patterns/problem-with-the-service-pages/).

### Desktop platform guidance — 11

- [Windows keyboard interactions](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-interactions).
- [Windows navigation basics](https://learn.microsoft.com/en-us/windows/apps/design/basics/navigation-basics).
- [Windows responsive design](https://learn.microsoft.com/en-us/windows/apps/design/layout/responsive-design).
- [Windows dialogs](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/dialogs-and-flyouts/dialogs).
- [Apple: Designing for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos.md).
- [Apple: Modality](https://developer.apple.com/design/human-interface-guidelines/modality.md).
- [Apple: Searching](https://developer.apple.com/design/human-interface-guidelines/searching.md).
- [Apple: Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars.md).
- [Apple: Progress indicators](https://developer.apple.com/design/human-interface-guidelines/progress-indicators.md).
- [KDE: Simple by default](https://develop.kde.org/hig/simple_by_default/).
- [KDE: Powerful when needed](https://develop.kde.org/hig/powerful_when_needed/).

### Xbox Accessibility Guidelines — 11

- [Overview](https://docs.xbox.com/build/game-principles/accessibility/xbox-accessibility-guidelines).
- [101: Text display](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-101-text-display).
- [103: Additional cues](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-103-additional-cues).
- [107: Input](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-107-input).
- [112: UI navigation](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-112-ui-navigation).
- [113: UI focus handling](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-113-ui-focus-handling).
- [114: UI context](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-114-ui-context).
- [115: Error messages](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-115-error-messages).
- [116: Time limits](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-116-time-limits).
- [117: Visual distractions and motion](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-117-visual-distractions-motion).
- [121: Accessible feature documentation](https://docs.xbox.com/build/game-principles/accessibility/xag-deep-dives/xag-121-accessible-feature-documentation).

### W3C — 19

- [APG: Developing a keyboard interface](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/).
- [APG: Modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/).
- [APG: Disclosure](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/).
- [APG: Combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/).
- [APG: Listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/).
- [APG: Tabs](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/).
- [APG: Switch](https://www.w3.org/WAI/ARIA/apg/patterns/switch/).
- [WCAG Understanding: Keyboard](https://www.w3.org/WAI/WCAG22/Understanding/keyboard.html).
- [WCAG Understanding: Focus not obscured, minimum](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html).
- [WCAG Understanding: Page titled](https://www.w3.org/WAI/WCAG22/Understanding/page-titled.html).
- [WCAG Understanding: Status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html).
- [WCAG Understanding: Label in name](https://www.w3.org/WAI/WCAG22/Understanding/label-in-name.html).
- [WCAG Understanding: Reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html).
- [WCAG Understanding: Text spacing](https://www.w3.org/WAI/WCAG22/Understanding/text-spacing.html).
- [WCAG Understanding: Target size, minimum](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html).
- [WCAG Understanding: Contrast, minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html).
- [WCAG Understanding: Non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html).
- [WCAG Understanding: Animation from interactions](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html).
- [Forms tutorial: User notifications](https://www.w3.org/WAI/tutorials/forms/notifications/).
