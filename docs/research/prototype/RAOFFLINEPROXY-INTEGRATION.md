# RAOfflineProxy integration plan

## Implementation status and evidence

**This change is a browser prototype only. No native RAOfflineProxy integration has been implemented or validated.** The browser UI simulates preparing a game, starting an offline play session, recording a pending unlock, reconnecting, and encountering a blocked sync. Those demonstrations do not install or control RAOfflineProxy, launch an emulator, cache real achievement data, or submit awards to RetroAchievements. A prototype success message describes a simulated result.

The native behavior below was reviewed read-only through the GitHub connector on **2026-12-01**, at commit **`8dbc28fb9092dc519306205e8969caec93296fa2`**, the **v3.2.0-alpha1** release commit dated 2026-11-30. This is a public prerelease. Links in the source register are pinned to that commit; they describe inspected documentation and code, not hardware testing performed for this launcher. [S1]

The sections marked **proposed** are work for a future native adapter. They must not be presented as capabilities already supplied by the web prototype or by an undocumented RAOfflineProxy API.

## Platform scope

| Target | Observed upstream support | Launcher integration decision |
| --- | --- | --- |
| Android | Supported emulator matrix includes RetroArch, Dolphin, PPSSPP, ARMSX1/2, WatermelonDS, SeedlessDS, Flycast, Mupen64Plus AE fork, Joey64, GBA DS, and EmuCoreX, with build-specific qualifications. Native automation is available through an Android ContentProvider. [S2, S4] | Suitable first target when an Android host application can call the provider. Validate the actual emulator build and permissions before enabling native controls. |
| Windows | Experimental portable distribution. The public matrix lists RetroArch, Dolphin, PCSX2, DuckStation, and Flycast as experimental; PPSSPP is detected but explicitly **untested**. The internal Windows README only explicitly reports testing RetroArch and Dolphin. [S2, S3] | Keep an experimental label. Start validation with RetroArch; do not claim parity or tested PPSSPP support. |
| Miyoo with Onion | Onion is a supported RetroArch target. Upstream requires Onion v4.4.0-beta-20260120 or newer, including later compatible forks; v4.3.1-1 is rejected. The platform implementation uses Miyoo paths and device detection. [S5, S6] | A good documented route for a compatible Miyoo/Onion setup, subject to firmware, clock, network, and hardware validation. This is a recommendation from the evidence, not a new certification. |
| Other documented Linux handhelds | KNULLI, muOS, ROCKNIX, spruce, Allium, and dArkOS are named targets. Emulator and installation behavior varies: ROCKNIX supports standalone PPSSPP; KNULLI/muOS standalone PPSSPP lack the required custom-host support. spruce 4.5.0+ manages its built-in integration itself. [S2, S5] | Detect the actual firmware and use its documented lifecycle. Avoid treating all Linux targets as interchangeable. |
| Steam Deck / SteamOS | No Steam Deck or SteamOS target is listed in the inspected support matrix or Linux target guide. Windows “Add to Steam” is documented, but does not establish SteamOS support. [S2, S3, S5] | **Unverified.** Investigate and test separately. Do not label supported solely because a shared Python/Linux implementation exists. |
| Hosted browser UI | The inspected native APIs do not expose a browser dashboard service. [S4, S7, S8] | Demonstration only until a trusted native adapter exists. |

Android setup can be affected by restricted access to emulator configuration folders, including documented Android 15/16 issues and some Android 14 devices. The matrix is therefore insufficient to declare a specific device ready. [S15]

## What upstream actually exposes

### Android

The native endpoint is **`content://com.raofflineproxy.config`**, accessed with Android `ContentResolver.call()`. This is not an HTTP URL. The implemented methods are: [S4]

