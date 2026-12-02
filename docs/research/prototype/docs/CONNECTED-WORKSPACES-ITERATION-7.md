# RetroAchievements Hub — connected workspaces, iteration 7

## Scope and status

Iteration 7 makes the existing prototype easier to enter and resume. Home brings current player and creator work together, Creator Studio opens with the selected project's next action, and URLs retain the destination within the deeper workspaces. This is an ordinary extension of the existing RetroAchievements charcoal/gold/blue interface, incumbent seed `dda2a989`; it introduces no replacement visual world, generated comp or new imagery.

The independent [finish review](../.impeccable/review/audit-v7/finish-review.md) returned **ship** with **no material fixes** for this declared extension. The [verification record](../.impeccable/review/audit-v7/verification.md) and [documentation record](../.impeccable/review/audit-v7/documentation.md) describe the evidence and limits. This report records prepared source; publication remains a separate pending step.

## Home reflects current local work

Home (`#home`) is the default entry. It replaces the old fixed Library feature with a game drawn from the actual local collection, its confirmed sample progress and a written readiness explanation. A locally selected game takes priority; otherwise the model considers the active session, ready Play next/favorite choices, other ready games and the remaining collection. The choice persists without changing game-domain records.

Readiness comes from the existing launch models. File identity, a set's existence, copy repair, emulator setup, offline preparation/restoration, another active session and runtime checks remain separate facts. A file labeled ready is not silently treated as an initialized session. The feature's action points to the relevant existing review or recovery flow. Requested Casual/Hardcore mode stays distinct from what a session has confirmed.

The opening layout retains recognizable game art and the goal rail. Pinned goals take precedence over suggestions; goals for removed or unsuitable entries do not fill the list. Goal rows open the game's Achievements tab. Home shows confirmed sample totals, while direct-session and offline awards awaiting confirmation appear as pending work.

**Pick up where you left off** derives its rows from the current session, direct/offline queues, restoration state, running/paused/failed repair work, unresolved copy or launch checks and unread Inbox updates. The actions open the existing owners of that work. There is a useful empty state when none remains. The creator region names the selected local project and its current next task.

**Start here** provides Play a game, Fix a game and Create a set. Hide/Show Start here is reversible and persists locally. Library keeps search, system/readiness filters, favorites, Play next, grid/list/focus controls and collection management. This separates a useful starting point from detailed collection controls without removing existing tools.

In the observed desktop journey, selecting Pokémon Crystal changed the feature to **Compare versions**. Selecting the existing compatible sample copy changed it to **Ready for launch review** and reduced the repair summary from four games to three. Both modeled copies remained preserved. Those numbers describe the inspected browser state, not a fixed initial state or a real ROM verification.

## Creator Studio begins with the project

**Project overview** is Studio's default entry. Its summary reads the active project's scope, content map, achievement outline, fixture records, native observations, external-review records and maintenance cases. Reading the overview does not create evidence, update project timestamps or schedule a draft save. Normalizing lifecycle checks operate on a clone for this summary.

The overview proposes a next action and keeps distinct evidence categories visible:

| Area | What the overview explains |
| --- | --- |
| Scope and outline | Missing game, purpose, audience or version scope, and whether a first goal needs to be drafted |
| Content coverage | Unmapped required content, broken achievement links and missing normal-completion context |
| Synthetic fixtures | Saved cases, current passes/failures and missing or stale evidence tied to the current definition and trace |
| Native observations | Current or stale self-reported records, failed/blocked observations and separate synthetic examples |
| External review | Missing/stale recorded stages and outstanding human checks; a local entry does not verify approval |
| Maintenance | Open investigations, changed resolution handoffs and prepared local proposals; official tickets are unchanged |

A fixture task opens its exact achievement and **Project test cases** mode. It does not inherit a remembered Logic lab selection. The same exact fixture context is carried by Home's creator task. Existing specialized tools remain reachable through desktop groups and the full mobile selector:

| Desktop group | Sections |
| --- | --- |
| Overview | Project overview |
| Plan | Set plan; Set quality |
| Build | Native files; Achievements; Memory lab; Rich Presence; Leaderboards |
| Review & manage | Test bench; Review & release; Maintenance; Assets & credits |

