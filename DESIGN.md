---
name: RAbbitDen
description: A gold and blue interface with charcoal and warm neutral themes inherited from the approved RetroAchievements Hub prototype.
colors:
  bg: 'light-dark(#f7f5ef, #1a1a1a)'
  sidebar: 'var(--bg)'
  surface: 'light-dark(#fffcf5, #232323)'
  surface-raised: 'light-dark(#edeae2, #2a2a2a)'
  surface-hover: 'var(--surface-raised)'
  line: 'light-dark(#d2cfc6, #414141)'
  text: 'light-dark(#242424, #eeeae2)'
  muted: 'light-dark(#62646b, #a7a9b0)'
  gold: 'light-dark(#806000, #f5c542)'
  gold-dim: 'light-dark(#fff0c2, #332b18)'
  gold-line: 'var(--gold)'
  primary: '#f5c542'
  primary-line: 'light-dark(#806000, #f5c542)'
  green: 'light-dark(#236b45, #76c99a)'
  green-dim: 'var(--surface)'
  blue: 'light-dark(#1767b0, #2c97fa)'
  focus: 'var(--blue)'
  blue-dim: 'var(--selected)'
  blue-line: 'var(--selected-line)'
  blue-text: 'var(--selected-text)'
  blue-muted: 'var(--selected-text)'
  red: 'light-dark(#ab3438, #f17878)'
  warning: 'light-dark(#8a490d, #f0a35e)'
  red-dim: 'var(--surface)'
  action-ink: '#1a1a1a'
  action-hover: '#ffd66b'
  action-pressed: '#cc9900'
  input-bg: 'var(--surface)'
  input-line: 'light-dark(#807d76, #7b7e86)'
  selected: 'light-dark(#dfedfc, #1b344b)'
  scroll-thumb: 'var(--input-line)'
  scrim: 'rgba(0, 0, 0, 0.65)'
typography:
  ui:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: '16px'
    lineHeight: 1.5
  headline:
    fontSize: '30px'
    fontWeight: 650
    lineHeight: 1.25
    letterSpacing: '-0.025em'
  section:
    fontSize: '20px'
    fontWeight: 600
  compact-headline:
    fontSize: '28px'
    fontWeight: 600
  compact-section:
    fontSize: '18px'
    fontWeight: 550
  control:
    fontSize: '14px'
    fontWeight: 600
  metadata:
    fontSize: '12px'
    fontWeight: 400
  data:
    fontFamily: 'ui-monospace, SFMono-Regular, Consolas, monospace'
rounded:
  small: '4px'
  compact: '6px'
  control: '8px'
  surface: '12px'
  circular: '50%'
layout:
  sidebar: '232px'
  utilityBar: '68px'
  contentMax: '1680px'
  pagePadding: '32px 34px 48px'
  details: '310px'
---

# RAbbitDen design system

## Authority and scope

This system carries the user-approved prototype's charcoal, gold, and blue language into the first native implementation. It does not replace the prototype with a new visual direction. The previous source `DESIGN.md` and recorded prototype captures establish the incumbent world. The name changes to **RAbbitDen**, and the command is **`raden`** (RADen).

The source of implemented tokens is `apps/desktop/src/tokens.css`. This file records intent and the major values; it does not imply that every prototype feature has been ported.

## Visual principles

- Gold identifies the principal action, brand and achievement emphasis. An unavailable filled button that stays in the keyboard order uses a neutral fill and keeps its focus outline. Windows High Contrast uses the system’s disabled text color. Blue identifies links, selection and keyboard focus. Keep both accents concentrated in these roles.
- Blue carries information and compatibility that is not yet known. Green means a successful operation or file presence, never inferred RA compatibility.
- Write statuses in text. “Present” and “Missing” describe local inventory; “Compatibility not checked” describes official identification.
- Use restrained borders and charcoal surface changes to organize work. Do not build a dashboard of empty numerical cards.
- The rabbit identity belongs in the small, legible mark and wordmark. Ordinary tasks retain ordinary names: Library, Add folder, Search files, File details.
- Use the platform system sans for application controls. Reserve monospace for paths, fingerprints, and CLI commands.
- User files provide the eventual visual content. The bootstrap neither downloads game artwork nor invents artwork or progress to imply an identified game.

## Final palette — 2026-12-03