| Method | Actual behavior | Integration consequence |
| --- | --- | --- |
| `status` | Returns a JSON status string in a Bundle; no control permission is required. | A native host may read status and pass a sanitized snapshot to the launcher. |
| `start` | Uses the companion's emulator patching/start logic. Requires the runtime-granted `com.raofflineproxy.permission.CONTROL_PROXY`. | Handle permission denial and `no_emulator_enabled`, `port_unavailable`, `patch_failed`, and `foreground_service_not_allowed`. |
| `stop` | Stops the proxy and reverts emulator patches; requires the same permission. | Wait for the observed stopped state and verify configuration restoration before a direct-mode launch. |

Status version 3 exposes `running`, `shouldBeRunning`, `online`, `host`, a **game caching queue** (`count`, `state`, `nextWindowAt`), and a separate **pending-award queue** (`count`, `state`, `error`). `running` means accepting connections; `online` means RetroAchievements is reachable. `start` returning `ok` does not by itself prove the listener is running. Changes can be observed through a `ContentObserver`. [S4]

The inspected provider does **not** expose a per-game readiness query, a cache-game command, a detailed award-history query, or a force-sync method. Aggregate counts must not be promoted into those capabilities. Any additional access requires verified native integration work or an upstream extension.

### Linux and the shared Windows implementation

The CLI includes `start-proxy`, `stop-proxy`, `home-status`, `cached-games`, `pending-awards`, `cache-rom`, `cache-roms`, `run-smart-cache`, and other commands. `home-status` emits JSON with cached-game/pending-award counts, service running/PID, autostart, and the saved online state. Other commands have their own output formats; `service-status`, for example, prints a human-readable line. Do not assume every command supports a common JSON schema. [S7]

The default proxy address is `127.0.0.1:8080`, with configuration overrides. The HTTP handler accepts emulator requests and rejects nonloopback clients. No `/health`, `/status`, `/prepare`, or `/sync` dashboard route was found in the inspected HTTP dispatcher. Such paths must not be invented in launcher fetch calls. [S8]

**Proposed adapter:** a small Android host bridge or a local desktop/handheld process should translate these verified native facilities into launcher status and actions. It should own process/configuration operations and return minimal, typed results. It is future implementation, not a shipped SDK or existing upstream REST API.

## Game preparation, identity, and provenance

Offline use requires preparing each game while connected to RetroAchievements. The native proxy can prepare a game after it is launched online through a supported emulator, or through its native ROM scan/add flows. It caches achievement definitions, game metadata, account unlocks, and synthesized session data. Bulk caching uses batches of up to 100 new games per 30-minute window, so “queued for preparation” is different from “ready.” [S9]

The inspected cache keys distinguish ROM-hash-to-game identification, game/account patch data, and account-specific casual unlock/session data. Examples include `gameid:<hash>`, `patch:<gameId>:<user>`, and `unlocks:<gameId>:<user>:0`. A title, filename, cover image, or presence in the launcher's library is insufficient proof that this exact ROM is ready for this account. [S10]

**Proposed readiness record:** attach the native-reported ROM identity and RA game ID to the selected account, device/cache location, emulator configuration, preparation time, source version, and verification time. These are launcher provenance requirements; they are not all existing provider fields. On ROM replacement, account change, cache relocation/removal, or an unknown native snapshot, return to “Needs verification” instead of preserving a speculative green badge.

| Display state | Evidence required in a real integration |
| --- | --- |
| Not prepared | No verified cache for the selected ROM/account on this device. |
| Queued for preparation | Native caching work exists but is incomplete. |
| Preparing | Native work is currently running. |
| Ready for offline casual play | Required game/account data and emulator routing are verified for this device. |
| Needs verification | Identity, account, native version, or cache provenance changed or cannot be read. |
| Preparation blocked | Missing login, ROM not recognized, inaccessible file/config, stopped proxy, or native failure. |

Android's missing game lookup returns `Success:false`, `GameID:0`, and “Game not cached. Launch this game while online first.” Other missing cached responses can return HTTP 503. Surface that limitation; a normal game launch without achievements may remain an explicit choice. [S11]

