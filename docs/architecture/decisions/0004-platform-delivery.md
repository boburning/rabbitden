# ADR 0004: Platform delivery and Android boundaries

- Date: 2026-12-02
- Status: Implementation baseline; per-platform qualification pending
- Related decisions: D03, D04, D23, A04, A08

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

The owner approved the following identity and isolation contract on **2026-12-02**, recorded as D23 and in [issue #39](https://github.com/boburning/rabbitden/issues/39):

| Channel | Approved application identity           |
| ------- | --------------------------------------- |
| Stable  | `io.github.boburning.rabbitden`         |
| Preview | `io.github.boburning.rabbitden.preview` |

Stable and preview use distinct data, configuration, and cache locations. Preview must not silently open, migrate, or overwrite the stable store. Transfer between channels is a deliberate reviewed export/import or migration with defined schema directions, destination backup, and recovery behavior. Preserve shared core ownership and desktop/CLI parity; implement channel-aware storage rather than relying on a package identifier to choose paths indirectly.

The pre-release workspace supports forward migration of a recognized live schema and exact-schema restoration of a local backup. Save a backup with the outgoing build before testing an update. Use that same build to recover the saved backup into a separate workspace. Portable folder transfer follows its own file format and requires destination access. [Workspace update and recovery directions](../../DEVELOPMENT.md#workspace-update-and-recovery-directions)

The default Tauri configuration uses the stable identifier. The preview configuration overrides it with the preview identifier. The Rust core selects paths from the operating system and adds the channel identifier and a `data`, `config`, or `cache` directory. RADen defaults to stable and also accepts `--channel preview`. The former `rabbitden` data directory stays in place for explicit adoption.

The native shell rejects an unknown identifier and a linked channel namespace before starting its WebView. The core rejects storage links on default channel paths before it opens SQLite.

Android and release packages still need the matching identities and package qualification. [Issue #10](https://github.com/boburning/rabbitden/issues/10) owns backup, recovery, and explicit transfer. [Issue #36](https://github.com/boburning/rabbitden/issues/36) owns install and update qualification.

The verified publishing account is `boburning`. Signing-key custody/backup, release credentials, update ownership, and each platform's available no-added-cost distribution route still require concrete qualification. Keys stay outside the repository and ordinary agent context. No purchase or new service is authorized. These requirements apply before users accumulate durable data in external builds intended to update in place.

### Release candidate and publication boundary

Release automation belongs to [issue #36](https://github.com/boburning/rabbitden/issues/36), with identity/isolation in [#39](https://github.com/boburning/rabbitden/issues/39) and migration/recovery in [#10](https://github.com/boburning/rabbitden/issues/10). Keep bundling and publication disabled until the selected channel has verified identity, storage, upgrade, recovery, and distribution behavior.

For each candidate, bind the source commit, version, channel, application identity, target OS/architecture, toolchain/lockfiles and resulting artifact digests. Build independent targets in parallel without signing or publication credentials. Apply any required signing/notarization in its scoped stage, then qualify the resulting distributable bytes on the named target: install, launch, relevant native behavior, channel isolation, update and recovery, and uninstall behavior for retained user data. A target with missing evidence remains unqualified; it cannot silently inherit another target's pass.

Promote those same qualified bytes and their matching metadata. Do not rebuild from a moving branch during publication, overwrite an existing version, or treat a checksum from an earlier unsigned package as proof for a later signed one. A rebuild or other byte-changing step creates a new candidate and invalidates the affected artifact checks. A preview-to-stable change that alters identity or storage likewise needs its own candidate; channel labels do not override D23's isolation.

Only the publication stage receives the narrowly scoped credentials it needs, after its candidate checks succeed. Serialize updates to the same channel/feed so concurrent runs cannot overwrite its pointer out of order. On failure, retain the prior available release and the failed candidate's diagnostic result; retry only failed stages whose inputs remain unchanged. Do not advertise an incomplete target or publish update metadata before its matching assets are available. Define withdrawal and compatible recovery through the same channel owner before enabling automatic updates.

This is the implementation contract for future package delivery, not a claim that release credentials, signed artifacts, an updater, or a release workflow exist. The current hosted native checks can supply compilation and MockRuntime evidence while that product work proceeds; ordinary PRs remain independent of publication credentials.

## Qualification

Cross-compilation, a successful unit test, a responsive browser capture, and actual device execution are different evidence. Track OS/CPU/WebView/build/adapter combinations explicitly. Linux native compilation and MockRuntime command tests have run using a task-local SDK; actual native-window automation and Windows/macOS/Android native workflows remain incomplete. See [implementation status](../../IMPLEMENTATION-STATUS.md) for checks of the current source, and the [original acceptance audit](../../PLANNING-ADHERENCE.md#original-foundation-acceptance) for what is still required.

Keyboard and touch are baseline. Core controller navigation must cover library browsing, game selection, and launch early; it is not completed by controller glyphs or a keyboard focus check. Dense Studio work prioritizes keyboard/mouse with suitable touch layouts. A separate television presentation can wait.

## Sources

- [Tauri mobile development](https://v2.tauri.app/develop/)
- [Android Storage Access Framework](https://developer.android.com/guide/topics/providers/document-provider)
- [Android background work](https://developer.android.com/develop/background-work/background-tasks)
- [RAOfflineProxy automation API](https://raofflineproxy.com/automation-api.html)
