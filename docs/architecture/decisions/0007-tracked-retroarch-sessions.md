# ADR 0007: Tracked RetroArch sessions through the emulator's own sign-in

- Date: 2026-12-07
- Status: Proposed. The owner agreed on 2026-12-07 to design this first and start with Casual. Acceptance of this text and the spike results are still pending.
- Related decisions: D06, D09, D16, RUN-04, RUN-06, RUN-07, WF-05

## Context

Every current RetroArch session in RAbbitDen runs with RetroAchievements tracking off. RAbbitDen writes a private session configuration, and the session ends without any sign-in. That keeps sessions safe and repeatable. It also means RAbbitDen cannot observe a signed-in account, a recognized game, a loaded set or an effective mode. Issue #24 depends on those observations, and #37 records tracking-off as the remaining limit of the representative player journey.

The project's guidance constrains any change:

- No universal emulator login injection, and no guessed configuration changes (DECISIONS, RUN-04). RUN-04 does include an emulator-specific account handoff.
- Requested mode, observed mode, game identity, account state, set loading and initialization each need their own evidence (INTEGRATIONS).
- Hardcore follows the official compliance requirements for resume and mode changes.
- AGENTS.md forbids award or leaderboard submission without a deliberately implemented protocol integration.
- Passwords and tokens never appear in logs, fixtures, bundles or documentation.

RetroArch 1.22.2 behaves as follows:

- It keeps `cheevos_username`, `cheevos_password` and `cheevos_token` in the main configuration only. Configuration overrides never store them.
- After a successful sign-in it keeps a token, and it reports when that token expires.
- Its log records sign-in success, token expiry, "Game not recognized, pausing hardcore", "Game load failed", and "Load started, hardcore active/not active". The sign-in message includes the username.
- Its own rcheevos client evaluates achievements and submits unlocks to RetroAchievements.

## Decision (proposed)

1. **A separate session kind.** Tracked play is an explicit session kind for a qualified RetroArch profile. Temporary play stays the default and keeps tracking off. Checkpoint and cartridge-save sessions are unchanged.
2. **The player signs in inside RetroArch.** RAbbitDen never asks for, receives or stores the RetroAchievements password.
   - **Setup:** the player opens a RetroArch-specific setup session that RAbbitDen launches with the menu available and signs in there.
   - **Token storage:** RAbbitDen stores the resulting username and token pair in the operating-system credential store for the current channel, as it does for the Web API key.
   - **Session use:** each tracked session writes the pair only into that session's private configuration. The configuration is removed with the session.
   - **Removal:** the player can remove the stored pair at any time.
3. **RetroArch's rcheevos client submits unlocks.** RAbbitDen sends nothing to RetroAchievements and does not change achievement logic. For tracked sessions, this ADR names RetroArch's runtime as the deliberately implemented protocol integration that AGENTS.md requires. Owner acceptance of this point is required.
4. **Observations stay separate.** RAbbitDen derives the following from the session log:
   - sign-in success, token expiry or failure;
   - whether the account matches the selected profile, compared locally;
   - game recognized, not recognized, or load failed, with the game ID if RetroArch reports it;
   - Hardcore active or not active;
   - set loading.

   Each observation keeps its source time and receipt time. Raw logs stay in the session and are never retained. Receipts store derived states and the selected account's ULID, never the username or token. A token-expiry observation latches "sign-in required" until a later successful sign-in. A transport failure never implies expiry.

5. **Casual first.** The first implementation requests Casual and reports the observed mode separately. Hardcore needs its own compliance review before any request: Hardcore prevents loading save states, so RAbbitDen checkpoints cannot continue a Hardcore session, and resume and mode-change rules apply. RAbbitDen never switches modes during a session.
6. **Spike before implementation.** One bounded native spike runs on Windows with the owner's account:
   - **Setup:** a fresh, dedicated RetroArch 1.22.2 extraction, not the shared test installation. The owner signs in within RetroArch.
   - **Session:** a Casual session with the publisher's DINOPREHIS! cartridge (game 30164).
   - **Record:** which log lines appear, whether the game ID and set loading are reported, where RetroArch writes the token, and that no token or username reaches a receipt, log or repository file.
   - **Cleanup:** the token and the dedicated installation are removed.

   Implementation starts only after the owner accepts this ADR, with the spike results attached.

## Alternatives considered

- **Read the player's own `retroarch.cfg`.** Rejected: this guesses at another installation's configuration, and RAbbitDen does not own that installation.
- **Sign in during every session.** Rejected: the player would type a password every time, and RAbbitDen sessions run without a menu.
- **Use the Web API key.** Not possible: the Web API key is a different credential and does not sign an emulator in.
- **A RAbbitDen-native runtime that submits unlocks.** Rejected for now: that would be a new protocol integration, which AGENTS.md reserves for a deliberate future decision.

## Consequences

Tracked sessions can give #24 and #37 the observations they need, while untracked play stays as it is. The player keeps control of the emulator sign-in and can revoke it. RAbbitDen handles a token-equivalent secret, which needs the same handling rules as the Web API key. Hardcore and checkpoint continuation remain separate decisions. The observations depend on RetroArch's log wording, so each qualified RetroArch build needs its own log contract test.

## Sources

- [RetroArch 1.22.2: credentials stay out of overrides](https://github.com/libretro/RetroArch/blob/v1.22.2/configuration.c#L5870-L5883)
- [RetroArch 1.22.2: sign-in and game-load reporting](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1360-L1475)
- [RetroArch 1.22.2: "Load started" Hardcore state](https://github.com/libretro/RetroArch/blob/v1.22.2/cheevos/cheevos.c#L1617)
- [RetroAchievements Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html)
- [Integration evidence rules](../../INTEGRATIONS.md)
