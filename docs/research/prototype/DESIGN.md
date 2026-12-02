---
name: RetroAchievements Hub prototype
description: A charcoal desktop workspace shaped by the RetroAchievements website.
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
  green: "#8dc99b"
  green-dim: "#25352a"
  blue: "#78b5f2"
  blue-dim: "#223142"
  red: "#e79a92"
  red-dim: "#3c2b29"
  action-ink: "#211c10"
  action-hover: "#f4ce70"
  input-bg: "#181b1d"
  input-line: "#4a5055"
  nav-text: "#afb2b5"
  studio-side: "#1d1f21"
  studio-selected: "#25303a"
  studio-selected-line: "#405669"
  scroll-thumb: "#8b7543"
  scroll-track: "#292b2d"
  continue-ground: "#1c2328"
  game-ground: "#1d2225"
  repair-banner: "#27251f"
  repair-plan: "#24231f"
  receipt-ground: "#202a23"
  command-selected: "#383120"
typography:
  display:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "clamp(28px, 3vw, 42px)"
    fontWeight: 650
    lineHeight: 1.12
    letterSpacing: "-0.03em"
  feature:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "34px"
    fontWeight: 650
    lineHeight: 1.13
    letterSpacing: "-0.03em"
  headline:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "30px"
    fontWeight: 650
    lineHeight: 1.2
    letterSpacing: "-0.025em"
  section:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "20px"
    fontWeight: 650
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  title:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "16px"
    fontWeight: 650
    lineHeight: 1.5
  body:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "14px"
    fontWeight: 550
    lineHeight: 1.4
  field:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  metadata:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.4
  code:
    fontFamily: "ui-monospace, SFMono-Regular, Consolas, monospace"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  studio-headline:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Segoe UI", Arial, sans-serif'
    fontSize: "28px"
    fontWeight: 650
    lineHeight: 1.2
    letterSpacing: "-0.025em"
rounded:
  badge: "4px"
  compact: "6px"
  input: "7px"
  control: "8px"
  toast: "10px"
  surface: "12px"
  dialog: "14px"
spacing:
  xxs: "4px"
  xs: "8px"
  sm: "12px"
  md: "16px"
  lg: "20px"
  xl: "24px"
  xxl: "28px"
  feature: "30px"
  page: "34px"
components:
  button-primary:
    backgroundColor: "{colors.gold}"
    textColor: "{colors.action-ink}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "9px 14px"
    height: "39px"
  button-primary-hover:
    backgroundColor: "{colors.action-hover}"
    textColor: "{colors.action-ink}"
  button-secondary:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "9px 14px"
    height: "39px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "9px 14px"
  button-danger:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.red}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "9px 14px"
  input:
    backgroundColor: "{colors.input-bg}"
    textColor: "{colors.text}"
    typography: "{typography.field}"
    rounded: "{rounded.input}"
    padding: "10px 12px"
    height: "42px"
  navigation:
    backgroundColor: "transparent"
    textColor: "{colors.nav-text}"
    typography: "{typography.label}"
    rounded: "{rounded.control}"
    padding: "10px 12px"
    height: "46px"
  navigation-active:
    backgroundColor: "{colors.gold-dim}"
    textColor: "{colors.gold}"
  status-ready:
    backgroundColor: "transparent"
    textColor: "{colors.green}"
    typography: "{typography.metadata}"
  panel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.surface}"
  studio-achievement:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    typography: "{typography.field}"
    rounded: "{rounded.control}"
    padding: "15px 10px"
  studio-achievement-selected:
    backgroundColor: "{colors.studio-selected}"
    textColor: "{colors.text}"
  game-hero:
    backgroundColor: "{colors.game-ground}"
    textColor: "{colors.text}"
    typography: "{typography.display}"
    rounded: "{rounded.dialog}"
    padding: "30px"
  achievement-row:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    padding: "20px 0"
  repair-plan:
    backgroundColor: "{colors.repair-plan}"
    textColor: "{colors.text}"
    rounded: "{rounded.surface}"
    padding: "23px"
  repair-receipt:
    backgroundColor: "{colors.receipt-ground}"
    textColor: "{colors.text}"
    rounded: "{rounded.surface}"
    padding: "23px"
  command-result:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "10px 11px"
    height: "68px"
  command-result-selected:
    backgroundColor: "{colors.command-selected}"
    textColor: "{colors.text}"
  offline-award:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    padding: "17px 0"