Cached games do not expire merely because they are offline. Online launches refresh game/unlock data, and the documented background refresh covers recently played games. Show preparation/refresh timestamps rather than inventing a fixed game-cache expiry. [S9]

## Explicit launch mode and configuration restoration

**RAOfflineProxy supports casual/Softcore awards only, including while the proxy is online.** Both implementations explicitly reject Hardcore award requests with HTTP 403 `hardcore_not_supported`. Reconnection does not upgrade offline awards to Hardcore. [S11, S12]

The launcher should make the route and its consequence explicit before launch:

| Launch route | Required behavior |
| --- | --- |
| Casual through RAOfflineProxy | Fully close the emulator before changing routing; start/verify the proxy; confirm preparation when offline; display casual/Softcore mode throughout the session. |
| Direct RetroAchievements route | Stop the proxy through its supported lifecycle, restore/verify emulator routing and settings, then start a fresh emulator session. Hardcore availability remains the emulator's responsibility. |

Do not silently switch routes or promise that a web toggle changes native settings. The companion disables/restores Hardcore for several configuration-file paths, while some emulator broadcast integrations manage that themselves. ARMSX2 leaves Hardcore under user control, so the actual setting must be checked. [S12]

**Proposed transition boundary:** record the requested route, close the existing emulator session, perform the companion transition, verify running/stopped status and config/override state, then launch. On failure, show the specific error and leave launch pending. Recover from interrupted patching before a later launch. Upstream notes that a crash or app dismissal can leave Android emulator configurations patched until RAOfflineProxy is reopened; Windows documents its own sign-in recovery behavior. [S3, S15]

## Pending awards, server outcomes, and retry semantics

The native proxy persists an offline award before acknowledging it to the emulator. Android's local acknowledgement contains `Success:true` and `Error:"queued_offline"`; failed queue writes produce an error. **This is evidence of local queueing, not server acceptance.** Browser simulation state is not equivalent to that durable native queue. [S11]

| Launcher state | Meaning |
| --- | --- |
| Earned offline · pending upload | The native companion confirms a durable queued entry. |
| Uploading | A native sync attempt is running. |
| Accepted by RetroAchievements | A corresponding upstream success result was verified. |
| Already recorded on RetroAchievements | The upstream result explicitly indicates an existing unlock; distinguish this from a new acceptance. |
| Sign in again | Credentials were rejected or are missing. |
| Upload blocked | Integrity, live-data refresh, network/server response, or another native error prevents completion. Preserve the error and pending work. |
| No longer eligible / stale | The native flusher identifies an unsupported or removed achievement; this is not an accepted award. |

Android's flusher explicitly recognizes a successful response and an “already unlocked” outcome separately. The inspected Linux `send_award` classifies `Success:false` responses as errors and does not show the same explicit already-unlocked branch. An adapter must preserve this platform difference or obtain separate verified evidence; it must not manufacture an already-recorded result. [S13, S14]

An empty pending count alone is not proof that every award was accepted. Stale/deleted records may be purged, and Android also has local-only warning-achievement handling. Persist a minimal result history in the future adapter when native evidence permits it. Do not promise indefinite visibility of rejected/stale history from aggregate status. [S13, S14]

### Reconnect and restart

The Android API documentation and status implementation say automatic attempts occur when the proxy starts and when RetroAchievements becomes reachable again. After a failure, `blocked` can mean nothing further happens until connectivity drops and returns or the proxy restarts. Linux's monitor likewise flushes on an offline-to-online transition. Do not invent a retry countdown or recurring background upload cadence. [S4, S8, S13]

**Documentation/code discrepancy:** the pending-award guide describes up to five network retries. Both inspected flush implementations define a five-retry constant and increment the stored counter, but their shown flush loops only log when the threshold is reached; no corresponding skip/cap guard appears there. Treat retry limits as unresolved behavior to validate on the selected release. The prototype must not promise exactly five attempts, a permanent cutoff, or a timer. [S13, S14, S16]

