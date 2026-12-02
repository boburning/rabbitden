# Session companion integration contract — iteration 9

Primary-source check: **December 1, 2026**. This is a bounded review of official RetroAchievements and Libretro documentation, plus documentation published by RAOfflineProxy's maintainer. It is not a compatibility certification or a test of native emulators.

## Purpose and current boundary

The Session companion lives under **Emulators → Session companion**, with Session, Connection and Activity views. It makes the difference between a requested launch, a connected companion, an initialized achievement session and a confirmed award visible and reviewable.

The current Site is a **browser-local demonstration**. Pairing is simulated. Its profiles and recovery controls exercise local state and illustrative observations; they do not authenticate an account, open a native socket, launch or control an emulator, install an adapter, inspect device processes, create a native overlay or submit achievements. A receipt or diagnostic export records the demonstration, not a live device check.

Everything below described as a **proposed contract** is a design for future native adapters. It is not an existing RetroAchievements bridge protocol. Real support would need a specific adapter, emulator/build/platform validation and an observed response for every claimed capability.

## Four profiles, four evidence boundaries

| Prototype profile | Basis for the demonstration | Boundary for a future adapter |
| --- | --- | --- |
| `reference` | Illustrative runtime observations patterned on the documented `rcheevos` client callbacks and queries. | Requires an integration inside, or explicitly supplied by, the emulator. This profile is not a shipped native adapter or a compatibility promise. |
| `retroarch` | The limited status surface documented by RetroArch's Network Control Interface (NCI). | NCI can report emulation state and version. Its documented status response does not establish RA account, RA hash, mode, initialization or award outcomes. |
| `android-proxy` | The aggregate service and queue status documented by RAOfflineProxy's Android ContentProvider. | Describes the proxy's condition. The documented payload does not identify the emulator's active RA game, account or mode, or provide individual award confirmations. |
| `manual` | Setup guidance, personal checks and a browser companion view. | A user's acknowledgement remains a manual report. It cannot become a runtime-confirmed observation. |