---

# Design System: RetroAchievements Hub prototype

## Overview

**Creative North Star: "RetroAchievements as a desktop workspace"**

The user selected the RetroAchievements website as the visual reference. The implemented prototype translates its charcoal ground, gold emphasis, blue links, and recognizable game art into a desktop launcher workspace. This north-star phrase describes that translation; it is not an additional approved metaphor or an official RetroAchievements identity.

The interface is dense enough to compare games and repair readiness issues without hiding the artwork. Neutral borders and restrained surface changes organize the tool. Status words, compact icons, and semantic colors communicate what can happen next. The visual system documented here belongs to this prototype; it does not establish a standing framework or native-app preference.

The full game workspace, batch repair plan, offline play workspace, command palette, and focus view extend that same language. Game artwork receives more space when it is the current subject; plan summaries and command selections use subdued warm surfaces; completed repair receipts use a subdued green surface. Offline preparation and local awards use the existing status colors with written outcomes. These additions express content and state within the incumbent palette.

**Key Characteristics:**

- Charcoal surfaces with a warmer white reading color.
- Gold actions and focus; blue secondary links and selected editor rows.
- Real game artwork with readable, separate status information.
- Compact application navigation, tables, and ordinary form controls.
- Visible simulation labels and explicit state descriptions.
- Responsive task regions that preserve the next action and expose detail on demand.

## Colors

The palette uses charcoal neutrals for sustained browsing, warm gold for the principal interaction, and cool blue for secondary information.

### Primary

- **Achievement gold** (`gold`) identifies primary actions, progress, current navigation, and keyboard focus. Its darker companion (`gold-dim`) supports selected navigation without flooding the workspace.
- **Action ink** provides dark text on gold buttons; **Action hover** is the lighter observed hover variant.
- **Repair banner**, **Repair plan**, and **Command selected** are the warmer charcoal treatments for a repair invitation, its review summary, and the active palette result. They support gold emphasis without turning entire task regions into bright actions.

### Secondary

- **Link blue** (`blue`) identifies links, setup or unknown status, and sample addresses. Its dim companion supports quieter blue state surfaces.
- The creator editor uses separate **Studio selected** and **Studio selected line** tones to locate the active achievement without competing with the save action.

### Tertiary

- **Readiness green** (`green`) marks ready states and successful demo tests.
- Offline preparation uses blue for queued work, green for a prepared sample, and gold when its selected file changes. Local awards remain gold while pending; accepted and already-recorded demo outcomes use green; authentication and rejection states use red. The written label distinguishes these meanings within the shared palette.
- **Receipt ground** provides the quiet green surface for the batch outcome and undo controls. Written job results still distinguish prepared, failed, cancelled, and undone work.
- **Attention red** (`red`) marks errors and destructive controls. The related dim tones are available for existing state treatments.

### Neutral

- **Workspace charcoal**, **Sidebar charcoal**, **Surface**, and **Raised surface** form the implemented depth hierarchy.
- **Warm text** is the reading color. **Muted text** carries metadata and secondary guidance. **Line** separates neighboring regions.
- Input and studio-side neutrals preserve the slight tonal differences found in the source stylesheets.
- **Continue ground** and **Game ground** are the observed cool charcoal bases beneath the continue-playing scene and game hero. Their matching directional overlays keep headings separate from the image detail.
- **Scroll thumb** and **Scroll track** are shared by creator selection, game tabs, and command results. The shell and library tabs use a quieter warm-neutral scrollbar variant.

The added surface roles above are the intentional large-area treatments in the new workspaces. Local border tints, translucent artwork overlays, and secondary text adjustments remain component details; they are not a second palette or a requirement to mint a token for every literal color in the CSS.

**The Status Is Written Rule.** Pair readiness and test colors with explicit status text; color alone does not establish what happened.

## Typography

One system sans serif carries the interface. This is an application surface, so the familiar platform face is part of its task-focused character. Monospace is reserved for addresses, fingerprints, and code.

### Hierarchy

