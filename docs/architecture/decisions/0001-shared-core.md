# ADR 0001: Shared Rust core and thin application shells

- Date: 2026-12-02
- Status: Implementation baseline
- Related decisions: D03, D11, A01–A04

## Context

The application needs desktop UI, a useful CLI, early Android validation, and predictable coding-agent changes. Duplicating file, identity, patch, or readiness rules across UI handlers would make behavior drift and tests expensive. The existing static prototype establishes workflows and visual truth but is not the native architecture.

## Decision

Use Tauri 2 with React/TypeScript and the selected Vite+ toolchain for the desktop application and a Rust core independent of Tauri. The CLI invokes the same core operations. SQLite repositories, hashing/identification policy, integration contracts, and durable operations live below the shell. Native platform facilities are explicit adapters. Android-specific storage and background/lifecycle work use Kotlin/native integration; portable domain contracts remain shared. Android proof belongs in the early foundation rather than after desktop completion.

Keep a normal monorepo and a small number of cohesive crates/packages. Generate cross-language contracts from their canonical Rust owner using the pinned Specta/tauri-specta cohort and the actual native command registry. Use typed result/error contracts and one frontend client translation. Optional binding-generation features keep ordinary core/CLI dependency graphs independent of Specta and Tauri. Lock dependencies and keep default core/CLI verification free of GUI system packages.

The current F0 inventory establishes only a portion of this boundary. The original full workflow, meaningful event path, native application automation, Android proof, and dynamic reprocessing acceptance remain required in [F1](../../PLANNING-ADHERENCE.md#original-foundation-acceptance).

## Consequences

We accept a Rust/TypeScript boundary and later Android native code in return for one domain implementation and small UI adapters. A frontend-only mock does not substitute for the core. Tauri's supported-platform claim is not evidence that a particular emulator operation works on every platform. The app does not need an always-running daemon, hosted database, or web account service just to scan and launch games.

## Sources

- [Tauri architecture](https://v2.tauri.app/concept/architecture/)
- [Tauri Rust commands](https://v2.tauri.app/develop/calling-rust/)
- [Prototype product reference](../../research/prototype/PRODUCT.md)
