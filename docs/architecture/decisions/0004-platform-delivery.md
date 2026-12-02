# ADR 0004: Platform delivery and Android boundaries

- Date: 2026-12-02
- Status: Implementation baseline; per-platform qualification pending
- Related decisions: D03, D04, A04, A08

## Decision

Target Windows, Linux, macOS, and Android with common domain models and UI concepts, while keeping native capabilities explicit. Real builds and a native path on all four platforms belong to the early foundation. The current F0 source establishes desktop/CLI contracts; it does not fulfill the complete platform milestone. Android feasibility must be proved while the codebase is small, not postponed to a late port.

On Android, represent selected documents/trees and retained permissions through native storage handles. Use the appropriate Kotlin/native APIs for storage selection, intents, lifecycle, supported service work, and RAOfflineProxy's ContentProvider. An external emulator's private settings are not automatically readable or editable. Background behavior must follow the actual platform/permission constraints. Share the Rust domain logic where practical and prove the FFI/handle boundary with a small native spike before expanding Android features.

That spike must select a real library location, retain/reopen access, read content through the Rust/native identification path, create a prepared output where permitted, hand it to an actual emulator, and recover state after returning. Include the real hashing/database/native preparation dependencies and check 16 KB native-library compatibility. A responsive page or empty Android shell is insufficient. [Android page-size guidance](https://developer.android.com/guide/practices/page-sizes).

On desktop, qualify file access, executable discovery, launch arguments, credential storage, save locations, process observation, and recovery per OS/emulator/build. A distribution matrix records verified, experimental, unavailable, and unverified separately. SteamOS is a specific environment, not automatic proof for every Linux adapter. Native creator tooling can be narrower than portable authoring.

## Distribution and cost

Start with direct desktop artifacts and Android APKs, subject to license and release checks. Initial candidates are a conventional Windows installer, signed/notarized public macOS distribution, and one primary Linux format with AppImage as the candidate. Keep Android install/update actions channel-specific and preserve F-Droid compatibility as a goal; neither Play installation permissions nor store inclusion are assumed.

Do not purchase code-signing certificates, store accounts, domains, runners, or hosting. This later no-spending instruction supersedes the planning discussion's possible future expenses. It does not justify claiming an unsigned artifact is notarized or universally installable. Public distribution waits for its actual requirements. No mandatory RAbbitDen server is part of the architecture.

The [historical release discussion](../../SOURCE-PROVENANCE.md#private-planning-sources) also called for an Android developer-verification plan outside Play. Before choosing a public APK/F-Droid/store route, recheck then-current developer verification, install/update rules, account ownership and intended device/region coverage against primary sources. Record an available no-added-cost route or its actual limitation. This is a requirement to investigate at release time, not a claim about current fees or a permission to spend; direct distribution is not assumed to bypass verification.

### Identity before durable external builds

The current `org.rabbitden.app` identifier is provisional. Settle publisher/account ownership, stable package identifiers, signing-key ownership/backup, stable versus preview data separation, update ownership, and channel-change export/migration before users accumulate data in external builds intended to update in place. Keys stay outside the repository and ordinary agent context. These identity decisions are earlier than the final public-release stage; schema backup/reader-version compatibility must also be defined.

## Qualification

Cross-compilation, a successful unit test, a responsive browser capture, and actual device execution are different evidence. Track OS/CPU/WebView/build/adapter combinations explicitly. Linux native compilation and MockRuntime command tests have run using a task-local SDK; actual native-window automation and Windows/macOS/Android native workflows remain incomplete. See [implementation status](../../IMPLEMENTATION-STATUS.md) for checks of the current source, and the [original acceptance audit](../../PLANNING-ADHERENCE.md#original-foundation-acceptance) for what is still required.

Keyboard and touch are baseline. Core controller navigation must cover library browsing, game selection, and launch early; it is not completed by controller glyphs or a keyboard focus check. Dense Studio work prioritizes keyboard/mouse with suitable touch layouts. A separate television presentation can wait.

## Sources

- [Tauri mobile development](https://v2.tauri.app/develop/)
- [Android Storage Access Framework](https://developer.android.com/guide/topics/providers/document-provider)
- [Android background work](https://developer.android.com/develop/background-work/background-tasks)
- [RAOfflineProxy automation API](https://raofflineproxy.com/automation-api.html)