- **Display:** the game hero's responsive heading. Its desktop clamp gives a single game's identity more room; the observed compact and phone overrides reduce it to keep cover, title, progress, and actions together.
- **Feature:** the continue-playing title. Narrow phones reduce it to the compact feature size (28px).
- **Headline:** the main page heading, with a compact line height and modest negative tracking. Mobile headings reduce to the observed smaller sizes.
- **Section:** panel and feature headings.
- **Title:** subsection headings and substantial row labels.
- **Body:** ordinary prose, with paragraphs capped at a readable measure (72ch).
- **Label / Field:** buttons and form content. Creator form labels and editable values use the regular control scale (14px).
- **Metadata:** secondary counts, status, and timestamps. Some narrow-screen metadata reduces below the desktop role.
- **Studio headline:** the creator page's slightly smaller headline treatment.

Achievement titles and command results use the main sans serif with medium emphasis. Points, progress counts, and repair totals use tabular numerals where they are compared. Game-file example fingerprints use the smaller code treatment (12px), with wrapping for long identifiers.

**The Actual Data Rule.** Use monospace for addresses, fingerprints, and code. Use the main sans serif for interface labels.

## Layout

The desktop shell has a fixed-width navigation column (224px), a utility bar (72px), and a flexible main region capped at a generous maximum width (1800px). Default main padding is spacious around dense content (30px 34px 44px). Closely related controls use small gaps; major regions use the larger steps in the extracted spacing scale.

The library places a continue-playing feature beside pinned or suggested goals, then a compact repair invitation above filters and the artwork grid. At standard desktop width, the feature row uses a flexible ratio with a minimum goal column (300px) and a small gap (20px). The default game grid has four columns; it expands to five at the wide breakpoint (1600px) and reduces through three to two on smaller screens. Covers remain contained within their allocated surface. The background gameplay scene may crop under a directional overlay.

The shell narrows at the implemented desktop breakpoints (1200px and 980px). At the mobile-shell breakpoint (760px), navigation becomes a slide-in drawer (232px) and the utility bar compresses. At narrow mobile width (480px), the continue feature contracts, goals become a collapsed disclosure with a visible summary, and the repair strip retains its count and review action. System and sort selects occupy two equal columns; the grid/list/focus controls have their own visible row below. Reduced page padding and the two-column game grid bring the collection within reach. Dense comparison tables retain horizontal scrolling.

The full game page has a cover-and-title hero, then Overview, Achievements, and Files & setup tabs. Overview and file content sit beside a launch/configuration panel (280px, reducing to 250px at 1200px). Those regions stack at 980px. Readiness moves from four checks across to two columns at 1200px. At the game mobile breakpoint (600px), the hero becomes a compact cover/title grid with progress and actions spanning below; achievement controls wrap, and row descriptions keep their reading width.

The repair workspace is capped at its observed maximum width (1370px). Selection and review use a flexible main region plus a sticky summary (270px, reducing to 245px at 1200px); the summary flows below at 980px. The four workflow stages retain their order on phones. At 600px, review rows use a compact check/cover/title header followed by a full-width operation, supporting text, ordered plan, and verification selector. Running-job steps use a two-column mobile grid, while receipt actions wrap.

The offline workspace shares the repair workspace's width cap. A flat connection panel groups device choice, companion state, and start/stop action above a separate reachability row. Preparation and local uploads sit side by side with a thin divider and a generous gap (32px); the upload column has a minimum width (280px). At 980px the regions stack. When pending awards exist on narrow screens, Local unlocks moves before the game-preparation list so reconnection and recovery stay prominent. At 600px the connection panel stacks and game rows use a compact cover/copy grid with their action below the text. Support details, unavailable games, response history, and recovery scenarios use ordinary disclosures.

Focus view removes the sidebar and introductory library regions and caps the main surface at its dedicated maximum width (1508px). It uses larger cards in four, three, two, then one column at the existing desktop and mobile breakpoints. The exit stays visible in the utility bar, and a focused card receives a gold border. The command palette is a bounded overlay (680px maximum width) with its own scrolling results region; at 600px it uses the viewport with a small outer margin (10px).

Creator Studio has a list, editor, and test panel. At its intermediate breakpoint (1250px), the test panel moves below the editor while the list stays beside it. At its mobile breakpoint (780px), the list scrolls horizontally, the main regions stack, and condition rows become labeled two-column forms. Its final narrow adjustment is at 390px. These studio breakpoints are intentionally recorded separately from the shell's existing values.

