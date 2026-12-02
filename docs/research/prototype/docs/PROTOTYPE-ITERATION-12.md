# Iteration 12 — community and creator visual previews

## Scope

The approved community and documentation recommendations are implemented as a visual extension of the existing launcher. The work emphasizes populated screens, readable comparisons and meaningful sample interactions. The entry point remains [`dist/index.html`](../dist/index.html). This iteration adds no new native integration, backend service or unit tests.

The four new implementation pairs are `community.js/css`, `notification-studio.js/css`, `game-insights.js/css` and `studio-followthrough.js/css`, with entry-point, shell, navigation, command, companion, game, player, Play hub and Studio wiring. Existing artwork, game identities, authored achievement examples, sample milestones and local creator drafts are reused where relevant.

## Feature coverage and entry points

| Experience | Entry | Delivered preview |
| --- | --- | --- |
| Friends and common games | `#community/friends` | Three illustrative people, name search, follow toggles, shared-game selection, five achievement comparison filters, deliberate spoiler reveal and pins into the existing personal goal list. |
| Score challenges | `#community/challenges` | Three sample boards; personal-best, friend and top-100 targets; nearby/friend/global tables; start, cancel, submit and confirm states; a target shown in the Demo session companion. |
| Play together | `#community/together` | Local/online session choice, player-slot swap, requested Casual/Hardcore mode, account and controller context, matching-copy rehearsal, four preparation checks, illustrative multiplayer restrictions, a prepared receipt and text-note download. |
| Trophy shelf | `#community/trophies` | Existing sample Beaten, Completed and Mastered history, milestone filters, selected-award detail and reversible favorite-showcase selection. |
| Notification Studio | `#play/notifications` | Quiet story play, Achievement hunt and Leaderboard session presets; four event previews; placement/size controls; name, description, badge, sound-preference, challenge, measured-progress and leaderboard display controls. |
| Recording rehearsal and low-pressure display | Notification Studio, below the main preview | Safe/dialogue-area overlay, selected-edge conflict and relocation, four-area review receipt, percentage/rank/rarity display choices and browser profile saving. |
| Versions and subset preferences | A game → Sets & Files | Current copy, supported-translation, quality-of-life-fix and related-edition examples; language, revision, sets, preparation and save-portability comparison; account default/per-game choices that can be applied to the existing local run selection. |
| Set changes and proposals | `#play/updates`; game → Progress entry | A labeled Chrono Trigger released/proposed revision comparison, affected-goal explanations, deliberate title reveal, preserved-plan review and proposal-following states. |
| Achievement community context | A game → Achievements → select an objective | Spoiler-controlled authored hint, Save to my plan, illustrative open-report context, support handoff and example credits. |
| Contributor roles | A game → Overview | Design, logic, artwork, and testing/writing roles with an official contributor-page handoff. |
| Development and requests | Discover | Requested, in-development and released scenarios, stage filters, local preview follows, a sample request allowance and an explicit distinction between following and official set requests. |
| Creator attention | Creator Studio → Project overview | Five example attention tasks associated with local projects; progress-update and handoff-note drafts; review states, relevant section navigation and progress-update download. |
| Memory-note review | Creator Studio → Memory lab | Existing notes and direct achievement-address references, links back to definitions, illustrated leaderboard/Rich Presence relationships and three editable completeness-review scenarios. |
| Player-facing release | Creator Studio → Review & release | Local achievement inclusion, move-earlier/later ordering, release summary, player preview, prepared handoff, text download and official management link. |
| Leaderboard change impact | Creator Studio → Leaderboards | Calculation, new-concept, restriction and replacement scenarios; before/after sample results; original-condition checklist; editable explanation and download. |
| Set-wide maintenance | Creator Studio → Maintenance | Five review areas, illustrative repair map, refactor/maintainership packet modes, open-question treatment, prepared packet and text download. |

Friends & challenges adds one main navigation destination with four local views. Home and Play hub's Continue view expose its compact entry; game Overview links to comparison and challenges, and Achievements links to the trophy shelf. Notification Studio is reachable from Settings, Emulators, Ready to Play and the command palette. Other additions remain within existing destinations. `#community/together` is multiplayer preparation; the existing `#play/together` remains the separate Play-alongs collection workflow.

## What the interactions change

### Page-memory previews

Community follows, selected people/games, comparison filters, score targets and attempts, multiplayer preparation and showcase selections are held in the loaded page. A pinned score target appears in the existing **Demo session** companion and is distinct from a persistent achievement goal. Finishing and confirming a sample attempt changes its presentation only; sample/official progress and existing leaderboard values are not credited by that action.

Version alternatives, account-default/per-game preference models, revision review/follow state, tip disclosure and development watches are also page-memory examples. The version list supplies a comparison design, not verified files or patches for each game. The set-change briefing is a shared Chrono Trigger scenario; its proposed revision has no effect on the current run. Development deadlines and the request allowance are authored samples, not live claims or account limits.

