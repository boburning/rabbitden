# ADR 0007: Tracked RetroArch sessions with a RAbbitDen-obtained token

- Date: 2026-12-07
- Status: Accepted on 2026-12-07 by the [owner decision](https://github.com/boburning/rabbitden/issues/24#issuecomment-7483661607), which also accepts the transport exception in point 4. The [owner direction of 2026-12-07](https://github.com/boburning/rabbitden/issues/24#issuecomment-7480461370) is to design first and start with Casual. During review, the [owner chose](https://github.com/boburning/rabbitden/issues/24#issuecomment-7481692276) that RAbbitDen obtains the sign-in token itself. The [spike results](#spike-results-2026-12-07) are recorded below.
- Related decisions: D06, D09, D16, RUN-04, RUN-05, RUN-06, RUN-07, WF-05

## Context

Every current RetroArch session in RAbbitDen runs with RetroAchievements tracking off. RAbbitDen writes a private session configuration, saves nothing on exit and ends the session without any sign-in. RAbbitDen therefore cannot observe a signed-in account, a recognized game, loaded sets or an effective mode. Issue #24 depends on those observations, and #37 records tracking-off as the remaining limit of the representative player journey.

The project's guidance constrains any change:

- **Login injection.** DECISIONS records that "universal emulator login injection" was not agreed. RUN-04 includes "account handoff" with "no universal automatic login or guessed config manipulation".
- **Evidence.** INTEGRATIONS requires separate evidence for each of these: requested mode, observed mode, game identity, account state, set loading and initialization. WF-05 accepts only an explicit expired-login response as proof of expiry, and keeps game and account mismatches latched.
- **Mode preference.** D16 keeps the remembered mode preference unless the player clearly decides to change it.
- **Hardcore.** Hardcore follows the official compliance requirements for resume and mode changes.
- **AGENTS.md.** It forbids award or leaderboard submission without a deliberately implemented protocol integration. It also forbids passwords or tokens in logs, fixtures, bundles or documentation, and requires original games and saves to be preserved.
- **Local use.** D06 keeps local use independent of any sign-in and rules out telemetry.

RetroArch 1.22.2 behaves as follows:

- **Sign-in**
  - It keeps `cheevos_username`, `cheevos_password` and `cheevos_token` in the main configuration only. Configuration overrides never store them.
  - It signs in only when content loads. It uses the token if one is set and the password otherwise.
  - With no username it logs "Cannot login (no username)" and creates no client. The menu only edits these fields.
  - After a successful sign-in, it holds the token in memory and clears the password from memory. After a failed sign-in, the password stays in memory, and a configuration save writes it in plain text.
- **What the log reports**
  - **Sign-in.** `rc_client` logs `Using host: <url>`, then `Attempting to log in <username> (with token)`, then `<display name> logged in successfully`. These lines contain the username and display name.
  - **Sign-in failure.** A failure logs `Login failed: <message>` and `RetroAchievements login failed: <message>`. The message is the server's text when the server answered. For a transport failure, it is the client's own error text.
  - **Expiry.** RetroArch handles an expired token the same way as invalid credentials with a token set. It logs no result code.
  - **Game.** `rc_client` logs `Identified game: <id> "<title>" (<hash>)` or `Identified game: <id> (<hash>)`. It then logs `Game <id> loaded, hardcore enabled/disabled`, which can end in `, spectating`.
  - **Sets.** RetroArch loads every set from one server response and logs nothing per set. The server chooses the sets from the account's own preferences. `Subset <id> loaded` appears only for a load keyed by a bracketed pseudo-hash such as `[SUBSETxx]`, which RetroArch content loads never produce. `Subset <id> completed/mastered` prints a game ID and is not a load.
  - **Recognition failure.** "Game not recognized, pausing hardcore" and "Game load failed" report it.
  - **Mode.** "Load started, hardcore active/not active" is logged before sign-in, so it shows the configured mode, not the observed mode. Later lines can pause or disable Hardcore.
  - **Timestamps.** Log lines carry none.
- **Hardcore**: Hardcore blocks loading save states.
- **Server traffic**
  - `rc_client` starts a server session. It sends a rich-presence ping 30 seconds after the game loads, then every 2 minutes.
  - It submits unlocks. In Hardcore only, it also submits leaderboard entries.
  - The network and stdin command interfaces accept memory-write commands when they are enabled.
- **Transport**
  - RetroArch uses `https://retroachievements.org` only when built with SSL. Without SSL, it uses HTTP.
  - The mbedTLS backend requests certificate verification as optional and ignores the result, so it does not authenticate the server. The BearSSL backend validates the certificate against trust anchors.

rcheevos v12.5.0 provides `rc_api_init_login_request`:

- It builds a `login2` request to the RetroAchievements Connect endpoint, with either a password or a token.
- On success the response carries `User` (the display name, which rcheevos calls the case-corrected username), `Token`, scores and avatar fields. On failure it carries the server's `Code` and `Error`.
- It carries no stable account ID such as a ULID.

## Decision

1. **A separate session kind.** Tracked play is an explicit session kind for a qualified Windows x64 RetroArch build.
   - Temporary play stays the default and keeps tracking off.
   - Checkpoint and cartridge-save sessions are unchanged.
   - Linux tracked sessions need their own evidence before they are offered.

2. **RAbbitDen obtains the token.** Tracked play uses a RetroArch-specific account handoff (RUN-04). It is not universal emulator login injection, for three reasons:
   - The player opts in.
   - RAbbitDen writes only a private configuration that it owns.
   - Every further emulator needs its own decision.

   **Setup.**
   - In the desktop app, the player enters their RetroAchievements username and password in a setup dialog.
   - In RADen, the player uses the pinned `rpassword` hidden prompt. The password is never accepted as a command-line argument or an environment variable.
   - RAbbitDen sends one `login2` request built by rcheevos' `rc_api_init_login_request`, not a hand-written protocol.
   - The request goes through the existing credentialed `reqwest` client: native TLS, HTTPS only, no redirects and no proxies.
   - This is the only RetroAchievements Connect request RAbbitDen sends. RAbbitDen submits nothing.

   **Account binding.**
   - RAbbitDen resolves the response's `User` to an account ULID through the existing account-profile lookup.
   - It keeps the token only when that ULID equals the selected account's ULID. Setup therefore needs a stored Web API key.
   - **Fail closed.** Setup fails closed when the lookup fails, returns no account, or returns a different ULID. The token is discarded, and nothing is stored. No other account's profile is saved or selected as a side effect.
   - It stores the response's `User`, not the typed username, together with the token, in the operating-system credential store for the current channel, bound to that ULID. A later display-name change can make the stored pair fail, so the player sets up again.
   - The player can remove the stored pair at any time.

   **Password handling.** The password is never written to disk, logged, or passed to RetroArch. The rules are:
   - **Single use.** The desktop dialog sends the password once to a single Tauri command.
   - **Kept out of state.** It never enters query variables, router state, drafts, local storage or error payloads. WebView password autosave and autofill stay off for the field.
   - **Kept out of tracing.** Rust code excludes it from tracing.
   - **Buffers cleared.** RAbbitDen clears the rcheevos request buffer and its own buffers after the request. Copies inside the HTTP stack cannot be guaranteed cleared. A crash dump can still contain the password, and this ADR accepts that risk.

3. **Tracked-session configuration.** Each tracked session writes the stored pair only into its private session configuration. RAbbitDen refuses a tracked launch when the selected account differs from the bound ULID. The configuration sets:
   - `cheevos_enable = "true"`, `cheevos_hardcore_mode_enable = "false"`, `cheevos_test_unofficial = "false"` and `cheevos_start_active = "false"`;
   - `cheevos_badges_enable = "false"` and `cheevos_auto_screenshot = "false"`;
   - `config_save_on_exit = "false"` and `log_to_file = "false"`;
   - `network_cmd_enable = "false"` and `stdin_cmd_enable = "false"`;
   - an empty `cheevos_custom_host`;
   - a disabled menu.

   The configuration also sets a log level that keeps the parsed lines.

   The token-bearing configuration has these lifecycle rules:
   - **Recovery.** The existing Windows recovery reclaims it from an abandoned session before any other work. This covers a RAbbitDen crash or kill as well as a job-object kill or a normal exit.
   - **Early deletion.** The session deletes the configuration once RetroArch logs `Attempting to log in`. In the spike, sign-in, game load and a 200-second session continued without the file. With `config_save_on_exit` off, the file was still absent after exit.
   - **Exports.** Session workspaces stay out of backups and diagnostic exports.
   - **Memory.** RAbbitDen clears token buffers in its own memory after use. A crash dump of RetroArch or RAbbitDen can still contain the token, and this ADR accepts that risk.

4. **Transport qualification.** RetroArch sends the token through its own TLS stack in every tracked session. The qualified build's SSL backend therefore decides whether the token is protected in transit.
   - **Validating backend required.** A build qualifies by itself only when the spike shows that its backend validates server certificates, recorded against the build's binary hash. The official Windows 1.22.2 build does not, so it can qualify only through the owner acceptance in the next bullet.
   - **Non-validating backend.** If the qualified build's backend does not validate server certificates, as with mbedTLS, tracked play stays unavailable. The exception is an explicit owner acceptance that the token travels without server authentication. The spike confirmed that the official Windows 1.22.2 build does not authenticate the server, which matches the non-validating mbedTLS backend. The owner accepted this exception on 2026-12-07 for tracked Casual play on that build only, `retroarch.exe` SHA-256 `81c11b6f24932bf7918f05eee8928035bff3887335fd2a081507c75e9d94d06a`. Any other build needs its own qualification. The password never travels through RetroArch.
   - **Host line.** The `Using host: https://retroachievements.org` line is confirming evidence after the fact, not a gate. The rule applies only when an `Attempting to log in` line is present, which shows the token was sent. If the host line is then missing or not `https`, RAbbitDen drops the stored pair and requires setup again. Dropping the pair locally does not revoke a token already sent over plain HTTP.

5. **Submission by the emulator.** In a tracked session, RetroArch's own `rc_client` does the following:
   - starts a server session and sends presence pings;
   - submits unlocks;
   - in Hardcore only, submits leaderboard entries.

   RAbbitDen sends no RetroAchievements Connect request during the session and does not change achievement logic. This traffic is the player's own tracked play, not telemetry.

   Accepting this ADR updated AGENTS.md, INTEGRATIONS.md, DEPENDENCIES.md and GLOSSARY.md, and added the D26 row in DECISIONS.md, in the same change, under the normative-policy review that AGENTS.md requires. `UPSTREAM.md` changes with the vendoring itself, because it records the source that is actually vendored.
   - **AGENTS.md.** It permits one `login2` request per setup, which obtains a token. It also permits the qualified RetroArch build's own RetroAchievements client to submit in an explicitly tracked session. Each further emulator needs its own decision.
   - **INTEGRATIONS.md.** It updates the passages on achievement-submitting clients, emulator password injection and credentials.
   - **DEPENDENCIES.md.** The rcheevos role extends from identification to this login request.
   - **`crates/rabbitden-rcheevos/UPSTREAM.md`.** The vendoring change records the larger vendored subset and its build notes. The subset adds `rc_api_user.c`, `rc_api_common.c` and `rc_util.c`, with their headers and `rc_version.h`.
   - **GLOSSARY.md.** It updates "Selected account" and "Connected account". In this design, the connected account is the account whose token RAbbitDen stores, and it must be the selected account.

6. **Separate observations from the session log.**
   - **Sign-in.** The `logged in successfully` line establishes success.
   - **Credential rejection.** RAbbitDen enters "token rejected: set up again" only when the failure message matches the server credential-rejection wording that the spike recorded for the qualified build: `Login failed: Invalid user/token combination.` In that case it deletes the stored pair. A new setup followed by a successful sign-in clears the state (RUN-07).
   - **Other sign-in failures.** Any other failure is "sign-in failed; cause not established". The stored pair is kept, and a transport failure never implies rejection or expiry.
   - **Expiry.** Expiry stays unverified until a real expiry is observed and its wording recorded. The RetroAchievements server source (RAWeb) returns `Code: expired_token` with "The access token has expired. Please log in again." That is the candidate wording to confirm. An expired pair cannot recover by itself, so "sign-in failed; cause not established" offers **Set up again**.
   - **Account.** The binding in point 2 checks the account before launch. While parsing the session log, RAbbitDen compares the logged display name with the stored `User`.
     - The same name confirms the account.
     - A different name is resolved through the profile lookup after the session ends. The lookup may update only the bound account's own profile and stored name.
       - The same ULID confirms the account and updates the stored name.
       - A different ULID is a mismatch. RAbbitDen fails closed: it deletes the stored pair and blocks tracked launches until setup runs again. The mismatch stays latched until a new setup and a confirming session clear it (WF-05).
       - If the lookup is unavailable, the result is "unconfirmed", not latched.
     - Implementation confirms that the existing profile lookup resolves a display name, not only a username, to a ULID.
     - The receipt records the bound ULID as selected, not observed.
   - **Game.**
     - The `Identified game` line supplies the game ID and RetroAchievements hash. Both must match the prepared copy.
     - A wrong-game or unrecognized observation latches until matching evidence from a new session clears it (WF-05). It never writes a checkpoint into the selected game's plan.
     - Hashes linked only to a subset game are a known limit of the first build. They report "unconfirmed" until RUN-05 defines subset matching.
   - **Sets.** `Game <id> loaded` establishes that the game and its sets loaded. Which sets loaded stays "unknown" in the first build, because RetroArch logs nothing per set. The server's account preferences decide which sets load, so a tracked session cannot apply RAbbitDen's local set choices. The pre-launch view does not show local choices as requested for that session (RUN-05).
   - **Mode.** `Game <id> loaded, hardcore …` gives the observed mode, and later pause or disable lines update it. A line ending in `, spectating`, or a later `Spectator mode enabled` line, means the game is locked and no unlocks are submitted. From that point the session is reported as not tracked. Tracked sessions keep netplay off. `Load started` gives only the configured mode.
   - **Time.** Log lines carry no source time. Observations record their receipt time and mark the source time as unavailable.
   - **Log volume.** Late observations must not be lost to the current 128 KiB stderr capture limit. The spike's sessions stayed far below it. Implementation measures a session with unlocks and a longer session, and resizes or streams the capture if needed.
   - **Raw logs.** Raw logs are never retained beyond parsing. Receipts never contain the username, display name or token.

7. **Casual and saves.**
   - **Casual.** In the first implementation, a tracked session requests Casual. The pre-launch view shows Casual as a session-only requested mode and does not change the remembered preference (D16). The observed mode is reported separately.
   - **Saves.** Tracked sessions start fresh and keep cartridge saves temporary. They load and record no cartridge saves, checkpoints or save states.
   - **Hardcore.** Hardcore needs its own compliance review before any request. Hardcore blocks save states, so RAbbitDen checkpoints cannot continue a Hardcore session, and resume and mode-change rules apply.
   - **Mode switching.** RAbbitDen never switches modes during a session.

8. **A spike before implementation.** One bounded native spike runs on Windows with the owner's account.
   - **Authorization.** Before the spike starts, the owner authorizes its side effects on the real account: login requests, a server session, rich presence, "recently played" and possible Casual unlocks.
   - **Setup.**
     - The spike uses a fresh, dedicated RetroArch 1.22.2 extraction, not the shared test installation.
     - It obtains the token through a minimal harness that sends the same `login2` request with certificate validation. The harness holds the password only in memory.
   - **What it establishes:**
     1. **Login response.** The full response field list, apart from secrets. It records whether the server returns any stable account ID that rcheevos does not parse.
     2. **Client acceptance.** The User-Agent the harness sends, and whether RetroAchievements permits a non-emulator client to call `login2`.
     3. **Wrong password.** A wrong-password attempt records its `Code` and `Error` wording and stores nothing.
     4. **Token rotation.** Whether a password login rotates or invalidates the account's existing token, which would sign the player's other emulators out. Whether a token login returns the same token.
     5. **TLS backend.** The qualified build's SSL backend, and whether it validates certificates.
     6. **Configuration re-read.** The spike deletes the file once RetroArch has read it, and checks that sign-in and the session continue, to show whether RetroArch re-reads it. RetroArch logs no configuration line on its first load, so the trigger is `Attempting to log in`.
     7. **Recognized game.** A Casual session with the player's own prepared DINOPREHÍS! English copy shows the host, sign-in, `Identified game` and `Game … loaded` lines. The spike also records whether any per-set evidence appears. The copy's RetroAchievements hash is `7936b12937a175abb39e199c9feed508`, for game 30164.
     8. **Unrecognized file.** A run with an unrecognized file shows "Game not recognized".
     9. **Failure wording.** A deliberately invalid token and a network-blocked run each record their exact failure wording.
     10. **Log volume.** Log volume over a realistic session length, measured against the capture limit.
     11. **Leftover secrets.** A file scan finds no token, username or password after a normal exit, after a job-object kill, and after a RAbbitDen kill followed by a restart. The scan covers the stage and the dedicated installation, including `retroarch.cfg`, as well as `%APPDATA%`, `%TEMP%` and `%LOCALAPPDATA%\CrashDumps`.
     12. **Cleanup.** The stored pair and the dedicated installation are removed.

   Implementation starts only after the owner accepts this ADR with the spike results attached. Implementation acceptance repeats the leftover-secret scan through the real setup dialog. That scan also covers the WebView2 user-data folder and RAbbitDen's channel data, configuration and cache.

## Spike results (2026-12-07)

The spike ran on the owner's Windows x64 host with the owner's account, under the owner's authorization. It used a fresh, dedicated RetroArch 1.22.2 extraction (`retroarch.exe` SHA-256 `81c11b6f24932bf7918f05eee8928035bff3887335fd2a081507c75e9d94d06a`) and the pinned Gambatte core. A PowerShell harness kept the password in memory only. It wrote the display name and token only to each session's private configuration, which RetroArch read. It redacted the username, password, display name and tokens from every saved result. The session settings mirrored RAbbitDen's Windows session settings with the configuration in point 3.

The spike harness differed from a RAbbitDen session in three ways:

- RetroArch ran in place in the dedicated extraction, not in a per-session staged copy. Each session still had a private configuration and redirected profile folders. RetroArch wrote into the installation folder, including playlists, `core_info.cache`, the core options file and a badge folder, which a per-session staged copy keeps out of the shared installation.
- The harness deleted the configuration when the `Attempting to log in` line arrived. RetroArch had already started the sign-in request by then. The result shows that the session continued without the file. It does not show whether sign-in itself would read the file again.
- The forced termination used `Process.Kill`, not a job-object kill. Both end the process without a normal exit.

Results by spike item:

1. **Login response.** A successful `login2` response has these fields: `Success`, `User`, `AvatarUrl`, `AvatarUpdatedAt`, `Token`, `Score`, `SoftcoreScore`, `Messages`, `Permissions` and `AccountType`. No field carries a stable account ID, so the binding through the profile lookup in point 2 is required. A failed response has `Success`, `Status`, `Code` and `Error`.
2. **Client acceptance.** The server accepted `login2` from the User-Agent `RAbbitDen-spike/0.1 rcheevos/12.5.0`. This shows technical acceptance only. It does not show that RetroAchievements policy permits a non-emulator client. Implementation confirms the policy before release; see the open items below.
3. **Wrong password.** HTTP 401 with `Code` `invalid_credentials` and `Error` "Invalid user/password combination. Please try again." Nothing was stored.
4. **Token rotation.** A second password login returned the same token, and the earlier token was still accepted. A token login returned the token it was given. On 2026-12-07, a password login therefore did not rotate the token, so on that date a setup login would not have signed other emulators out. The token had 16 characters.
5. **TLS backend.** The binary contains an mbedTLS certificate-verification message and no BearSSL names. To test validation, RetroArch was pointed at a local test server with a self-signed certificate for a different host name, using made-up credentials. RetroArch completed the TLS 1.2 handshake and posted `r`, `u` and `t`. The build therefore does not authenticate the server. In a separate manual check, recorded afterwards, PowerShell `Invoke-WebRequest`, the harness's request command, refused the same server with a trust failure.
6. **Configuration re-read.** After deletion, the session signed in, identified the game, loaded it and ran for 200 seconds without the file. With `config_save_on_exit` off, the file was still absent after exit.
7. **Recognized game.** The Casual session logged:
   - `Using host: https://retroachievements.org`;
   - `Attempting to log in <username> (with token)` and `<display name> logged in successfully`;
   - `Identified game: 30164 "<title>" (7936b12937a175abb39e199c9feed508)`;
   - `Game 30164 loaded, hardcore disabled`.

   No line identified individual sets.

8. **Unrecognized file.** A copy with a different hash logged `Load failed (-29): Unknown game` and `Game not recognized, pausing hardcore` after a successful sign-in.
9. **Failure wording.**
   - Invalid token: `Login failed: Invalid user/token combination.`, then `Load failed (-28): Login required` and `Game load failed: Login required`.
   - Closed port: `Login failed: No response`, after `http_task returned -1`.
   - Test server: its `Error` text appeared unchanged after `Login failed: `.
10. **Log volume.** The 200-second session wrote about 6.8 KB of log. The other sessions wrote under 6 KB. No periodic lines appeared, and presence pings were not logged. The 128 KiB capture limit holds for these sessions. Unlock lines and longer sessions are not yet measured.
11. **Leftover secrets.** The scan covered files changed since the spike started under `%TEMP%` (including the dedicated installation and stage), `%APPDATA%` and `%LOCALAPPDATA%\CrashDumps`, in UTF-8 and UTF-16LE. Each scan could not read 17 to 20 files and 18 directories. The results below cover the readable files.
    - After a normal exit with early deletion, no token or password was found in the readable files. No username or display name was found in any file that RetroArch or the harness wrote.
    - After a forced termination without early deletion, the token was found only in that session's configuration, together with the display name, which matched the username for this account. Recovery must reclaim it.
    - After the harness removed the session folders, no token or password was found in the readable files.
    - The username and display name also matched files that unrelated applications changed during the spike. Neither RetroArch nor the harness wrote those files.
    - A RAbbitDen kill followed by a restart was not exercised, because no RAbbitDen implementation exists yet. Implementation acceptance covers it.
12. **Cleanup.** The harness removed the session folders. After the scan, the dedicated spike folder, with its installation, content copies and harness, was deleted. RAbbitDen stored no pair. The spike did not change the account's token: the second password login, both token logins and both successful RetroArch sign-ins used the same token.

These items remain open after the spike:

- whether RetroAchievements policy permits a non-emulator client to call `login2`;
- the log lines and profile lookup for an account whose display name differs from the typed username;
- the expiry wording, until a real expiry is observed;
- the leftover-secret scan after a RAbbitDen kill and restart, and of files the spike scan could not read, which implementation acceptance covers;
- log volume with unlocks and in longer sessions.

## Alternatives considered

- **Sign in through RetroArch's own menu.** Rejected by the owner during review. RetroArch signs in only when content loads. Its failure paths (a wrong password, a network failure, quitting before sign-in) can leave the plain-text password in a saved configuration. On mbedTLS builds, the password would also travel without server authentication.
- **Read the player's own `retroarch.cfg`.** Rejected: this guesses at another installation's configuration, and RAbbitDen does not own that installation.
- **A persistent RetroArch profile owned by RAbbitDen.** RetroArch would keep its own token in a configuration that RAbbitDen preserves between sessions. Not chosen: the token would stay in plain text on disk at rest, while the credential store keeps it protected at rest.
- **Use the Web API key.** Not possible: the Web API key is a different credential and cannot sign an emulator in.
- **A RAbbitDen-native runtime that submits unlocks.** Rejected for now. It would be a much larger protocol integration, which AGENTS.md reserves for a deliberate future decision.

## Consequences

Tracked sessions can supply the observations that #24 and #37 need, while untracked play stays as it is.

- **Password.** It never reaches disk and travels only over certificate-validated TLS.
- **Token.** It is protected at rest in the credential store. In transit, it is only as protected as the qualified RetroArch build's TLS.
- **Protocol scope.** RAbbitDen implements one login request. It handles a RetroAchievements token under the same rules as the Web API key, plus the session rules in point 3.
- **Deferred decisions.** Hardcore, checkpoints and cartridge saves in tracked play remain separate decisions.
- **Log contracts.** Observations depend on RetroArch's log wording, so each qualified RetroArch build needs its own log contract test.

## Sources

- [RetroArch 1.22.2: credentials stay out of overrides](https://github.com/libretro/RetroArch/blob/v1.22.2/configuration.c#L5870-L5883)
- [RetroArch 1.22.2: sign-in callback, failure and expiry handling](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1340-L1475)
- [RetroArch 1.22.2: no username, no client](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1565-L1575)
- [RetroArch 1.22.2: HTTPS host selection](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1591-L1602)
- [RetroArch 1.22.2: sign-in only on content load, and "Load started"](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1617-L1629)
- [RetroArch 1.22.2: the menu only edits credential fields](https://github.com/libretro/RetroArch/blob/v1.22.2/menu/menu_setting.c#L8845-L8853)
- [RetroArch 1.22.2: Hardcore blocks loading save states](https://github.com/libretro/RetroArch/blob/v1.22.2/retroarch.c#L3377-L3387)
- [RetroArch 1.22.2: network memory-write commands](https://github.com/libretro/RetroArch/blob/v1.22.2/command.c#L918-L926)
- [RetroArch 1.22.2: URL and password logging options](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos_client.c#L41-L45)
- [RetroArch 1.22.2: mbedTLS optional certificate verification](https://github.com/libretro/RetroArch/blob/v1.22.2/libretro-common/net/net_socket_ssl_mbed.c#L163-L188)
- `rc_client` in RetroArch 1.22.2:
  - [login failure](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L684)
  - [sign-in success](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L710)
  - [token sign-in](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L834)
  - [first presence ping](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1803)
  - [game loaded and mode](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1807)
  - [subset line only for a bracketed pseudo-hash](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1794-L1812)
  - [all sets loaded from one response](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2257-L2281)
  - [identified game](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2231)
  - [identified game, short form](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2661)
  - [Hardcore-only leaderboards](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L4897-L4903)
  - [repeating presence ping](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L5189)
  - [host line](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L6533)
- [rcheevos v12.5.0: login request and response](https://github.com/RetroAchievements/rcheevos/blob/v12.5.0/src/rapi/rc_api_user.c#L13-L93)
- [RAWeb Connect login: `expired_token` wording and `User` as display name](https://github.com/RetroAchievements/RAWeb/blob/3774658031ce3e9984ee318f63778d43eff4736f/app/Connect/Actions/LoginAction.php#L103-L147)
- [RetroAchievements Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)
- [Integration evidence rules](../../INTEGRATIONS.md)
