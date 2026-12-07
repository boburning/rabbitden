# ADR 0007: Tracked RetroArch sessions with a RAbbitDen-obtained token

- Date: 2026-12-07
- Status: Proposed. The [owner direction of 2026-12-07](https://github.com/boburning/rabbitden/issues/24#issuecomment-7480461370) is to design first and start with Casual. During review, the owner chose that RAbbitDen requests the sign-in token itself. Acceptance of this text and the spike results are still pending.
- Related decisions: D06, D09, D16, RUN-04, RUN-05, RUN-06, RUN-07, WF-05

## Context

Every current RetroArch session in RAbbitDen runs with RetroAchievements tracking off. RAbbitDen writes a private session configuration, saves nothing on exit and ends the session without any sign-in. RAbbitDen therefore cannot observe a signed-in account, a recognized game, loaded sets or an effective mode. Issue #24 depends on those observations, and #37 records tracking-off as the remaining limit of the representative player journey.

The project's guidance constrains any change:

- DECISIONS records that "universal emulator login injection" was not agreed. RUN-04 includes "account handoff" with "no universal automatic login or guessed config manipulation".
- Requested mode, observed mode, game identity, account state, set loading and initialization each need their own evidence (INTEGRATIONS). WF-05 requires an explicit expired-login response before expiry is established, and keeps mismatches latched.
- D16 keeps the remembered mode preference unless the player clearly decides to change it.
- Hardcore follows the official compliance requirements for resume and mode changes.
- AGENTS.md forbids award or leaderboard submission without a deliberately implemented protocol integration. It also forbids passwords or tokens in logs, fixtures, bundles or documentation, and requires original games and saves to be preserved.
- D06 keeps local use independent of any sign-in and rules out telemetry.

RetroArch 1.22.2 behaves as follows:

- **Sign-in**
  - It keeps `cheevos_username`, `cheevos_password` and `cheevos_token` in the main configuration only; configuration overrides never store them.
  - It signs in only when content loads, using the token if one is set and the password otherwise. With no username it logs "Cannot login (no username)" and creates no client. The menu only edits these fields.
  - After a successful sign-in it holds the token in memory and clears the password from memory. When sign-in fails, the password stays in memory, and a configuration save writes it in plain text.
- **What the log reports**
  - `rc_client` logs `Using host: <url>`, `Attempting to log in <username> (with token)`, then `<display name> logged in successfully`.
  - A failure logs only `RetroAchievements login failed: <server message>`. RetroArch treats an expired token and invalid credentials with a token the same way, and logs no result code.
  - `rc_client` logs `Identified game: <id> "<title>" (<hash>)` or `Identified game: <id> (<hash>)`. It then logs `Game <id> loaded, hardcore enabled/disabled`, and `Subset <id> loaded` for each subset.
  - "Game not recognized, pausing hardcore" and "Game load failed" report recognition failures.
  - "Load started, hardcore active/not active" is logged before sign-in. It reflects the configured mode, not the observed mode. Later lines can pause or disable Hardcore.
  - Log lines carry no timestamps.
- **Hardcore behavior:** Hardcore blocks loading save states.
- **Server traffic**
  - `rc_client` starts a server session and sends a rich-presence ping 30 seconds after the game loads, then every 2 minutes. It submits unlocks; in Hardcore only, it also submits leaderboard entries.
  - With the network command interface enabled, RetroArch accepts memory-write commands.
- **Transport**
  - RetroArch uses `https://retroachievements.org` only when built with SSL. Without SSL it uses HTTP.
  - The mbedTLS backend requests certificate verification as optional and ignores the result, so it does not authenticate the server. The BearSSL backend validates against trust anchors.

## Decision (proposed)

1. **A separate session kind.** Tracked play is an explicit session kind for a qualified Windows x64 RetroArch build. Temporary play stays the default and keeps tracking off, and checkpoint and cartridge-save sessions are unchanged. Linux tracked sessions need their own evidence before they are offered.

2. **RAbbitDen obtains the token.** Tracked play uses a RetroArch-specific account handoff (RUN-04). It is not universal emulator login injection: the player opts in, RAbbitDen writes only a private configuration that it owns, and every further emulator needs its own decision.
   - **Setup:** in RAbbitDen, the player enters their RetroAchievements username and password in a setup dialog. RAbbitDen sends one login request to RetroAchievements over its own certificate-validating TLS stack. The request uses rcheevos' own `rc_api_init_login_request` from the same v12.5.0 release that RAbbitDen already vendors for hashing; the vendored subset gains that file. It is not a hand-written protocol.
   - **Password handling:** the password stays only in memory. It is cleared after the request and is never written to disk, logged, or passed to RetroArch.
   - **Account binding:** RAbbitDen keeps the returned token only if the response's account matches the selected profile. It then stores the username and token pair in the operating-system credential store for the current channel, bound to that profile's ULID. The player can remove it at any time.
   - **Scope of the integration:** this login request is the only protocol call RAbbitDen implements. RAbbitDen submits nothing.

3. **Tracked-session configuration.** Each tracked session writes the stored pair only into its private session configuration. A tracked launch is refused when the selected profile differs from the profile bound to the stored pair. The configuration sets:
   - `cheevos_enable = "true"`, `cheevos_hardcore_mode_enable = "false"`, `cheevos_test_unofficial = "false"` and `cheevos_start_active = "false"`;
   - `config_save_on_exit = "false"` and `log_to_file = "false"`;
   - `network_cmd_enable = "false"`;
   - an empty `cheevos_custom_host`;
   - a disabled menu.

   The token-bearing configuration has these lifecycle rules:
   - The existing Windows recovery reclaims it from an abandoned session before any other work. This applies after a RAbbitDen crash or kill, as well as after a job-object kill or a normal exit.
   - If the spike shows that RetroArch never re-reads the configuration, the session deletes it right after RetroArch has read it.
   - Session workspaces stay out of backups and diagnostic exports.
   - RAbbitDen clears token buffers in its own memory after use. A crash dump of RetroArch or RAbbitDen can still contain the token, and this ADR accepts that risk.

4. **Transport qualification.** RetroArch sends the token in every tracked session over its own TLS stack, so the qualified build's SSL backend decides whether the token is protected in transit.
   - **Validating backend required:** a build qualifies only when the spike shows that its backend validates server certificates, recorded against the build's binary hash.
   - **Non-validating backend:** if the qualified official build uses the non-validating mbedTLS backend, tracked play stays unavailable unless the owner explicitly accepts that the token travels without server authentication. The password never travels through RetroArch in either case.
   - **Host line:** `Using host: https://retroachievements.org` is confirming evidence after the fact, not a gate. If it is missing or not `https`, RAbbitDen drops the stored pair and requires setup again.

5. **Submission by the emulator.** In a tracked session, RetroArch's own `rc_client` starts a server session, sends presence pings, submits unlocks and, in Hardcore only, submits leaderboard entries. RAbbitDen sends nothing during the session and does not change achievement logic. This traffic happens only in the player's own tracked play, so it is not telemetry.

   Accepting this ADR updates the policy text in the same change, with the normative-policy review AGENTS.md requires:
   - AGENTS.md names RAbbitDen's token login request and a qualified external emulator's own RetroAchievements client, in an explicitly tracked session, as permitted;
   - INTEGRATIONS.md is updated where it discusses achievement-submitting clients, emulator password injection and credentials.

6. **Separate observations from the session log.**
   - **Sign-in.** The `logged in successfully` line establishes success.
   - **Credential rejection.** A login failure while a token is set becomes the state "token rejected: set up again". It is neither expiry nor a transport failure. A new setup followed by a successful sign-in clears it (RUN-07). Expiry stays unverified until a real expiry is observed and its wording recorded. A transport failure never implies expiry or rejection.
   - **Account.** The binding in point 2 is the account check. Comparing the logged display name with the selected profile only confirms it. A mismatch or a changed display name gives a safe "unconfirmed" result. The receipt records the bound ULID as selected, not observed.
   - **Game.** The `Identified game` line supplies the game ID and RetroAchievements hash, which must match the prepared copy. A wrong-game or unrecognized observation latches until matching evidence from a new session clears it (WF-05). It never writes a checkpoint into the selected game's plan.
   - **Sets.** `Game <id> loaded` establishes the core set, and `Subset <id> loaded` lines establish subsets. Requested sets stay separate from loaded sets (RUN-05).
   - **Mode.** `Game <id> loaded, hardcore …` gives the observed mode, and later pause or disable lines update it. `Load started` gives only the configured mode.
   - **Time.** Log lines carry no source time, so observations record their receipt time and mark the source time as unavailable.
   - **Log volume.** The session must not lose late observations to the current 128 KiB stderr capture limit. The spike measures log volume, and the capture is resized or streamed if needed.
   - **Raw logs.** Raw logs are never retained beyond parsing. Receipts never contain the username, display name or token.

7. **Casual and saves.** In the first implementation, a tracked session requests Casual. The pre-launch view shows Casual as a session-only requested mode and does not change the remembered preference (D16). The observed mode is reported separately. Tracked sessions start fresh and keep cartridge saves temporary. They load and record no cartridge saves, checkpoints or save states. Hardcore needs its own compliance review before any request: Hardcore blocks save states, so RAbbitDen checkpoints cannot continue a Hardcore session, and resume and mode-change rules apply. RAbbitDen never switches modes during a session.

8. **A spike before implementation.** One bounded native spike runs on Windows with the owner's account.
   - **Authorization:** before it starts, the owner authorizes its side effects on the real account: a server session, rich presence, "recently played" and possible Casual unlocks.
   - **Setup:** the spike uses a fresh, dedicated RetroArch 1.22.2 extraction, not the shared test installation. It obtains the token through a minimal harness that sends the same login request with certificate validation and holds the password only in memory.
   - **What it establishes:**
     1. **TLS backend.** The spike identifies the qualified build's SSL backend and records whether it validates certificates.
     2. **Recognized game.** A Casual session with the player's own prepared DINOPREHÍS! English copy (RetroAchievements hash `7936b12937a175abb39e199c9feed508`, game 30164) shows the host, sign-in, `Identified game`, `Game … loaded` and any `Subset` lines.
     3. **Unrecognized file.** A run with an unrecognized file shows "Game not recognized".
     4. **Failure wording.** A deliberately invalid token and a network-blocked run each record their exact failure wording.
     5. **Token rotation.** The spike records whether signing in with the token returns the same token. A rotated token would make the stored pair stale.
     6. **Log volume.** It measures log volume over a realistic session length against the capture limit.
     7. **Leftover secrets.** After a normal exit, a job-object kill, and a RAbbitDen kill followed by a restart, a file scan finds no token, username or password in:
        - the stage and the dedicated installation, including `retroarch.cfg` and the achievement cache and badge files;
        - `%APPDATA%`, `%TEMP%` and `%LOCALAPPDATA%\CrashDumps`.
     8. **Cleanup.** The stored pair and the dedicated installation are removed.

   Implementation starts only after the owner accepts this ADR, with the spike results attached.

## Alternatives considered

- **Sign in through RetroArch's own menu.** Rejected by the owner during review. RetroArch signs in only when content loads. In its failure paths (wrong password, network failure, quitting before sign-in) a saved configuration holds the plain-text password. On mbedTLS builds the password would travel without server authentication.
- **Read the player's own `retroarch.cfg`.** Rejected: this guesses at another installation's configuration, and RAbbitDen does not own that installation.
- **A persistent RetroArch profile owned by RAbbitDen.** RetroArch would keep its own token in a configuration that RAbbitDen preserves between sessions. Not chosen: the token would stay in plain text on disk at rest. The credential store keeps it protected at rest.
- **Use the Web API key.** Not possible: the Web API key is a different credential and cannot sign an emulator in.
- **A RAbbitDen-native runtime that submits unlocks.** Rejected for now: that would be a much larger protocol integration, which AGENTS.md reserves for a deliberate future decision.

## Consequences

Tracked sessions can supply the observations that #24 and #37 need, while untracked play stays as it is. The password never reaches disk and travels only over certificate-validated TLS. The token is protected at rest in the credential store and in transit only as well as the qualified RetroArch build allows. RAbbitDen implements one login request and handles a RetroAchievements token under the same rules as the Web API key, plus the session rules in point 3. Hardcore, checkpoints and cartridge saves in tracked play remain separate decisions. Observations depend on RetroArch's log wording, so each qualified RetroArch build needs its own log contract test.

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
  - [sign-in success](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L710)
  - [token sign-in](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L834)
  - [first presence ping](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1803)
  - [game loaded and mode](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1807)
  - [subset loaded](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1812)
  - [identified game](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2231)
  - [identified game, short form](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2661)
  - [Hardcore-only leaderboards](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L4897-L4903)
  - [repeating presence ping](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L5189)
  - [host line](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L6533)
- [RetroAchievements Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)
- [Integration evidence rules](../../INTEGRATIONS.md)
