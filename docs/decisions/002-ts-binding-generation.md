# ADR 002 · TypeScript Binding Generation with `ts-rs`

- **Status**: Accepted
- **Date**: 2026-12-08

## Context

Maintaining hand-written TypeScript DTOs alongside Rust structs creates schema drift and duplicated runtime validation across the Tauri IPC boundary.

## Decision

Use **`ts-rs`** to generate TypeScript definitions directly from Rust public transport DTOs:

- Rust structs/enums are the single source of truth.
- `ts-rs` derives in `crates/domain` (and DTO modules) are gated behind an optional Cargo feature (`ts-bindings`) so non-UI consumers such as `crates/mcp` remain decoupled from TypeScript export machinery.
- Generated `.ts` bindings live under `apps/desktop/src/lib/bindings/` and are never edited by hand.
- `apps/desktop/src/lib/ipc.ts` remains the sole module allowed to import `@tauri-apps/api/core`, exposing thin typed wrappers around Tauri commands.
- A Rust test verifies committed TypeScript bindings match freshly generated output (CI drift detection).

## Consequences

- Zero Tauri-macro coupling in `crates/domain` and zero RC macro churn.
- Stable compilation on Rust edition 2024.
- Any breaking Rust DTO change fails CI until generated TypeScript bindings and callers are updated.
