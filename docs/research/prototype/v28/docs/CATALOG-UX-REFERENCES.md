# Catalog UX references and decisions

Reviewed: December 4, 2026. Scope: Discover, Library, and the shared game page.

This records primary-source guidance consulted before the usability iteration. **Guidance** summarizes a source; **Application** records our product decision. Applications and acceptance checks are hypotheses to verify, not results established by the cited research.

## 1. Make the common path easy to see

**Guidance:** [NN/g: Progressive Disclosure](https://www.nngroup.com/articles/progressive-disclosure/) recommends showing the most important options first, revealing specialized options on request, and making that disclosure obvious. The split depends on users' tasks.

**Application:** Keep search, an identifiable Filters control, compact sorting, and results prominent. Move the complete filter form into one inline panel. Retain the catalog's filters, configurable columns, pagination, and alternate views; reduce their competition for initial attention. Avoid another modal or nested filtering workflow.

## 2. Keep filter context visible

**Guidance:** [Baymard: Applied Filters Overview](https://baymard.com/research-articles/how-to-design-applied-filters) reports that visible applied filters help users confirm selections, understand a result list, and remove constraints. Mobile chips may wrap or scroll, provided additional selections are discoverable.

**Application:** Show removable active-filter chips outside the panel, an applied count, and contextual clearing. Include a filter's category when its value is ambiguous. Changes update results immediately. **Show games** closes the panel and returns to the results; it does not imply a second application step or discard changes. Closing the panel preserves selected filters.

## 3. Adapt composition to the available space

**Guidance:** [Android Developers: Adapt layouts](https://developer.android.com/design/ui/mobile/guides/layout-and-content/adapt-layout) recommends reflow, reveal, and presentation changes. Compact windows favor one pane; wider windows can support more. Components should have appropriate width constraints.

**Application:** Phone layouts expose a compact control group and game entries early. Desktop keeps useful comparison density. Condense introductory chrome, redundant labels, and secondary statistics before reducing touch targets. Game summaries and metadata must rearrange instead of forming a long stack of desktop sections.

## 4. State the actual next action

**Guidance:** [Apple HIG: Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons) recommends labels that clearly communicate purpose, using concise text and a verb where helpful. [Apple HIG: Writing](https://developer.apple.com/design/human-interface-guidelines/writing) emphasizes important information first and consistent language.

**Application:** Replace generic **Review** with the relevant action, such as **Review patch**, **Check game file**, or **Set up emulator**. Offer **Play** or **Continue** only when readiness supports it. Explain reconnection when the companion is unavailable. Keep saving a game independent from preparing or launching it. Make removal an explicit action rather than a surprising consequence of pressing a saved-state label.

## 5. Support returning to play

**Guidance:** [NN/g: Recognition and Recall](https://www.nngroup.com/articles/recognition-and-recall/) describes how recognizable cues, history, saved content, and contextual help reduce memory demands.

**Application:** Library emphasizes identifiable games, recent activity, achievement progress, and the next useful action. A saved game's detail page gives personal progress clear priority while retaining catalog totals. Label award history, current set progress, and Hardcore/Casual scope distinctly; a retained Completed award must not imply the currently displayed count is complete. Distinguish RabbitDen Library membership from Want to Play on RA.

## 6. Implement the inline panel as a disclosure

**Guidance:** [W3C APG: Disclosure](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/) specifies a button operated with Enter or Space, with an accurate `aria-expanded` state and optional `aria-controls`. [W3C: Status Messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) covers result-count updates without moving focus and cautions against excessive announcements.

**Application:** Use a native disclosure button, an identifiable panel, and predictable keyboard order. Keep focus stable while changing filters. Closing from inside must not leave focus in hidden content; return it to an appropriate visible control or results heading. Use concise result-count status feedback rather than announcing the entire result list. An inline panel does not require modal semantics, a focus trap, or an inert background.

## 7. Preserve comfortable interaction and reflow

**Guidance:** [W3C: Target Size (Minimum)](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum) specifies 24×24 CSS pixels or qualifying exceptions at AA. The enhanced threshold is 44×44. [Reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html) addresses accessible presentation at 320 CSS pixels. [Focus Not Obscured](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html) requires focused controls not to be entirely hidden by author-created content.

**Application:** Aim for approximately 44-pixel important touch controls. Recover space through hierarchy and grouping. Account for fixed navigation when scrolling to controls and results. Preserve access to all information at narrow widths and enlarged text.

## Acceptance checks and remaining validation

These checks define intended outcomes; this document does not assert that they have passed.

- At 390×844, Discover and Library show at least one complete game entry before scrolling.
- A saved game presents personal progress and an intelligible next action promptly.
- Several filters can be selected, understood, removed, and reset without losing context.
- Show games and panel closing preserve live filter changes and leave usable focus.
- Empty results identify relevant constraints and provide a recovery action.
- Canonical game routes, membership, subset browsing, progress semantics, and existing functionality remain intact.
- Check desktop, phone, 320-pixel reflow, long titles, enlarged text, keyboard operation, and focus near fixed navigation.

Record actual visual and behavioral verification separately. Further observation with representative players and assistive technology remains valuable. [NN/g: Heuristic Evaluation](https://www.nngroup.com/articles/how-to-conduct-a-heuristic-evaluation/) explains why expert review complements user research. This reference review is neither accessibility certification nor proof of an optimal experience.
