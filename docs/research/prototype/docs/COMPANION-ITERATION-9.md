# Session companion — iteration 9

Prepared source, documented December 1, 2026. The fresh [independent finish review](../.impeccable/review/audit-v9/finish-review.md) returned **ship**, with no material fixes after opening all nine final captures. This report records the implemented browser experience and supplied evidence. Site publication remains a separate operation.

## What this iteration delivers

Session companion makes a launch request, a connection and a current achievement-session observation separately inspectable. It extends **Emulators** in the existing launcher and keeps a player's personal next step beside session checks. A successful demo connection alone cannot establish that a game is active, its achievements initialized or an award confirmed.

The implementation is a functional browser-local demonstration: pairing state, explicit observation checks, recovery, history and JSON download work. Runtime data is illustrative. There is no actual emulator connection or control, credential entry, native socket, automatic heartbeat, OS credential store, native overlay or RetroAchievements award submission. The [integration contract](COMPANION-INTEGRATION-9.md) describes the primary sources and proposed native adapter requirements; it does not claim that a universal companion protocol already exists.

| View | Exact route | Delivered task |
| --- | --- | --- |
| Session | `#emulators/companion/session` | Compare requested mode with current observations, follow recovery, inspect synchronization and keep the existing personal plan in view |
| Connection | `#emulators/companion/connection` | Choose an example device/profile, review its capabilities and explicitly confirm or remove a demo connection |
| Activity & diagnostics | `#emulators/companion/activity` | Review retained events, acknowledge warnings and preview/download the allowlisted diagnostic record |

`#emulators` continues to open emulator setups. The workspace selector connects both areas, and the command palette offers exact entries for the three companion views. Home adds a compact companion entry after a pairing or recorded activity exists. Refresh and browser Back restore the destination without making saved observations current.

## Connection review and profile limits

The example device options are **Windows PC**, **Linux / Steam Deck**, **Mac** and **Android handheld**. They are labels for capability exploration, not detected hardware or native support certifications. These profiles are separate from the existing Offline play workspace's device profiles and lifecycle.

| Profile | Device choices in this demo | Available sample observations | Explicit boundary |
| --- | --- | --- | --- |
| Proposed Hub adapter (`reference`) | All four | Emulator activity, content, RA identity/account/mode/initialization/sets, sample outcomes, proxy, reachability and aggregate queue | Proposed future adapter contract with illustrative data; no native adapter is installed |
| RetroArch command interface (`retroarch`) | All four | Emulator activity and content basename | A content name or CRC32 does not establish RA identity. Account, mode, initialization, sets and awards stay unknown |
| RAOfflineProxy Android status (`android-proxy`) | Android only | Proxy running state, RA reachability and aggregate pending queue | No active RA game, account, mode, initialization or individual award confirmation is supplied |
| Emulator handoff (`manual`) | All four | None | Review status in the emulator; a manual acknowledgement is not runtime evidence |

The model discards fields outside the chosen profile's capability set even if a sample payload supplies them. The limited profiles cannot become achievement-tracking-ready, and the manual profile has no observation action. Android proxy status is device-gated in the UI. In this implementation, an active Hub demo session is still required to capture a snapshot, including an Android proxy snapshot; connecting without one produces an honest no-active-session state.

**Preview demo connection** creates a deterministic `DEMO-####` code bound to the selected profile, device and connection epoch. It expires after ten minutes. **Confirm demo connection** consumes the pending request; a wrong, expired, cancelled, restored or reused request cannot create another connection. The confirmation button supplies the displayed code within this page. This is a reviewable demonstration of the flow, not an authentication or security implementation involving another device.

Profile and device controls are disabled while pairing or paired, including a disconnected but retained pairing. **Cancel** clears a pending request; **Remove demo connection** is the visible path to select another profile. Removal preserves activity, pending award records and any session restart requirement. Reload cancels unfinished pairing, restores a previous pairing as disconnected, advances the connection epoch and marks its saved snapshot stale.

## Requested intent and observed session state

Start a game through the existing launch review, then choose **Check current session**. The game header retains the requested launch mode. The observation list separately shows identity, account, observed mode, initialization and loaded sets, with connection and synchronization details available below. Requested Hardcore never supplies a missing observed mode, and a running emulator never supplies missing RA initialization.

A current, linked snapshot can report tracking ready only when it has a matching RA identity, a confirmed account, a known observed mode, initialized achievement tracking and a positive loaded-set count. Unknown, unsupported, stale and attention states retain their own explanations. A correctly requested and observed Casual session is valid; the design does not treat Casual itself as an error.

Snapshots are bound to profile, connection epoch, increasing sequence and session identity. The session identity combines the game and its launch instance, so two runs of the same game are distinct. An explicit observation envelope must supply the binding fields together. Late epochs, duplicate or out-of-order sequences and mismatched session evidence are rejected without replacing the current snapshot. Unexpected fields cannot expand capability.