The labeled **Studio section** select exposes all twelve sections on mobile. The original teaching project, native-source inspection, local import/export, evidence boundaries and release handoffs remain intact.

## Navigation retains the intended destination

The shared route parser/formatter is `dist/navigation.js`. Root integration connects it to workspace state and browser history. The supported address context is deliberately bounded:

| Workspace | Context retained in the URL |
| --- | --- |
| Game | Game ID and Overview, Achievements, Sets & Files, Progress or Help tab |
| Creator Studio | Project ID and section; selected achievement in Achievements/Test bench; cases/lab mode in Test bench |
| Documentation | Find a guide, Start here or Review & source notes; exact guide; search, area and collection filters |
| Library | Collection filter, including Play next |

Refresh and browser Back restore that context. Ordinary search typing in Documentation replaces its current history entry, while destination changes remain navigable. Invalid routes and query values normalize to a valid destination. Unavailable or filtered-out documentation entries recover to a visible result, or an empty result when the search has no matches.

Creator IDs identify browser-local records. A URL does not contain a project or grant access to it. A missing project ID opens the current local draft with an explanatory notice. Export/import remains available for transferring authored content; import creates a separate draft with new local IDs and resets trusted evidence, so select the imported draft and copy its new address.

The command palette now includes the creator sections and searches all **132 guides** by their indexed title, source context and paraphrased rule notes. Choosing a guide opens that exact entry rather than only the Documentation landing page. The observed save-protection search opened the expected guide and retained it after refresh. Creator fixture navigation retained the project, achievement and cases/lab mode across refresh and Back.

The scope above does not imply serialization of every editor field, nested panel or scroll position. Project content remains in local storage and explicit exports.

## Visual continuity and evidence

The implementation preserves the incumbent shell, gold action/focus hierarchy, blue secondary links, readable system sans serif, contained game covers and flat separated work rows. Home evolves the existing feature-and-goals relationship; the Studio overview reuses the existing panel and form vocabulary. Mobile stacks the feature and action rows and exposes the complete section selector. Home includes a reduced-motion rule for its selection transitions.

`DESIGN.md` and `.impeccable/design.json` remain byte-for-byte unchanged. Existing [artwork provenance](../dist/assets/asset-sources.json) remains in force; no shipping raster was added. The documenter did not rewrite the system to absorb advisory findings.

The one detector run reports **41 advisory findings and zero non-advisory findings**: 21 color, 14 type-scale, 5 radius and one transient-shadow advisory. The finish reviewer judged them nonmaterial in this extension. The findings include existing shell/Studio values and local Home border, text and selected-state tints within the incumbent families. They remain recorded in the [detector report](../.impeccable/review/audit-v7/detector.json); this is not a zero-warning claim.

## Verification and limits

The final [test log](../.impeccable/review/audit-v7/tests.log) records **156 passing top-level Node entries**, with zero failures, cancellations, skips or todos. The launcher and offline harness entries also execute bundled cases; those are not additional top-level entries. The iteration adds 11 Home checks, 6 route/Documentation checks, 8 Studio navigation/summary checks and two bundled launcher checks. The 14 in-app teaching fixtures are a separate dataset.

All **20 browser JavaScript modules** passed syntax checks. Local script and stylesheet references in `dist/index.html` resolve. The design-file hashes are recorded in the verification and documentation records.

The [capture manifest](../.impeccable/review/audit-v7/screenshots.json) lists nine valid captures: four desktop captures at 1348px wide and five mobile viewport captures at 390 × 844. The mobile evidence uses a responsive iframe with a 375px app content area after its scrollbar. Inspected Home and Studio views had equal document client/scroll widths; top views and scrolled goal/work details are identified separately. The independent reviewer opened all nine captures. These are responsive browser checks, not physical Android or native operating-system tests.

No emulator/proxy process, real ROM read/hash/patch, live account, native memory, actual award, official review/claim or publication was performed by this iteration. The next-action summaries do not turn synthetic fixtures into native validation or self-reported records into official approval.

The official documentation corpus is unchanged from iteration 6: the pinned 132-document review and its source boundaries remain in the [historical report](DOCUMENTATION-ITERATION-6.md) and [coverage ledger](RA-DOCUMENTATION-COVERAGE.json). This iteration reused the catalogue; it did not repeat or extend that research claim.