The documented timestamp offset is capped at 14 days. This is a backdating limit, not a stated deadline that deletes older queued awards. Offline playtime is not recovered later. [S15, S16]

## Credentials and integrity

Keep RA credentials in the emulator/companion's native authentication path. Upstream prefers an existing token; a saved username/password may be used once to retrieve one. Android stores its local cache in Room/app-internal storage and excludes it from backup/transfer. This does not establish that the whole cache database is encrypted. The status provider does not expose a credential field. [S4, S17]

**Proposed boundary:** the browser receives account display identity and sanitized state only. Do not put passwords, tokens, full award request bodies, or local signing keys in browser storage, URLs, fixtures, analytics, or launcher logs. A future local browser bridge needs an explicit trusted origin/session boundary; merely binding to localhost is not a complete browser authorization design. Do not expose the emulator proxy directly to the network.

Upstream's signed queue supports local tamper evidence. Its hash-chain documentation says RA currently ignores the additional chain fields, which are included for potential future validation. Do not label a locally valid chain “RA verified” or imply a guarantee that an award will be accepted. Preserve native integrity handling and route broken-chain errors back to the companion. [S18]

## Failure checks for a real implementation

These are planned validation cases, not tests performed by this prototype change.

| Check | Required observable result |
| --- | --- |
| Companion absent, unsupported version, or SteamOS target unverified | Show unavailable/unverified; no invented connected state. |
| Android control permission denied or foreground start blocked | Specific failure; do not mark running from the start request alone. |
| Port conflict or emulator patch failure | Explain the native error; confirm rollback/recovery before launch. |
| Emulator still open during route change | Close/restart at the mode boundary; avoid racing its config writes. |
| ROM hash/account mismatch or cache missing | Block the offline-achievement promise and offer preparation when online. |
| Bulk cache waiting window | Keep queued items separate from prepared items. |
| Award queue write fails or device restarts | No false local success; verify retained native pending entries after restart. |
| Connectivity returns, but RA rejects authentication | Preserve pending work and require native reauthentication. |
| HTTP 200 with `Success:false`, invalid JSON, or already-unlocked error | Interpret the actual payload; distinguish accepted, already recorded, and failed. |
| Broken chain, removed achievement, or partial upload | Preserve specific outcome counts; never infer all accepted from queue size. |
| Crash during proxy routing, or switch back to direct mode | Verify native configuration restoration before the next launch. |
| Long offline session or wrong device clock | Preserve queue; communicate timestamp/backdate and playtime limitations. |

## Phased real implementation

1. **Current prototype:** keep prepare/play/queue/reconnect/blocked demonstrations explicitly simulated. Include supported-platform qualifications, separate preparation and award states, and explain casual-only behavior. No native installation, process control, RA credentials, or real award submission occurs in this phase.
2. **Read-only native connection:** choose one documented platform and emulator. Detect the installed companion/version, read verified native status, and expose minimal launcher snapshots. On Android, start with the ContentProvider; on Linux/Windows, validate actual CLI output. Keep unsupported detail fields unknown.
3. **Preparation and safe launch:** use supported native preparation workflows; implement per-ROM/account provenance; obtain native control permission where required; enforce emulator close/start boundaries and configuration restoration. Do not add unverified HTTP calls to fill gaps.
4. **Durable outcome reporting:** observe native queueing and actual upstream outcomes, retain safe per-award result evidence where available, surface partial/blocked attempts, and verify reconnect/restart behavior. Credentials and signing stay in the companion.
5. **Platform qualification:** exercise the failure cases on real hardware before removing the prototype/experimental labels. Validate Android first or a documented RetroArch handheld route; qualify Windows separately, keep Windows PPSSPP untested until tested, and investigate Steam Deck/SteamOS as a separate target.

## Source register