The reviewed palette is implemented in `apps/desktop/src/tokens.css`. Shared controls and native form surfaces follow the system preference by default through `color-scheme: light dark`. The navigation’s **Appearance** section can pin **Light** or **Dark** in this installation’s WebView storage. **System** clears the override. Forced colors take precedence. The CSS color form of `light-dark()` is Baseline Widely Available. Native-engine release qualification remains separate.

| Role                                            | Light                             | Dark                              |
| ----------------------------------------------- | --------------------------------- | --------------------------------- |
| Canvas                                          | `#F7F5EF`                         | `#1A1A1A`                         |
| Surface / raised surface                        | `#FFFCF5` / `#EDEAE2`             | `#232323` / `#2A2A2A`             |
| Primary / secondary text                        | `#242424` / `#62646B`             | `#EEEAE2` / `#A7A9B0`             |
| Decorative divider / necessary control boundary | `#D2CFC6` / `#807D76`             | `#414141` / `#7B7E86`             |
| Primary fill / hover / pressed                  | `#F5C542` / `#FFD66B` / `#CC9900` | Same                              |
| Text on every primary fill                      | `#1A1A1A`                         | Same                              |
| Gold foreground / tinted surface                | `#806000` / `#FFF0C2`             | `#F5C542` / `#332B18`             |
| Link / focus                                    | `#1767B0`                         | `#2C97FA`                         |
| Selected surface                                | `#DFEDFC`                         | `#1B344B`                         |
| Success / attention / error foreground          | `#236B45` / `#8A490D` / `#AB3438` | `#76C99A` / `#F0A35E` / `#F17878` |

Bright gold is a fill, while `--gold` is a theme-specific foreground. Light-theme primary controls use the darker gold boundary. Keep the blue focus outline separated from a gold fill by the surrounding surface. Use strong control borders for inputs and secondary buttons; the quieter divider is only for structural separation.

Selected surfaces use neutral text and neutral underlined links. Dark source blue on the selected blue surface is only 4.22:1, so it is reserved there for icons or outlines. Information panels use the selected surface with explicit neutral text; status foregrounds remain on neutral surfaces, with attention text on the gold tint. Selected navigation and rows also gain a real border and heavier text, and status labels remain written out.

**Increase contrast** is a device preference in **Appearance**. It strengthens secondary text, links, focus outlines, and control boundaries in either color scheme. The palette also applies these colors when the system requests more contrast. Windows High Contrast takes precedence over both preferences.

Windows High Contrast uses system colors. Selection uses `Highlight` text and a line wider than an ordinary boundary on `Canvas`. Primary hover or press uses `Highlight` text and border on `Canvas`. In WebView2, Chromium drew a `Canvas` readability backplate behind forced text, so `HighlightText` on a `Highlight` fill appeared on `Canvas` and could disappear. `Highlight` on `Canvas` stays readable with or without a backplate. Application colors never disable the browser's forced-color adjustment. Success/error panels use the neutral surface so the foreground status tokens keep their measured contrast in both themes.

### Palette references

Reviewed 2026-12-03. The adapted palette retains RetroAchievements' source charcoal surfaces, `#CC9900` gold and `#2C97FA` blue; `#F5C542` and the additional semantic values are RAbbitDen choices, not an official RetroAchievements brand specification.