**Freshness is explicit in this browser demo.** Reload, connection transitions, changed context, OS wake and the missed-update scenario invalidate confidence. There is no elapsed-time stale timer or automatic heartbeat. Checking reads the current local demonstration state and gives it an observation time. A future native adapter still needs an automatic stale interval and separate source-observation/receipt timestamps as described in the integration contract; those proposals are not completed native work here.

### Recovery that preserves the cause

| Situation | Current behavior | What can restore confidence |
| --- | --- | --- |
| Paired without an active game | Show the connection, explain that no session is active and offer existing launch reviews | An active demo session followed by a check |
| OS sleep / wake or missed update | Retain the old snapshot as history, advance the epoch and show current observations as unknown; preserve requested mode and the personal plan | An explicit current-session check; wake alone does not establish a downgrade |
| Disconnect, reconnect or reload | Separate channel state from observation state; reconnect does not revive the old snapshot | Reconnect when needed, then check again |
| Expired login | Retain sign-in recovery as a session condition | **Simulate sign-in completed**, then a new check; no credential is entered or account contacted |
| Quick-resume in Casual | Change the modeled runtime's confirmed mode to Casual and retain a restart requirement | A reviewed fresh session/full restart, then a current observation |
| Different game loaded | Record mismatched identity, invalidate runtime initialization and retain a restart requirement | Review a new matching session; ordinary initialization retry cannot bypass the condition |
| Initialization incomplete | Show the reported incomplete state without inferring an account or mode change | A later explicit check with initialized local demo state |
| RA service unreachable | Show reachability separately from companion connection and award status | A later explicit check; restored reachability alone does not confirm an award |
| Unsupported profile field | Show Unknown with the profile's limitation | A separately capable adapter; extra payload fields or manual acknowledgement cannot supply evidence |

The quick-resume, changed-game and expired-login scenarios update local runtime flags as well as companion state. Required recovery therefore cannot be bypassed by simply removing the companion. A restart requirement remains attached to the same session through checks, reconnects, re-pairing and activity acknowledgement. A new reviewed session identity can clear its session-bound conditions when observed. A reviewed full Hardcore restart does not upgrade earlier Casual history, change save provenance or accept unresolved awards.

The proposed reference profile gates new sample-award recording only when it has linked to the current session and that check requires recovery; limited profiles do not take over the independent runtime demonstration. Existing pending outcomes remain with their current owners. A different-game scenario also prevents ending that run from recording a misleading save checkpoint for the planned game. The companion itself does not issue or confirm progress.

## Personal continuity, focus and activity

The Session view reads the existing Play plan's objective, personal status, next-step note, focused-goal count and personal-step count. It links back through **Open play plan** or **Make a play plan**, rather than creating a second editor. Its identity and spoiler rules remain in force. Wake, reconnection, stale evidence and recovery do not rewrite the saved plan, checklist or journal.

**Focus companion** keeps the Session content while hiding the emulator workspace selector, companion-view tabs and scenario controls. **Show full workspace** restores them. Navigating to another companion view resets focus. The mode changes the browser page only; it does not place a window above a game, create a native overlay or connect a controller.

Activity retains event time and the session/connection context of the demonstration. **Acknowledge** marks a warning as reviewed and adds an Activity reviewed event. It does not remove the original event, restore freshness, repair the connection, clear a restart/sign-in condition or resolve an award. Removing the connection also retains that history.

Companion state is stored locally under `ra-hub-companion-v1`, including selected profile/device, pairing state, the last sample observation, recovery requirements and activity. Focus and diagnostic-preview visibility are transient. Browser storage is scoped to origin/browser; this is not account or device synchronization. The launcher reset includes the companion state while continuing to preserve Creator Studio drafts.

## Reviewable diagnostics export

**Preview diagnostics** shows the structure downloaded by **Download diagnostics JSON** as `ra-hub-companion-diagnostics.json`. The export schema is `ra-hub-companion-diagnostics/v1` and explicitly states `source: "simulation"`. The browser verification exercised an actual download; its retained example is [diagnostics.json](../.impeccable/review/audit-v9/diagnostics.json).

| Included by explicit allowlist | Excluded |
| --- | --- |
| Profile ID, device class and capability Booleans | Account names, game titles/IDs, RA IDs, session keys and set identities |
| Connection class, epoch/sequence, stale reason and pairing-pending Boolean | Pairing codes, passwords, tokens and arbitrary payload properties |
| Session presence/linkage/freshness, requested/current observed mode, Boolean checks and loaded-set count | Content basename, local file paths, raw configuration and raw emulator logs |
| Reachability, proxy state, aggregate pending count and accepted **sample** count | Journal entries, next-step notes and free-form activity text |
| Restart/sign-in requirements and enumerated reasons | Any implied authorization or transferred native setup |
| Timeline index, event class/time/level, epoch/sequence, session-bound Boolean and reviewed state | Original internal session identifiers |

Stale observations export current observation-dependent values as `null`, while requested mode and applicable recovery metadata remain. The allowlist is constructed rather than spreading arbitrary session or log objects into JSON. The result is useful for examining the demonstration's state and sequence without exporting its personal or sensitive strings. It is not a raw native log, account backup, official support submission or transferable pairing. Download sends nothing.