All sources below were retrieved from the repository at the pinned commit. Documentation claims and implementation observations are distinguished in the text; no issue, pull request, repository file, or installation was changed during research.

- **S1 — Release baseline and scope:** [README.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/README.md) · [release commit](https://github.com/misantronic/RAOfflineProxy/commit/8dbc28fb9092dc519306205e8969caec93296fa2).
- **S2 — Platform/emulator matrix:** [docs/platforms.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/platforms.md).
- **S3 — Windows experimental scope and lifecycle:** [docs/windows.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/windows.md) · [linux/windows/README.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/windows/README.md).
- **S4 — Android native API and state contract:** [docs/automation-api.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/automation-api.md) · [ProxyConfigProvider.kt](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/app/src/main/java/com/raofflineproxy/ProxyConfigProvider.kt) · [ProxyStatus.kt](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/app/src/main/java/com/raofflineproxy/service/ProxyStatus.kt).
- **S5 — Linux targets and firmware qualifications:** [docs/linux-support/index.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/linux-support/index.md) · [installation.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/linux-support/installation.md).
- **S6 — Onion/Miyoo implementation:** [platforms/onion.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/platforms/onion.py) · [platforms/miyoo.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/platforms/miyoo.py).
- **S7 — Actual CLI operations/output:** [linux/raofflineproxy/main.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/main.py).
- **S8 — Proxy routing, loopback restriction, and reconnect:** [proxy_service.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/proxy_service.py) · [config.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/config.py).
- **S9 — Preparation/refresh behavior:** [docs/caching-games.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/caching-games.md).
- **S10 — Native cache identity keys:** [CacheKeys.kt](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/app/src/main/java/com/raofflineproxy/data/CacheKeys.kt) · [cache_keys.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/cache_keys.py).
- **S11 — Cache miss, local acknowledgement, Hardcore rejection:** [ProxyServer.kt](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/app/src/main/java/com/raofflineproxy/proxy/ProxyServer.kt).
- **S12 — Emulator routing and Hardcore restoration:** [docs/cfg-patching.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/cfg-patching.md).
- **S13 — Android sync outcomes, retries, and purge behavior:** [AwardFlusher.kt](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/app/src/main/java/com/raofflineproxy/proxy/AwardFlusher.kt).
- **S14 — Linux sync outcomes and retries:** [flusher.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/flusher.py).
- **S15 — Device, shutdown, and playtime limitations:** [docs/caveats.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/caveats.md).
- **S16 — Documented pending-award/retry/backdate semantics:** [docs/pending-awards.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/pending-awards.md) · [Linux pending-awards guide](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/linux-support/pending-awards.md).
- **S17 — Credentials and local storage:** [docs/privacy-policy.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/privacy-policy.md) · [auth.py](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/linux/raofflineproxy/auth.py).
- **S18 — Integrity limits and server treatment:** [docs/hash-chain.md](https://github.com/misantronic/RAOfflineProxy/blob/8dbc28fb9092dc519306205e8969caec93296fa2/docs/hash-chain.md).


## Iteration 5 implementation status — 2026-12-01

The pinned upstream review and proposed native contract above remain unchanged. The current browser model uses the player-facing name Casual while retaining legacy `softcore` technical values. Offline preparation now records richer account/device/file/hash/set/environment/revision/time provenance and invalidates changed cache/configuration inputs. A modeled configuration-restoration failure remains visible and prevents return to direct play until recovery. Direct sessions separately retain pending awards and expose accepted/already-recorded/authentication/rejected responses; they do not create an offline cold-start guarantee.

These additions are local simulations, not an installed proxy, real cache verification, native configuration changes or actual award submission. Windows/Android/Onion qualifications and unverified Steam Deck status remain as documented above. Current example journeys are in [README.md](README.md); [AUDIT-IMPLEMENTATION.md](AUDIT-IMPLEMENTATION.md) records the coverage and remaining adapter evidence.