## Elevation & Depth

The workspace uses tonal layering and thin borders at rest. Panels, game regions, repair plans, offline lists, and editor columns do not carry floating shadows. The continue feature and illustrated game hero place directional dark overlays over their artwork to preserve text contrast. Task dialogs and transient notifications use shadows. The command palette is an intentional flat overlay: its border, selected result, and stronger backdrop establish separation without a shadow.

### Shadow Vocabulary

- **Dialog elevation:** the shadow defined by the shared `--shadow` custom property; its exact value is recorded in the sidecar.
- **Toast elevation:** the smaller transient shadow recorded in the sidecar.
- **Command palette:** no shadow; the dark backdrop separates the search workflow from the underlying workspace.

**The Flat Workspace Rule.** Use tonal surfaces and borders for resting content. Reserve substantial shadows for dialogs and transient notifications.

## Shapes

Controls have gently rounded corners, with smaller radii for labels, favorites, and keyboard hints; moderate radii for buttons and inputs; and broader corners for panels, game heroes, and dialogs. The frontmatter records the actual distinct steps, including the main input radius and the creator's control radius. Circles are reserved for avatars, state dots, and compact readiness or job-step markers.

Borders are thin and neutral. Active navigation and selected achievements use a matching state surface and restrained outline. Cropping contains cover images and panel contents; it does not introduce decorative silhouette masks.

## Components

### Buttons

Primary buttons use gold with dark action text. Secondary buttons use a raised charcoal surface, ghost buttons remain transparent with a neutral border, and destructive controls use the attention color. The regular desktop control is compact (minimum height 39px); the creator's primary controls are slightly taller. Hover changes the relevant surface color. Keyboard focus has a gold outline (2px) with an offset (4px in the shell, 3px in the studio). Disabled buttons visibly reduce opacity and use a disabled cursor.

Game launch actions use the taller game control (minimum height 42px). Favorite, play-list, and pin controls express their saved state with gold, a state border, and `aria-pressed`; their labels explain how to remove the selection. The narrow-screen goals disclosure uses a full-width text button, a count or goal summary, and a chevron that turns when expanded.

### Status labels and platform tags

Readiness labels combine words and a compact icon without a heavy enclosing pill. Ready uses green; alternate-version and patch states use gold; setup and unknown states use blue. Platform tags are small labels on game art with a dark translucent background. Counts remain adjacent to the control or category they describe.

### Panels and game cards

Resting panels use the standard surface, neutral border, and surface radius. Game cards separate contained artwork from title, platform, progress, and the next action. A small favorite control stays on the artwork; title space allows two lines. Their hover response is a short border/movement transition; reduced-motion preferences remove that motion. The continue-playing feature is wider and gives the active game extra hierarchy without imposing that layout on every route. Focus-view cards retain these parts at a larger scale with a more prominent gold action.

### Inputs and fields

Fields have visible labels, dark fills, clear borders, and a gold caret. Main fields use the input radius; studio fields use the control radius. Focus remains visible, placeholders use a lighter neutral, and local validation explains the problem and recovery. On mobile, the creator replaces the compact condition header row with labels beside their corresponding controls.

### Navigation and tabs

Desktop navigation is vertical and remains visible while working. The selected destination uses a dim gold fill, gold text, and a restrained outline. Tabs use text and a selected underline rather than large button surfaces. On mobile the navigation becomes an explicit drawer. The active destination and current tab retain their textual identity.

Game tabs retain their labels in a horizontally scrollable row. Library filter tabs also scroll when needed; adjacent view controls stay independently visible on narrow phones. The game workspace keeps Library as the parent destination. Focus view hides the sidebar only while the collection is the active page.

### Game readiness and achievement goals

The game hero combines a contained cover, title, written readiness status, mode-specific sample progress, and one next action. The overview gives identity, file match, emulator, and runtime mode distinct step markers; an unlaunched session reads **Awaiting launch**. The launch profile remains a separate flat panel.

Achievement rows use a compact emblem, title, description, written locked/unlocked state, points, and a pin control. Earned emblems use a dim gold surface; missable labels use the same warm family. Hidden examples replace their title and description until spoilers are revealed, with unavailable pin controls visibly disabled. Library goals reuse small covers, concise titles, and aligned point values. On narrow phones, the goal summary remains visible while its rows expand on demand.

