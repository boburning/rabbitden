# RetroAchievements Hub local companion

This is a runnable, dependency-free Node.js observation service. It serves the included Hub frontend from your computer, pairs one browser, and can query an already running RetroArch instance. It also provides an authenticated protocol and small SDK for an emulator developer to report achievement runtime state.

The helper does not install or launch an emulator, configure an RA account, submit awards, read ROMs or saves, or modify the Hub's sample progress. A connected stock RetroArch instance supplies activity and a content name only. Rich achievement observations require a host integration; that integration is not automatically added to installed emulators.

## Run on Windows, macOS or Linux

Use Node.js 22 or later. No `npm install` is needed. Extract the companion download so `native-companion/` and `dist/` are siblings. Open PowerShell on Windows or a terminal on macOS/Linux in the extracted folder, then run:

```sh
node native-companion/server.cjs
```

Open the local URL printed in the terminal, normally:

```text
http://127.0.0.1:3217/#emulators/companion/bridge
```

Enter the terminal's pairing code in that page. It expires in ten minutes and can be used once. Press Enter in the running terminal for another code. Keep the terminal running while using the companion. Ctrl+C stops it and removes its runtime connection file.

If the port is already used:

```sh
node native-companion/server.cjs --port 3218
```

Use the printed `127.0.0.1` URL exactly; `localhost` and other hostnames are intentionally rejected. The local page has separate browser storage from the hosted prototype. Use the planning tools' export/import controls to move your plans between them.

The startup commands use portable Node APIs, but this iteration has been exercised on the development Linux environment only. Signed installers, automatic updates and OS-specific release validation are not included. There is no Android binary. An Android implementation needs an Android-owned service, lifecycle handling and appropriate emulator cooperation; this Node package does not establish Android emulator support.

## Observe RetroArch

1. In RetroArch, enable **Settings → Network → Network Commands**. The documented configuration keys are `network_cmd_enable` and `network_cmd_port`; the default UDP port is `55355`.
2. Load your game normally in RetroArch.
3. In the paired Hub page, enter that UDP port and choose **Start observation**.

The adapter sends exactly two read-only commands, `VERSION` and `GET_STATUS`, to `127.0.0.1`. A valid reply supplies the version, running/paused/contentless state and content basename. The adapter discards a path prefix and CRC32. A CRC32 or filename is not treated as an RA hash. This interface does not establish account, Hardcore/Casual mode, initialized sets or official awards. Those fields stay unknown.

The helper restricts its own requests to loopback. RetroArch controls how its Network Commands listener is exposed; consult its settings before enabling it on a shared network. No configuration or control commands are sent by this helper.

