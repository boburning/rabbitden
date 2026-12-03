---
name: RAbbitDen
description: A charcoal desktop workspace inherited from the approved RetroAchievements Hub prototype.
colors:
  bg: "#17191b"
  sidebar: "#131517"
  surface: "#202224"
  surface-raised: "#272a2c"
  surface-hover: "#2d3032"
  line: "#35383a"
  text: "#f1f0e8"
  muted: "#a4a6a8"
  gold: "#e9bd54"
  gold-dim: "#362e1d"
  gold-line: "#65542c"
  green: "#8dc99b"
  green-dim: "#25352a"
  blue: "#78b5f2"
  blue-dim: "#223142"
  blue-line: "#364b61"
  blue-text: "#c0d4e9"
  blue-muted: "#aac1d8"
  red: "#e79a92"
  red-dim: "#3c2b29"
  action-ink: "#211c10"
  action-hover: "#f4ce70"
  input-bg: "#181b1d"
  input-line: "#4a5055"
  selected: "#25303a"
  scroll-thumb: "#756b53"
  scrim: "rgba(0, 0, 0, .65)"
typography:
  ui:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "16px"
    lineHeight: 1.5
  headline:
    fontSize: "30px"
    fontWeight: 650
    lineHeight: 1.25
    letterSpacing: "-0.025em"
  section:
    fontSize: "20px"
    fontWeight: 600
  compact-headline:
    fontSize: "28px"
    fontWeight: 600
  compact-section:
    fontSize: "18px"
    fontWeight: 550
  control:
    fontSize: "14px"
    fontWeight: 600
  metadata:
    fontSize: "12px"
    fontWeight: 400
  data:
    fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace"
rounded:
  compact: "6px"
  control: "8px"
  surface: "12px"
  circular: "50%"
layout:
  sidebar: "232px"
  utilityBar: "68px"
  contentMax: "1680px"
  pagePadding: "32px 34px 48px"
  details: "310px"
---

# RAbbitDen design system

## Authority and scope

This system carries the user-approved prototype's charcoal, gold, and blue language into the first native implementation. It does not replace the prototype with a new visual direction. The previous source `DESIGN.md` and recorded prototype captures establish the incumbent world. The name changes to **RAbbitDen**, and the command is **`raden`** (RADen).

The source of implemented tokens is `apps/desktop/src/tokens.css`. This file records intent and the major values; it does not imply that every prototype workspace has been ported.

## Visual principles

- Gold identifies the principal action, selected navigation, and keyboard focus. Keep it concentrated.
- Blue carries information and compatibility that is not yet known. Green means a successful operation or file presence, never inferred RA compatibility.
- Write statuses in text. “Present” and “Missing” describe local inventory; “Compatibility not checked” describes official identification.
- Use restrained borders and charcoal surface changes to organize work. Do not build a dashboard of empty numerical cards.
- The rabbit identity belongs in the small, legible mark and wordmark. Ordinary tasks retain ordinary names: Library, Add folder, Search files, File details.
- Use the platform system sans for application controls. Reserve monospace for paths, fingerprints, and CLI commands.
- User files provide the eventual visual content. The bootstrap neither downloads game artwork nor invents artwork or progress to imply an identified game.

## First Library surface

The desktop shell has a navigation column, utility bar, and flexible work region. The first-run view puts the folder choice beside a short, ordered explanation. Once files exist, the work region becomes a searchable table with optional file detail and folder scan activity. It is a file inventory until official identification is implemented; the language does not call all scanned files games.

The information banner distinguishes inventory from compatibility. Browser previews have a separate persistent environment banner and require an explicit action to show synthetic examples. Exiting samples discards those values; they are never written into the native database.

The navigation exposes Library, Recovery, and one roadmap page. Root folders come from the published inventory.

## Interaction and recovery

- Choosing a folder uses the native picker. The progress indicator has an unknown total and shows the number of files examined when the core reports it. Cancel and Retry stay beside the scan status. A retry starts from the saved folder after cancellation or interruption.
- A failed operation retains the current snapshot and offers reloading. Partial scan results expose issues and preserve the distinction between successful and incomplete work.
- Rescan uses the selected saved folder. If its recorded location redirects elsewhere, the alert describes the change and keyboard focus stays on Rescan.
- File buttons open an inline detail pane. The RetroAchievements section checks a selected NES/Famicom copy, presents the saved result with its source page and capture time, and keeps the check control in place during progress. At compact widths the pane follows the list and receives focus and scroll so the result is findable.
- Search and availability filters update the displayed scope. Folder counts describe the selected folder; search-result counts describe the filtered rows.
- Copy actions report success or provide a manual selection fallback. Source files are never modified by these controls.
- Workspace Recovery uses native file and folder pickers. Its inline review shows the backup contents, destination, and any conflict before enabling restore. Keep-both restore is the default path. An occupied workspace with a readable current schema shows an inventory comparison and lets the user save or choose its current backup. An explicit replacement or undo review shows the two archive paths, workspace, and inventory differences before enabling apply. Changes to the selected workspace clear the review and current-backup selection. Scan history uses a disclosure with newest-first pages and inline actions to retry eligible attempts.
- The transfer disclosure groups export and folder binding. It displays one page of folder IDs and a separate page of relative paths for the selected folder. Binding names the local directory and leaves file observation to a scan in Library.
- The compact navigation drawer closes on Escape, traps focus while open, and restores focus afterward. Its close and scrim controls are labeled.

## Responsive behavior

At 1190px the sidebar and detail pane narrow. At 990px details flow below the inventory and the first-run guide follows the primary action. At 760px the sidebar becomes a focus-managed drawer; the file list prioritizes filename and availability, with file size below the name. Tables keep semantic headers; columns hidden visually are supplemental, and their content remains in File details.

The desktop opens at 1360 × 900. The window can shrink past the compact breakpoint, where Library and Recovery remain available through the drawer.

## Accessibility and motion

All actions use semantic buttons or links. Every input has a programmatic label, focus is gold with an offset, error/scan feedback has live semantics, and source paths/fingerprints wrap. User selection, scrollbar colors, caret, and tabular numerals inherit the palette. Reduced-motion settings disable drawer movement, scrim fades, and spinner rotation. Control color transitions still communicate state, and the busy indicator retains its label. No entrance motion hides content.

## Verification boundary

Compilation, native execution, visual checks, and platform qualification are recorded separately in `docs/IMPLEMENTATION-STATUS.md`. A successful browser rendering does not prove folder access or native packaging.