## Native contract and preserved workflows

The [primary-source integration note](COMPANION-INTEGRATION-9.md) was checked December 1, 2026 against official RetroAchievements/Libretro documentation and RAOfflineProxy maintainer documentation. It distinguishes rcheevos runtime integration, RetroArch NCI, Android proxy status and manual handoff, and explains their platform-specific limits. This is a bounded source check, not a new exhaustive review of the documentation corpus, a certification of emulator compatibility or a native hardware test.

Actual implementation still requires a named emulator/build/platform adapter, secure authorization and transport, source-observation correlation, freshness/reconnect handling and verification of every advertised capability. Launch/control commands, runtime observations, proxy integration, credentials and overlay rendering remain separate deliverables. The browser's operating-system labels do not grant those capabilities.

Existing Library/shelf controls, Discover, six game tabs, progress, direct-session and offline outcomes, repairs, save/practice/handoff planning, Creator Studio and Documentation remain available. Launch, runtime, Play plan, Offline play and synchronization owners continue to own their underlying state; the companion reads them and adds scoped recovery gates. No new visual system or artwork is introduced.

| Implementation | Responsibility in this iteration |
| --- | --- |
| `dist/companion-core.js` | Pure capability-limited state, pairing, snapshot acceptance, assessment, recovery and diagnostic allowlist |
| `dist/companion.js`, `dist/companion.css` | Connection/session/activity views, browser persistence, plan summary, focus mode, visible scenarios and download |
| `dist/app.js`, `dist/navigation.js`, `dist/commands.js`, `dist/home.js`, `dist/index.html` | Existing-shell integration, exact destinations, Home entry, commands and script/style wiring |
| `dist/runtime.js` | Existing-session recovery flags, award gate, new restart identity and changed-game save protection |
| `tests/companion-core.test.cjs`, `tests/launcher-lifecycle.test.cjs`, `tests/navigation.test.cjs` | Model, integrated runtime/persistence boundaries and route behavior |

## Verification and finish

The supplied [verification record](../.impeccable/review/audit-v9/verification.md) and [test log](../.impeccable/review/audit-v9/tests.log) record:

- **217 passing top-level Node test entries**, zero failures. Bundled assertions are not counted again. The companion core has 18 focused cases; the launcher lifecycle entry contains six new companion integration cases.
- **25 browser JavaScript modules** passed syntax checks; **46 local script, stylesheet and asset references** in `dist/index.html` resolve; `git diff --check` passed.
- One detector run across the entry point and new companion files produced **seven advisories, zero primary findings**. Four incumbent colors, an incumbent radius and border/shadow combination account for six; the 24px demo pairing code accounts for one. The detector was not rerun.
- Visible-UI checks exercised connection/capability review, launch/observation, sleep/wake, expired-login recovery, Casual quick-resume and reviewed restart, focus mode, limited profiles, responsive interaction and an actual diagnostic download.
- All **nine final captures** were opened and inspected by root and the independent finish reviewer: six desktop full-page images and three 390 × 844 responsive-iframe images. The app content width is 375px after the scrollbar. The mobile recovery capture intentionally shows the lower scrolled observation/plan region. The [capture manifest](../.impeccable/review/audit-v9/screenshots.json) records `physical_device_tested: false`.

The fresh [finish review](../.impeccable/review/audit-v9/finish-review.md) judged the seven advisories nonmaterial and returned **ship**, with no material fixes. No second detector, corrective source batch or separate fix-list verdict was needed after that review. Initial scroll-anchored capture artifacts were replaced before handoff; the final images listed in the manifest are the review evidence. The diagnostic success toast is transient feedback after the download.

These checks establish bounded browser behavior and rendered presentation. Motion cannot be assessed from still captures; a comprehensive console/accessibility audit, physical-device testing, native transport, live services and actual awards were not established. The [documentation record](../.impeccable/review/audit-v9/documentation.md) identifies this pass's files and preserved contract.

## Preserved design authority

This is an ordinary Operate extension of incumbent seed `dda2a989`. It reuses charcoal surfaces, warm reading text, gold actions/focus, blue links, written status, contained existing game art and flat responsive task regions. No new shipping raster, concept competition or design-system regeneration was required.

| Protected file | Unchanged SHA-256 |
| --- | --- |
| `DESIGN.md` | `6f680093022bfd7f301e4104949d5eb06af94cf9a7e9ec34a1033f851b22d387` |
| `.impeccable/design.json` | `418a1b1526cd243cd9a07ade8f86f34cfef16bbadf79ab2dc58834c50be8683e` |
| `dist/assets/asset-sources.json` | `fb99aab573a093f0d3bb93c958da2e118873b15c934e2786dbc61b7f842fd8c3` |

The existing advisory values and the one-off 24px pairing code are recorded as observations, not new system rules. The incumbent Status Is Written, Actual Data and Flat Workspace rules remain the design authority. The earlier iteration reports and finish decisions retain their historical scopes; iteration 9 supersedes only the current feature/evidence summary.
