# ADR 0007: Tracked RetroArch sessions through the emulator's own sign-in

- Date: 2026-12-07
- Status: Proposed. The [owner direction of 2026-12-07](https://github.com/boburning/rabbitden/issues/24#issuecomment-7480461370) is to design first and start with Casual. Acceptance of this text and the spike results are still pending.
- Related decisions: D06, D09, D16, RUN-04, RUN-06, RUN-07, WF-05

## Context

Every current RetroArch session in RAbbitDen runs with RetroAchievements tracking off. RAbbitDen writes a private session configuration, saves nothing on exit and ends the session without any sign-in. RAbbitDen therefore cannot observe a signed-in account, a recognized game, a loaded set or an effective mode. Issue #24 depends on those observations, and #37 records tracking-off as the remaining limit of the representative player journey.

The project's guidance constrains any change:

- DECISIONS excludes "universal emulator login injection". RUN-04 includes "account handoff" with "no universal automatic login or guessed config manipulation".
- Requested mode, observed mode, game identity, account state, set loading and initialization each need their own evidence (INTEGRATIONS). Under WF-05, only an explicit expired-login response establishes expiry, and mismatches stay latched.
- D16 keeps the remembered mode preference unless the player clearly decides to change it.
- Hardcore follows the official compliance requirements for resume and mode changes.
- AGENTS.md forbids award or leaderboard submission without a deliberately implemented protocol integration, and forbids passwords or tokens in logs, fixtures, bundles or documentation.
- D06 keeps local use independent of any sign-in and rules out telemetry.

RetroArch 1.22.2 behaves as follows:

- **Credentials and sign-in**
  - It keeps `cheevos_username`, `cheevos_password` and `cheevos_token` in the main configuration only. Configuration overrides never store them.
  - It signs in only when content loads, using the token if one is set and the password otherwise. The menu only edits these fields.
  - After a successful sign-in it holds the token in memory and clears the password from memory. The token reaches disk only if RetroArch saves its configuration.
- **What the log reports**
  - The `rc_client` library logs `Attempting to log in <username> (with token)`, then `<display name> logged in successfully`.
  - A failure logs `RetroAchievements login failed: <server message>`. RetroArch distinguishes an expired token by result code, not by fixed log text. It also treats invalid credentials as expired when a token is present.
  - `rc_client` logs `Identified game: <id> "<title>" (<hash>)`, then `Game <id> loaded, hardcore enabled/disabled`.
  - "Game not recognized, pausing hardcore" and "Game load failed" report recognition failures.
  - "Load started, hardcore active/not active" is logged before sign-in. It reflects the configured mode, not the observed mode.
- **Hardcore behavior**
  - Hardcore blocks loading save states.
  - Later lines can pause or disable Hardcore during a session.
- **Submission and transport**
  - RetroArch's `rc_client` starts a server session, sends rich-presence pings about every 30 seconds and submits unlocks. In Hardcore only, it also submits leaderboard entries.
  - It uses `https://retroachievements.org` only when built with SSL. Without SSL it uses HTTP and sends the token unencrypted.
  - The log lines carry no timestamps.

## Decision (proposed)

1. **A separate session kind.** Tracked play is an explicit session kind for a qualified Windows x64 RetroArch build. Temporary play stays the default and keeps tracking off. Checkpoint and cartridge-save sessions are unchanged. Linux tracked sessions need their own evidence before they are offered.

2. **A RetroArch-specific account handoff.** This is RUN-04's "account handoff" for one qualified emulator build. It is not universal emulator login injection, because:
   - the player opts in;
   - RAbbitDen never handles the password;
   - RAbbitDen writes only a private configuration that it owns;
   - every further emulator needs its own decision.

   The handoff works as follows:
   - **Setup session.** The player starts a tracked setup session. It loads a known RetroAchievements-recognized game, so setup is itself a tracked session. RetroArch's menu is available, and the player enters their username and password there.
   - **Saving the token.** After sign-in, the setup configuration is saved so that RetroArch writes the token.
   - **Reading the token.** RAbbitDen reads only `cheevos_username` and `cheevos_token` from the saved setup configuration. It never reads the password field. Setup fails if `cheevos_password` is still set.
   - **Cleanup.** The setup workspace is deleted in every outcome, including failure and cancellation.
   - **Storage.** RAbbitDen stores the username and token pair in the operating-system credential store for the current channel, as it does for the Web API key. The player can remove it at any time.

3. **Tracked-session configuration.** Each tracked session writes the stored pair only into its private session configuration. That configuration also sets:
   - `config_save_on_exit = "false"`;
   - an empty `cheevos_custom_host`;
   - `log_to_file = "false"`;
   - `cheevos_hardcore_mode_enable = "false"`.

   A build qualifies only if it uses HTTPS (built with SSL) and does not log URLs or passwords. The session observes the HTTPS host line before trusting it.

   The token-bearing configuration has these lifecycle rules:
   - The existing Windows recovery reclaims it from an abandoned session before any other work. This covers a RAbbitDen crash or kill, as well as a job-object kill and a normal exit.
   - If the spike shows that RetroArch never re-reads the configuration, the session deletes it right after RetroArch has read it.
   - Session workspaces stay out of backups and diagnostic exports.
   - RAbbitDen clears token buffers in its own memory after use. A crash dump of RetroArch or RAbbitDen can still contain the token, and this ADR accepts that risk.

4. **RetroArch's own client submits.** In a tracked session, RetroArch's `rc_client` starts a server session, sends presence pings, submits unlocks and, in Hardcore only, submits leaderboard entries. RAbbitDen sends nothing to RetroAchievements and does not change achievement logic. RetroAchievements traffic happens only in the player's own tracked play; it is not telemetry. On acceptance, a one-line change to AGENTS.md names a qualified external emulator's own RetroAchievements client, in an explicitly tracked session, as a permitted submitter. That change gets the normative-policy review AGENTS.md requires.

5. **Separate observations from the session log.** RAbbitDen derives each observation separately:
   - **Sign-in.** The `logged in successfully` line establishes success.
   - **Expiry.** Expiry is latched as "sign-in required" only on the explicit failure wording that the spike records for an expired token. Any other failure stays "sign-in failed" or "unknown". A transport failure never implies expiry.
   - **Account.** The logged display name is compared locally with the selected profile's display name. A mismatch or an unknown result stays unconfirmed and latches until matching evidence from a new session clears it. The receipt records the selected account's ULID as selected, not observed.
   - **Game.** The `Identified game` line supplies the game ID and RetroAchievements hash, which must match the prepared copy. A wrong-game or unrecognized observation never writes a checkpoint into the selected game's plan.
   - **Mode.** `Game <id> loaded, hardcore …` gives the observed mode. Later pause or disable lines update it. `Load started` gives only the configured mode.
   - **Time.** Log lines carry no source time. Observations record their receipt time and mark the source time as unavailable.
   - **Log volume.** The session must not lose late observations to the current 128 KiB stderr capture limit. The spike measures log volume, and the capture is resized or streamed if needed.
   - **Raw logs.** Raw logs are never retained beyond parsing, and receipts never contain the username, display name or token.

6. **Casual first.** In the first implementation, a tracked session requests Casual. The pre-launch view shows Casual as a session-only requested mode, and it does not change the remembered preference (D16). The observed mode is reported separately. Hardcore needs its own compliance review before any request: Hardcore blocks save states, so RAbbitDen checkpoints cannot continue a Hardcore session, and resume and mode-change rules apply. RAbbitDen never switches modes during a session.

7. **A spike before implementation.** One bounded native spike runs on Windows with the owner's account. Before it starts, the owner authorizes its side effects on the real account: a server session, rich presence, "recently played", and possible Casual unlocks. The spike uses a fresh, dedicated RetroArch 1.22.2 extraction, not the shared test installation. It establishes:
   1. **Setup.** The acquisition path from point 2 works, and `cheevos_password` is empty afterward.
   2. **Recognized game.** A Casual session with the DINOPREHÍS! English copy (RetroAchievements hash `7936b12937a175abb39e199c9feed508`, game 30164) shows the sign-in, `Identified game`, `Game … loaded` and HTTPS host lines.
   3. **Unrecognized file.** A run with an unrecognized file shows "Game not recognized".
   4. **Failure wording.** A run with a deliberately invalid token and a run with the network blocked show the exact failure wording for each case.
   5. **Token rotation.** It records whether signing in with the token returns the same token. A rotated token would make the stored pair stale.
   6. **Log volume.** It measures log volume over a realistic session length against the capture limit.
   7. **Leftover secrets.** After a normal exit, a job-object kill, and a RAbbitDen kill followed by a restart, a file scan of the whole stage and the dedicated installation finds no token, username or password. The scan includes `retroarch.cfg` and the achievement cache and badge files.
   8. **Cleanup.** The stored pair and the dedicated installation are removed.

   Implementation starts only after the owner accepts this ADR, with the spike results attached.

## Alternatives considered

- **Read the player's own `retroarch.cfg`.** Rejected: this guesses at another installation's configuration, and RAbbitDen does not own that installation.
- **A persistent RetroArch profile owned by RAbbitDen.** RetroArch would keep its own token in a configuration that RAbbitDen preserves between sessions, so RAbbitDen would never read the token. This is not chosen, because the token would stay in plain text on disk at rest. The credential store keeps it encrypted at rest, at the cost of RAbbitDen handling the token.
- **Sign in during every session.** Rejected: the player would type a password every time, and normal sessions run without a menu.
- **Use the Web API key.** Not possible: the Web API key is a different credential and cannot sign an emulator in.
- **A RAbbitDen-native runtime that submits unlocks.** Rejected for now: that would be a new protocol integration, which AGENTS.md reserves for a deliberate future decision.

## Consequences

Tracked sessions can supply the observations that #24 and #37 need, while untracked play stays as it is. The player keeps control of the emulator sign-in and can revoke it. RAbbitDen handles a RetroAchievements token, which needs the same handling rules as the Web API key, along with the session-configuration rules in point 3. Hardcore and checkpoint continuation remain separate decisions. Observations depend on RetroArch's log wording, so each qualified RetroArch build needs its own log contract test.

## Sources

- [RetroArch 1.22.2: credentials stay out of overrides](https://github.com/libretro/RetroArch/blob/v1.22.2/configuration.c#L5870-L5883)
- [RetroArch 1.22.2: sign-in callback, failure and expiry handling](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1340-L1475)
- [RetroArch 1.22.2: HTTPS host selection](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1590-L1597)
- [RetroArch 1.22.2: sign-in only on content load, and "Load started"](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1617-L1629)
- [RetroArch 1.22.2: Hardcore blocks loading save states](https://github.com/libretro/RetroArch/blob/v1.22.2/retroarch.c#L3377-L3387)
- [RetroArch 1.22.2: URL and password logging options](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos_client.c#L41-L45)
- `rc_client` in RetroArch 1.22.2:
  - [sign-in success](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L710)
  - [token sign-in](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L834)
  - [game loaded and mode](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L1807)
  - [identified game](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L2231)
  - [Hardcore-only leaderboards](https://github.com/libretro/RetroArch/blob/v1.22.2/deps/rcheevos/src/rc_client.c#L4897)
- [RetroAchievements Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)
- [Integration evidence rules](../../INTEGRATIONS.md)
