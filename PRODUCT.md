# RAbbitDen

<!-- impeccable:product-schema 1 -->

## Platform

web

The present interface is React in a Tauri desktop WebView. The product targets Windows, Linux, macOS, and Android; Android needs native storage and lifecycle adapters and is not shipped by this bootstrap. A browser render is a clearly labeled preview, not the native application.

## Stack

The accepted implementation baseline is Tauri 2, React and strict TypeScript, Vite+, a framework-independent Rust core, and SQLite. The desktop shell and **RADen** CLI (`raden`) call the same Rust domain API. This is a new production implementation, separate from the static Sites prototype and from Portcove.

## Users

RetroAchievements players who need a reliable home for their game collections, compatible copies, progress, and supported emulators; achievement creators who need portable authoring, validation, evidence, and maintenance tools.

## Product Purpose

Make achievement readiness understandable and repairable while keeping a player's games, saves, and private information under their control. Connect the player's library to trustworthy evidence about compatibility and session state. Give creators a path from set planning through native authoring and release handoff.

## Current Implemented Scope

This first slice inventories local files, computes SHA-256 file fingerprints, persists results in SQLite, and presents them through a shared CLI and desktop interface. The Library interface has an empty state, folder selection, scanning and recovery states, search, folder/availability filters, file details, and last-scan results. File details checks a selected Game Boy cartridge or NES/Famicom file against saved RetroAchievements data. It shows public listing compatibility and the owning game in the saved index as separate results. On Windows x64, a checked Game Boy cartridge with a single saved public listing can start temporary play with a separately saved Gambatte setup. The player can return to the same window and inspect the receipt after closing it. RADen can import or refresh one index page. File details shows the source and time for an owning game match and saved progress for the account selected through RADen, including total/Hardcore unlock counts and the highest reported award. Recovery creates a local backup, restores to an unused workspace, and reviews replacement and undo for an occupied workspace. It can transfer desktop folder and copy identities to a chosen local directory and leaves local file observations to the scanner. Scan history shows saved attempts and lets users retry an earlier cancelled, interrupted, or failed attempt.

Real data enters the interface only through native commands. A browser visitor may explicitly explore synthetic samples; those samples stay in memory, carry a visible label, and do not imply native filesystem access, compatibility, or progress.

The Windows x64 Emulators page checks selected RetroArch and FCEUmm files against the qualified play profile. It can save the file choices on the device and checks them again when the page opens. Library can start a fresh session for a verified NES/Famicom copy or supply a selected cartridge save. It shows the result and can keep a new snapshot.

The shared core and RADen also provide bounded cartridge/archive identification, selected preparation and BPS patch routes, save snapshots, playlist checks, saved account data/preferences and emulator probes. Those capabilities are not all exposed by desktop controls. [The dated source review](docs/IMPLEMENTATION-STATUS.md#source-review-for-prototype-alignment--2026-12-03) identifies their owners and limits.

## Capabilities and Constraints

- The user selected **RAbbitDen** for the application and **RADen** for the CLI, invoked as **`raden`**. The full-name command and repository/package base are `rabbitden`.
- No additional spending now. No mandatory backend, telemetry, analytics, or in-application AI. Coding agents assist development; they are not a product feature.
- Original game files and saves must be preserved. File inventory reads source data and writes metadata to the application database.
- SHA-256 records the file bytes. A selected NES/Famicom check computes the official hash separately and reports what the captured listing supports. Exact owning game and set identity require additional source data.
- Player-facing mode names are **Casual** and **Hardcore**. Technical `softcore` values refer to Casual. Requested mode, observed mode, and viewed progress must remain separate.
- The full desktop preparation/setup/launch experience, qualified session tracking, shared Working on, richer achievement presentation, RAOfflineProxy integration and Studio remain planned. Existing core/RADen slices contribute to these outcomes without completing them.
- Android support is a target, not a claim that arbitrary file paths, emulators, or background processes work there.
- The owner approved **GPL-3.0-or-later** on 2026-12-02; [LICENSE](LICENSE) and [ADR 0006](docs/architecture/decisions/0006-project-license.md) record the project grant. Third-party notices remain in force.

## Brand Commitments

The user requested the RetroAchievements website as the original style reference and approved the evolving prototype. Preserve its charcoal surfaces, warm gold emphasis, blue information/links, task-focused layout, and clear status language. The new identity uses a rabbit mascot with the **RA** letters subtly distinguished. The mascot's personal name is not finalized.

## Evidence on Hand

The retained prototype is **RetroAchievements Hub — Launcher Prototype**. Its source, feature reports, official-document review ledger, community research, and native companion describe prior exploration. They are references and scope evidence, not proof that the corresponding native functionality has shipped here.

The current reconciled reference is [published prototype version 30](https://retroachievements-hub-concept.boburning.chatgpt.site/#home), source `28e4643ac360fec6896fda32c3f0ebfebda9866b`, published December 6, 2026 (America/New_York). [Prototype alignment](docs/PROTOTYPE-ALIGNMENT.md) maps the shared RA-ID game page, independent Library membership, catalog controls and v30 task refinements to the existing scope and issues. The [v30 reference](docs/research/prototype/v30/ARCHIVE.md) preserves the accepted comparison decisions, seven remaining differences and evidence limits. Earlier game classifications, set targets, preparation/repair, versioned saves and exact continuation remain required. [WF-12](docs/WORKFLOW-CONTRACTS.md#wf-12--catalog-browsing-library-membership-and-shared-game-pages) records the catalog interaction contract. [WF-11](docs/WORKFLOW-CONTRACTS.md#wf-11--game-types-set-targets-and-copy-recovery) preserves the detailed contract. Historical text archives retain their original evidence.

The implementation imports generated contracts from `packages/contracts/src/index.ts`. `docs/IMPLEMENTATION-STATUS.md` preserves dated source and verification evidence. GitHub Issues and the Project own live delivery status.

## Product Principles

1. Explain what is known, unknown, requested, and observed.
2. Keep the player's originals and saves intact.
3. Make GUI and CLI behavior agree by sharing the core.
4. Prefer derived metadata and capability declarations over manual compatibility tables.
5. Preserve the user's next action when a workflow fails or disconnects.

## Accessibility

Use semantic controls, visible keyboard focus, written status labels, readable contrast, reduced-motion support, and responsive layouts. Do not make hover, color, animation, or mouse-only row selection the sole way to use a feature.