RetroArch NCI exposes `VERSION` and `GET_STATUS`; the latter returns playing/paused/contentless state and, when applicable, a system identifier, content basename and CRC32. Its `SHOW_MSG` command displays an OSD message. These features do not constitute a general achievement-session or custom-overlay API. Inference for this design: a successful NCI response can confirm its reported emulation state, while the missing RA fields remain unknown. [Libretro NCI documentation](https://docs.libretro.com/development/retroarch/network-control-interface/)

`rcheevos` is a library integrated into an emulator, not a universal external companion service. Its host supplies memory access, HTTP transport and UI. The runtime is portable; its authoring toolkit is Windows-only. [Runtime integration guide](https://github.com/RetroAchievements/rcheevos/wiki/rc_client-integration)

## Observations that a capable runtime adapter could expose

| Observation | Official basis | Required interpretation |
| --- | --- | --- |
| Initialization | `rc_client_get_load_game_state` distinguishes identifying a game, waiting for login, fetching game data, starting a session, done and aborted. | A process launch and a successful RA initialization are different events. Report only the stage actually observed. |
| Account and login result | Login callbacks distinguish success, invalid credentials, expired token, access denied, invalid/incomplete responses and server failure. | Show an expired-login diagnosis only for an explicit corresponding response. An unknown connection failure is not evidence of an expired token. |
| Loaded game | `rc_client_get_game_info` exposes game ID, console ID, title and resolved hash; an unidentified load can leave a dummy record. | A non-null record alone is insufficient. Compare a valid runtime identity with the intended launch; a filename or selected Hub card is not an RA identity. |
| Set/subset | Subset information is separately available from the active game. | Keep the selected plan and the observed set distinct. Missing subset evidence remains unknown. |
| Mode | `rc_client_get_hardcore_enabled` reports the runtime's current Hardcore flag. | A preference in a launch plan is not current mode evidence, and an observed runtime flag is not proof that a particular server award was accepted in that mode. |

Sources: [load-state API](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_load_game_state), [login results](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_begin_login_with_password), [logged-in user information](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_user_info), [game information](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_game_info), [subset information](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_subset_info), [Hardcore query](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_hardcore_enabled).

### Mode, pause and resume

Official Hardcore compliance rules require emulator quick-resume to use Casual, prohibit loading save states in Hardcore, and require a full game reset when switching from Casual to Hardcore. A switch from Hardcore to Casual is allowed during a session. [Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)

The proposed contract distinguishes ordinary pause, operating-system sleep/wake, emulator quick-resume and a fresh launch. A wake or reconnect invalidates confidence in old observations until the adapter supplies fresh evidence. It does not, by itself, prove that quick-resume happened or that a mode change occurred. A quick-resume observation must not silently restore the previous Hardcore label.

### Connection and award outcomes

The documented runtime event `RC_CLIENT_EVENT_DISCONNECTED` means a user-state update failed non-fatally and was queued for retry. `RC_CLIENT_EVENT_RECONNECTED` means pending user-state updates completed. These events describe synchronization; they are not a general internet probe or a companion heartbeat. An achievement-triggered event is also distinct from a separately evidenced server outcome. The leaderboard scoreboard event specifically represents a successful submission with returned ranking information. [Runtime event semantics](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_set_event_handler)

The proposed model therefore keeps **companion connection**, **runtime/session state** and **RA synchronization** independent. Where an adapter supplies sufficient correlation, an award can move through observed locally, pending confirmation, confirmed or rejected. Without that evidence, the result remains unknown. A generic reconnect must not turn every unresolved item into a confirmed award.

## RAOfflineProxy-specific contract

RAOfflineProxy supports Casual achievements. During offline play it can return local success to the emulator while retaining the award in its own queue for later upload. The UI must distinguish that local acknowledgement from RA confirmation. Its documented recovery includes uncached games, authentication failures, upload failures and integrity-chain failures. [Pending awards](https://raofflineproxy.com/pending-awards.html), [troubleshooting](https://raofflineproxy.com/troubleshooting.html)

Its Android ContentProvider documents running/intended state, RA reachability, host, cache queue and aggregate pending-award count/state/error. Reading status requires no control permission; start/stop require a user-granted permission. A successful start result acknowledges the request before `running` confirms that the service accepts connections. Changes can be observed, with background notifications potentially delayed by about ten seconds. The proposed adapter must respect the API version and represent unsupported fields as unknown. Aggregate queue status does not identify individual accepted awards. [Android Automation API](https://raofflineproxy.com/automation-api.html)

This is an existing proxy-specific Android API. It is not the proposed Hub protocol, and its capabilities must not be assigned to the Linux or Windows profiles without separate evidence.

## Platform distinctions

| Platform or integration | Established distinction | Proposed Hub treatment |
| --- | --- | --- |
| Windows | RAIntegration is a Windows DLL/toolkit with emulator-specific setup. Ordinary RA play does not require every emulator to expose that toolkit. | Distinguish player runtime support, developer tooling and companion observation capabilities. |
| Linux | The portable runtime can be integrated here. RAOfflineProxy lists particular handheld distributions; standalone PPSSPP support differs between them. | Require a named emulator/build/distribution profile; do not claim generic Linux proxy compatibility. |
| macOS | Portable runtime integration is possible; the Windows toolkit does not apply. Libretro documents NCI usage on macOS. RAOfflineProxy's reviewed platform table does not list macOS. | Keep a proxy adapter unavailable unless separately verified; use limited or manual observations where appropriate. |
| Android | RAOfflineProxy lists supported emulator integrations and provides the Android-only service API above. | Treat native provider access as future adapter work; browser-local state is not Android integration. |
| Standalone emulators | Official RA support is documented per emulator/system and includes known limitations. Support for RA does not establish a common external companion interface. | Negotiate capabilities per integration, including launch, runtime observation, diagnostics and overlay separately. |
| RAOfflineProxy on Windows | The maintainer labels Windows experimental and PPSSPP detected but untested. | Preserve those qualifications; do not promote discovery or experimental support to verified compatibility. |

Sources: [official emulator support](https://docs.retroachievements.org/general/emulator-support-and-issues.html), [RAIntegration setup](https://docs.retroachievements.org/developer-docs/emulator-setup-for-developers.html), [runtime integration guide](https://github.com/RetroAchievements/rcheevos/wiki/rc_client-integration), [RAOfflineProxy platform matrix](https://raofflineproxy.com/platforms.html), [Windows proxy setup](https://raofflineproxy.com/windows.html).

## Proposed snapshot and recovery model

These are Hub design rules, not upstream protocol guarantees:

- Bind each snapshot to an adapter/profile, connection epoch, ordered sequence, session identity and observation time. Accept only observations belonging to the current connection and session. Reject stale, replayed, out-of-order or mismatched evidence.
- Distinguish the timestamp of the source observation from when the UI received it. Do not make restored browser state appear freshly observed after reload.
- Expire confidence after a stale interval, disconnect, wake or reload. A saved record remains useful history; current tracking needs fresh evidence from a capable adapter.
- Latch conditions that require a new session or restart. A cosmetic reconnect, another local acknowledgement or a fresh timestamp must not clear a game/account mismatch or a required restart.
- Keep requested mode, reported mode and award outcome separate. Never upgrade Casual history or unresolved outcomes through a reconnect.
- Advertise capabilities explicitly. Missing, unsupported, unreported and stale are different states. A limited profile cannot acquire extra capabilities because a sample payload contains extra fields.
- Export diagnostics through a deliberate allowlist of bounded metadata and error categories. Exclude passwords, tokens, pairing secrets, raw configuration, arbitrary payloads and local file paths. A diagnostic export must identify its demo provenance.

| Recovery scenario | User-facing state and next step | Evidence required to clear it |
| --- | --- | --- |
| Launch requested; RA initialization incomplete | Show the last reported initialization stage. Keep the launch receipt and offer another observation check. | A current successful initialization observation, not a launch acknowledgement. |
| Emulator responds through a limited profile | Explain which state can be observed and which RA fields remain unavailable. | A capable adapter; manual acknowledgement does not supply runtime evidence. |
| Explicit expired login | Direct the user to sign in again in the application that owns the login. Retain the plan and unresolved outcomes. | A fresh successful login/session observation. |
| Game, set or account differs | Show intended and reported identity. Stop attaching new observations to the previous plan. | A reviewed matching session or an explicit new-session decision. |
| Wake, reload or companion link loss | Show last observation time and mark current state unknown. | Fresh, ordered evidence for the current epoch and session. |
| Quick-resume reports Casual | Explain the current mode; offer a deliberate fresh Hardcore session path. | A new/reset session with current mode evidence. |
| Runtime update queued | Show that synchronization is pending. Do not infer logout. | A correlated terminal outcome or appropriately scoped runtime synchronization evidence. |
| Proxy acknowledges an offline unlock | Show that the proxy queued it; keep RA confirmation separate. | A later authoritative outcome with sufficient correlation. |
| Proxy start requested but not running | Show starting, then a reported failure if one occurs. | The provider reports that the proxy accepts connections. |
| Proxy queue blocked | Show the reported authentication, integrity, refresh or upload category and route into the proxy's own recovery UI. | A fresh provider state; do not treat queue disappearance alone as per-award acceptance. |
| Native overlay unavailable | Provide the browser companion view and explain the profile's capability. | A separately implemented and verified native overlay integration. |

## Native implementation gate

A future native adapter should be considered usable only after its advertised capabilities are exercised on its named emulator/build/platform, source observations are correlated to the correct session, reconnect and stale-evidence behavior are verified, and sensitive values are excluded from exports. Launch/control commands, account handling, runtime observation, proxy integration and overlay rendering are separate deliverables. The current prototype demonstrates their intended presentation and recovery rules; it does not complete those native integrations.