Source: [Libretro Network Control Interface](https://docs.libretro.com/development/retroarch/network-control-interface/).

## Add achievement runtime observations

### Integration boundary

`rcheevos` is a library inside an emulator. Pairing a browser does not give the helper access to an emulator's `rc_client_t`. The emulator host must cooperate, query its existing client on the proper host thread, and transport the resulting observation to this helper.

Two source pieces are included:

- `rcheevos-observer.c/.h` serialize a small snapshot using the host's existing `rc_client_t`. They do not create a runtime, socket, thread or RA request.
- `runtime-client.cjs` implements the actual authenticated HTTP transport, ordered events and connection setup for a Node-based host/integration. A C/C++ host can implement the same small HTTP contract using its existing network layer.

The C observer queries positive game identity, signed-in presence, the Hardcore flag and load completion. It never reads the user's name or token. The host must provide its actual activity and loaded-set inventory; pass `-1` when set count is unknown. The observer returns zero if its output buffer is too small. Compile it with the matching `rc_client.h` and rcheevos library already used by your emulator; the load-state API requires rcheevos 11.2.0 or later.

### Startup order and SDK example

The CLI prints a path to a private `runtime-connection.json` file. The file contains this helper instance's URL and a separate, randomly generated runtime authorization token. Pass its path directly to your local integration. It is not an RA token and must not be copied into browser JavaScript, diagnostics, a support report or a shared plan.

This example shows the transport attached to a real host binding. `host` is supplied by the emulator developer; it is not an included stock-emulator API. Its `readSnapshot()` may parse JSON produced by `ra_hub_rcheevos_snapshot`. Its `currentSessionId()` must remain stable across network reconnects and change only when the actual emulator session changes.

```js
const {RuntimeClient} = require('./native-companion/runtime-client.cjs');

async function attachHub(connectionFile, host) {
  const client = await RuntimeClient.fromFile(connectionFile, {
    adapter: 'My emulator host integration',
    capabilities: {
      process: true, identity: true, account: true, mode: true,
      initialization: true, sets: true, synchronization: true
    }
  });

  // Establish the authorized transport before installing runtime callbacks.
  await client.connect();
  client.newSession(host.currentSessionId());
  await client.snapshot(await host.readSnapshot());

  let pending = false;
  const sample = async () => {
    if (pending) return;
    pending = true;
    try {
      client.newSession(host.currentSessionId());
      await client.snapshot(await host.readSnapshot());
    } finally { pending = false; }
  };
  const unsubscribe = host.subscribeSynchronization(event => {
    // Keep the emulator's original event handling active as well.
    if (event === 'sync-disconnected') {
      void client.syncDisconnected().catch(host.reportBridgeError);
    } else if (event === 'sync-reconnected') {
      void client.syncReconnected().catch(host.reportBridgeError);
    }
  });
  const timer = setInterval(() => {
    void sample().catch(host.reportBridgeError);
  }, 2000);

  return async () => {
    clearInterval(timer);
    unsubscribe();
    await client.endSession();
  };
}
```

This is an integration example, not a fake event emitter. No test runtime is enabled by default. Preserve the emulator's existing `rc_client_set_event_handler` behavior; call the small observer from it or alongside it instead of replacing required emulator handling. Source observations when they happen, not when an old queued message is finally sent. After a helper restart, read the newly printed connection file and reopen transport; old credentials and stream identities are invalid.

`RC_CLIENT_EVENT_DISCONNECTED` and `RC_CLIENT_EVENT_RECONNECTED` concern queued user-state updates. The observer maps them to aggregate synchronization state. They do not mean general Internet connectivity, and reconnect does not identify any individual award as accepted. The default C observer does not map `ACHIEVEMENT_TRIGGERED` to a server-accepted award.

Primary integration references:

- [rcheevos rc_client integration](https://github.com/RetroAchievements/rcheevos/wiki/rc_client-integration)
- [Game identity](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_game_info)
- [Signed-in presence](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_user_info)
- [Hardcore flag](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_hardcore_enabled)
- [Load completion](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_get_load_game_state)
- [Runtime event callback](https://github.com/RetroAchievements/rcheevos/wiki/rc_client_set_event_handler)

### Protocol v1

All runtime requests use `Content-Type: application/json` and `Authorization: Bearer <local-runtime-token>`. They are separate from browser pairing. Bodies are limited to 64 KiB.

`POST /bridge/runtime/open` takes `{adapter, capabilities}` and returns `{streamId, epoch, staleAfterMs, protocol}`. This invalidates any previous adapter stream. Declare only the supported keys: `process`, `content`, `identity`, `account`, `mode`, `initialization`, `sets`, `reachability`, `synchronization`, `awards`.

`POST /bridge/runtime/event` takes this envelope:

```json
{
  "streamId": "value returned by open",
  "epoch": 1,
  "sequence": 1,
  "sessionId": "stable-host-session-id",
  "sentAt": 1796169600000,
  "event": "snapshot",
  "snapshot": {
    "process": "running",
    "game": {"id": 319, "title": "Observed game", "hash": null},
    "account": "signed-in",
    "mode": "hardcore",
    "initialized": true,
    "loadedSetCount": 1
  }
}
```

The values above illustrate the schema. Generate timestamps and identities from the current host observation. `sequence` must strictly increase within the stream. Timestamps use Unix milliseconds, may be at most five seconds ahead of the helper clock, may not move backward, and must be younger than the freshness threshold. Unknown fields are discarded. Unsupported capability fields become unknown, even if supplied.

Each session begins with a snapshot. Account values are `signed-in`, `signed-out`, `expired` or `unknown`; mode is `hardcore` or `softcore` (shown as Casual); activity is `running`, `paused` or `contentless`. Null denotes unknown. Positive RA game IDs are required for game identity. Only 32-character hexadecimal hashes are retained. Reachability, when separately supported, is `online`, `offline` or `unknown`.

Other event types are `sync-disconnected`, `sync-reconnected`, `award` and `session-ended`. A sync callback does not renew the snapshot's freshness. New streams and helper restarts require fresh observations. A Hardcore-to-Casual transition or game-ID change without a new session sets a restart requirement. This requirement survives transport reconnect for the same recent session. The helper retains at most 256 session consistency records in memory and no records across helper restarts.

An award event has `awardId`, `gameId`, `correlationId` and `status`. Status is `observed`, `pending`, `accepted` or `rejected`. A terminal result requires a matching earlier observation, the same current game and session, and `evidence: "server-response"`. The host must set that evidence only after its actual authoritative response. The helper validates correlation but cannot independently authenticate a host's claim about an external server. A generic successful response or reconnect is insufficient. At most 1,000 outcomes are retained per runtime session. The basic C observer does not claim this capability.

`POST /bridge/runtime/close` uses the current envelope and ends the stream. The SDK's `endSession()` reports `session-ended`; it does not shut down the emulator or helper.

## Browser protocol and companion window

The browser communicates only with the same origin that served the local UI. The hosted prototype does not scan or automatically probe loopback services. The helper exposes:

| Route | Access and purpose |
| --- | --- |
| `GET /bridge/info` | Identify the helper; return a CSRF value only to a paired browser |
| `POST /bridge/pair` | Exact local Origin and one-use terminal code |
| `GET /bridge/state` | Paired browser; freshness, capabilities and sanitized observations |
| `POST /bridge/retroarch` | Paired browser + CSRF; explicitly start/stop limited local UDP polling |
| `GET /bridge/diagnostics` | Paired browser; redacted report for review/download |
| `POST /bridge/disconnect` | Paired browser + CSRF; revoke this browser only |

The optional **Open companion window** action opens `/native-companion.html` in an ordinary browser window using the same paired cookie. It can be placed beside a game. It is not an OS overlay or always-on-top window, and a browser can block the popup. It does not report official unlocks.

Frontend integration is `RANativeBridge.render(h)` with `handle(action, element, h)`, `input(event)`, `change(event)`, `init(h)`, `tracking()`, `trackingPanel(h)` and `reset()`. Hooks are `esc`, `icon`, `notify`, `download`, `render` and `refreshReadOnly`. The shared read-only refresh should preserve active inputs. `trackingPanel` links with `goto-native`. This module never changes the prototype's sample library or sample awards. Resetting the demo should not call the helper's disconnect endpoint.

## Security and freshness

HTTP binds only `127.0.0.1`. Exact Host/Origin checks and cross-site request rejection protect the loopback service from DNS rebinding and browser-origin access. Browser pairing is limited to five attempts per minute. Sessions are in-memory, expire after eight hours and use a random HttpOnly, SameSite=Strict cookie; browser writes also require a CSRF value and exact Origin. Local HTTP is used because both ends are on loopback; no claim of TLS transport is made.

The runtime credential is distinct and cannot read browser diagnostics or perform browser controls. On POSIX systems its temporary directory/file use 0700/0600 permissions. On Windows, Node's mode bits do not create a new Windows ACL; the directory inherits the current user's temporary-folder permissions. Keep that file local and private. The authorization boundary does not protect against malware already running as the same user.

The server only serves allowed static file types under the included `dist/` tree plus three fixed companion-window assets. Decoded traversal, backslashes and paths resolving outside the static root are rejected. There are no arbitrary command, shell, file-read, configuration-edit or filesystem-scan endpoints. Neither runtime secrets nor RA credentials are placed in the UI. Diagnostics exclude adapter names, session IDs, game IDs/hashes/titles, content names, paths, credentials and raw messages.

Observations expire after ten seconds by default. Stale runtime snapshots become null and cannot establish tracking. The UI clears cached state on connection errors. Both transport source and supported signals are explicit. A current runtime snapshot can establish what an authorized adapter reports, but it does not prove an official profile update.

## Verification in this iteration

Run from the project root:

```sh
node --test tests/native-bridge*.test.cjs
```

The focused tests use actual local HTTP requests and a controlled UDP responder. They cover pairing, cookie/CSRF boundaries, origin/host/traversal rejection, separate runtime authorization, real UDP transport, source ordering, stale snapshots, reconnect behavior, downgrade latches, correlated outcomes and diagnostics redaction. Frontend VM tests exercise the exported UI and confirm that hosted pages do not probe loopback. The C observer is checked against a test API stub for compilation and safe JSON output; it has not been compiled into or exercised inside a physical emulator build here. These tests do not certify an emulator, RetroAchievements account session, desktop installer, Android release or upstream acceptance of awards.