Creator follow-through state is keyed to each local project for the lifetime of the page. Queue tasks, deadlines, reporter activity, leaderboard effects and repair examples are illustrative. Its text downloads are functional draft exports; the saved project, native sources, evidence and official records retain their existing owners. Preparing a release preview changes neither the project's achievement order nor official inclusion. Preparing a memory-note explanation leaves the original saved note intact. Incomplete maintenance packets remain exportable with unreviewed areas labeled as open questions.

### Explicit handoffs to existing local state

Three new actions intentionally use existing persistence paths:

- **Pin in Friends comparison** adds or removes an authored achievement in the existing local pinned-goal list.
- **Save to my plan** appends a short authored hint to that objective's existing My notes field and avoids adding the same text repeatedly.
- **Use these selections** applies the preview's subset choices to the existing local run-selection model. File requirements, emulator capability and actual loaded sets remain separate checks below it.

Memory-note dependency review derives direct address references from the local project's Core/Alt achievement operands and opens those definitions. It does not analyze native syntax or establish semantic correctness. The leaderboard and Rich Presence cross-references are explicitly illustrated examples. Release preview reads the selected project's actual local titles, descriptions, points, types and identity, while the proposed presentation remains separate.

### Saved notification configuration

**Save profile** stores a single Notification Studio preview configuration under its browser-local key. Presets, emulator/device labels, scope choices and display preferences are saved together. Game/device scope controls demonstrate intended preference ownership; they do not create multiple live scoped profiles, configure an emulator, change RA settings or synchronize devices. **Reset this preview** restores the visible defaults; saving then replaces the stored profile.

The sound switch is a silent visual preference; no audio is played. Percentage/rank/rarity options hide explicitly marked elements in the new views and selected existing game progress regions. They do not rewrite earned history, change tracking or remove every statistic across the older prototype. Recording rehearsal records the user's four checks against the layout example; it does not capture video or validate OBS/emulator output.

No follow, draft preparation or download contacts another person, submits a message, connects netplay, grants account credit, changes official requests/claims or publishes a set. Official links remain external handoffs. The iteration-10 local helper is a separate existing implementation and was not revalidated by this work.

## Verification and review

The supplied [verification record](../.impeccable/review/audit-v12/verification.md) lists **22 inspected images**: fifteen desktop full pages and seven **390 × 844 responsive iframe** captures with a **375px app content width**. Some phone captures intentionally show a named panel below the opening viewport. These are browser layout observations, not physical-device evidence.

The implementation walkthrough corrected an insight action-prefix mismatch and a Friends grid minimum-width issue in one batch. Its confirmation records equal root scroll/client widths of 375px for Friends, Play together, subset preferences, Studio and revision briefing. Recorded interactions include a score-target pin and active attempt, a prepared creator update, Bonus subset selection, a revealed and saved hint, report context and a proposed-revision scenario.

The lightweight checks report **14 syntax-clean new/modified JavaScript modules**, a clean `git diff --check`, and a bounded console sample with extension-owned metadata errors only. No unit tests were written or run. These checks do not establish exhaustive keyboard/accessibility behavior, motion quality, every state combination, physical input support or native/service correctness.

The one [detector run](../.impeccable/review/audit-v12/detector.json) spans 19 changed UI targets and contains **107 advisories and zero primary findings**: 57 color, nine radius, 40 type-ramp and one thin-border/wide-shadow observation. The border/shadow item points to the incumbent shell. Findings are review inputs, not automatic permission to change the visual system or a release verdict.

The [fresh independent review](../.impeccable/review/audit-v12/review.md) returned **ship**, with **no material fixes** at the iteration-12 extension scope. It opened all 22 captures and sampled the four new module/style pairs and integration. It assessed the retained advisories against the visible extension and incumbent system without requiring a broad token rewrite. The compact Home entry was checked in source; Home's rendered result is outside this capture packet. The review did not re-execute supplied interaction observations, open a new browser, run tests or rerun the detector. The documentation pass inspected source and evidence records without repeating the visual walkthrough. Publication is a separate final operation.

## Design continuity

This is an ordinary extension of the incumbent Operate/Read world and seed `dda2a989`. Charcoal task surfaces, gold actions/selections/focus, blue links, semantic status text and contained existing game covers remain the shared language. The Notification Studio preview uses the existing Chrono Trigger scene. Dense task regions stack on narrow screens, while tables and selection rails scroll within their own regions.

[`DESIGN.md`](../DESIGN.md), the [design sidecar](../.impeccable/design.json) and [artwork provenance](../dist/assets/asset-sources.json) remain unchanged. Local literal colors, intermediate type sizes and radius variations are recorded as advisory drift; they are not new normative tokens. Notification-preview elevation is limited to the popup and its entry animation, not resting work panels. Historical tab/mode examples in the design prose remain historical and were not broadly rewritten. No new raster assets or visual identity were introduced. The [documentation record](../.impeccable/review/audit-v12/documentation.md) records the files and rules checked.