- [RetroAchievements source theme](https://github.com/RetroAchievements/RAWeb/blob/master/resources/css/theme.css).
- [WCAG 2.2 text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html), [non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html), and [use of color](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html).
- [MDN colors and luminance](https://developer.mozilla.org/en-US/docs/Web/Accessibility/Guides/Colors_and_Luminance), [OKLCH](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/color_value/oklch), and [light-dark()](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/color_value/light-dark).
- [Material accessible color roles](https://developer.android.com/codelabs/m3-design-theming), [Adobe color wheel](https://www.adobe.com/express/learn/blog/color-wheel-explained), and [Adobe color contrast](https://www.adobe.com/uk/creativecloud/design/discover/color-contrast.html).
- [Chrome Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance), retrieved with the repository's pinned `guidance:search` and `guidance:read` commands for `color` and `dark-mode`.

## Interface copy

Follow [Writing for RAbbitDen](docs/WRITING-GUIDANCE.md), adapted from the pinned STE80 Humanizer reference. Headings name tasks or states. Controls name actions. Help explains a requirement or consequence, and errors explain the available recovery. Keep the game's personality where it helps users understand the interface.

Preserve the difference between a local file observation, a captured source, an official match, and a server-confirmed award. Empty states must describe the current filters and read result. Sample and native states need accurate labels. Keep Casual, Hardcore, unlock, achievement, Beat, Complete, and Master when they carry their domain meaning.

Review text in its full interaction, including dynamic values, narrow layouts, and accessible names. The copy workflow complements Impeccable and the existing component system.

## First Library surface

The desktop shell has a navigation column, utility bar, and flexible work region. The first-run view puts the folder choice beside a short, ordered explanation. Once files exist, the work region becomes a searchable table with optional file detail and folder scan activity. It is a file inventory until official identification is implemented; the language does not call all scanned files games.

The information banner distinguishes inventory from compatibility. Browser previews have a separate persistent environment banner and require an explicit action to show synthetic examples. Exiting samples discards those values; they are never written into the native database.

The navigation exposes Library, Recovery, and one roadmap page. Root folders come from the published inventory.

## Interaction and recovery

- Choosing a folder uses the native picker. The progress indicator has an unknown total and shows the number of files examined when the core reports it. Cancel and Retry stay beside the scan status. A retry starts from the saved folder after cancellation or interruption.
- A failed operation retains the current snapshot and offers reloading. Partial scan results expose issues and preserve the distinction between successful and incomplete work.
- Rescan uses the selected saved folder. If its recorded location redirects elsewhere, the alert describes the change and keyboard focus stays on Rescan.
- File buttons open an inline detail pane. The RetroAchievements section checks a selected NES/Famicom copy, presents the saved result with its source page and capture time, and keeps the check control in place during progress. At compact widths the pane follows the list and receives focus and scroll so the result is findable.
- A unique game index match adds a flat **Saved progress** group inside that section. Name the local account above the counts and highest game award. Keep the fetch time beside the saved data and let labels wrap in the narrow detail pane. Keep the saved counts visible during a refresh and report the result beside the refresh action.
- Search and availability filters update the displayed scope. Folder counts describe the selected folder; search-result counts describe the filtered rows.
- Copy actions report success or provide a manual selection fallback. Source files are never modified by these controls.
- Workspace Recovery uses native file and folder pickers. Its inline review shows the backup contents, destination, and any conflict before enabling restore. Keep-both restore is the default path. An occupied workspace with a readable current schema shows an inventory comparison and lets the user save or choose its current backup. An explicit replacement or undo review shows the two archive paths, workspace, and inventory differences before enabling apply. Changes to the selected workspace clear the review and current-backup selection. Scan history uses a disclosure with newest-first pages and inline actions to retry eligible attempts.
- The transfer disclosure groups export and folder binding. It displays one page of folder IDs and a separate page of relative paths for the selected folder. Binding names the local directory and leaves file observation to a scan in Library.
- The compact navigation drawer closes on Escape, traps focus while open, and restores focus afterward. Its close and scrim controls are labeled.

## Responsive behavior

At 1190px the sidebar and detail pane narrow. At 990px details flow below the inventory and the first-run guide follows the primary action. At 760px the sidebar becomes a focus-managed drawer; the file list prioritizes filename and availability, with file size below the name. Tables keep semantic headers; columns hidden visually are supplemental, and their content remains in File details.

The desktop opens at 1360 × 900. The window can shrink past the compact breakpoint, where Library and Recovery remain available through the drawer.

## Accessibility and motion

**Larger text** in **Appearance** increases the app’s text size by 25 percent on this device. Shared text sizes use relative units, so the default follows the WebView’s base font size. Keep text containers flexible so labels and messages can wrap at larger sizes.

**Compact file rows** uses less vertical space in the desktop Library’s scanned file list. The file targets keep a 44 px minimum and rows can grow to fit their text.

All actions use semantic buttons or links. Every input has a programmatic label, focus is blue with a 3px surface gap, error/scan feedback has live semantics, and source paths/fingerprints wrap. User selection, scrollbar colors, caret, and tabular numerals inherit the palette. Open **Appearance** in navigation to save **Reduce motion** on this device. The app follows the system preference when the checkbox is off. When either setting reduces motion, the drawer, scrim, and busy indicator appear without movement or fading. Control color transitions still communicate state, and the busy indicator retains its label. No entrance motion hides content.

## Verification boundary

Compilation, native execution, visual checks, and platform qualification are recorded separately in `docs/IMPLEMENTATION-STATUS.md`. A successful browser rendering does not prove folder access or native packaging.