### Repair plan, jobs, and receipt

Selection and review are bordered lists with game identity, the proposed operation, and its scope. The warm plan summary keeps the selection count, requested mode, preservation notes, and next action together. Verification scenarios are labeled ordinary selects. Active workflow stages use gold; completed stages and checks use green; failures use red with a written explanation.

Running jobs show the step sequence and persistent status beside each game. A narrow green bar reports resolved jobs, with prepared, exception, and pending counts written below; a full bar does not imply that every job succeeded. The green-tinted receipt keeps outcomes, export, and undo understandable without a celebration overlay. Disabled undo explains the conflict or active session that prevents it.

### Offline preparation and local awards

The connection panel uses the standard surface, border, and panel radius. A labeled device select carries a separate experimental, supported, or unverified qualifier; the companion's running state and simulated reachability remain distinct. The Softcore-only note precedes the controls. Preparation rows pair contained covers with game identity, emulator, a written cache state, and one available action. Stale-file and unsupported states explain the prerequisite beside the disabled or recovery action.

Local unlocks occupy their own region with a pending count. Award rows use a compact status icon, game name, sample unlock identity, Softcore label, device, earned time, and a persistent outcome. Pending, accepted, already-recorded, expired-login, and rejected states remain distinguishable in words. Accepted history is separate from work still awaiting confirmation. A labeled scenario selector supports recovery in the demo; it never appears as a real account login. The game workspace's offline panel reuses these statuses beside its ordinary launch information, keeping the global default and proxy session mode explicit.

### Command palette

The palette uses a gold search icon, a large plain input, a gold focus-within underline, grouped result rows, and a small keyboard footer. Each result has an icon or contained cover, a title, a secondary description, and a kind label where space permits. The active row uses the dedicated warm selection surface and border; its arrow appears without movement. Disabled actions reduce opacity and keep their explanation. Search results scroll within the overlay. An empty result offers a clear-search action, and keyboard hints simplify on phones.

### Creator achievement selection

The active achievement is a blue-toned row with a title, point count, and written test state. The editor and test panel remain distinct neighboring regions. A test result uses a short state heading and explanatory text; it is not an award notification from a live account. The horizontal mobile selector has an explicitly themed scrollbar.

### Progress, dialogs, and feedback

Achievement progress is a narrow gold bar beside a written count. Repair progress uses green and retains the exception count. Offline awards have separate pending counts and written upload outcomes; queue removal alone is not a success treatment. Dialogs group a specific inspection, repair, or explicit Softcore-launch decision with its relevant controls. Toasts acknowledge local actions and do not substitute for persistent job, award, selection, or receipt state. Motion is brief and state-driven: card hover, navigation opening, studio selection, and notification entry. The reduced-motion media query disables these transitions and animations.

## Do's and Don'ts

### Do:

- **Do** retain the charcoal, gold, and blue relationship from the user-pinned RetroAchievements reference.
- **Do** keep status text beside semantic colors and icons.
- **Do** use contained game art where the cover should remain identifiable.
- **Do** preserve a visible gold focus ring, themed caret, and readable selected text.
- **Do** let mobile layouts rearrange the task, including labeled condition fields and horizontally scrollable achievement selection.
- **Do** keep collection filters, view controls, repair actions, and disclosure summaries reachable when mobile regions contract.
- **Do** preserve written per-job outcomes when a batch progress bar reaches completion.
- **Do** distinguish prepared games, locally pending awards, and accepted demo outcomes in separate regions with explicit labels.
- **Do** distinguish simulated actions, local draft persistence, and actual external links in the visible interface.

### Don't:

- **Don't** introduce a different visual identity as a routine extension of this prototype.
- **Don't** replace actual game artwork with decorative interface shapes.
- **Don't** present an unverified hash, requested runtime mode, or local test as confirmed real-world success.
- **Don't** add explanatory eyebrows above headings; headings carry the section identity.
- **Don't** apply dialog shadows to every panel or add ornamental nested containers.
- **Don't** replace the established palette with a new identity for game pages, repair work, or keyboard search.
- **Don't** present a prepared cache, locally saved award, or empty upload queue as confirmed live profile progress.
- **Don't** label prototype JSON as an official RetroAchievements import format or imply that a local draft has been published.
