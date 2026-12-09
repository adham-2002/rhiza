# ADR 001 · Rust-Centric Modular Monolith

- **Status**: Accepted
- **Date**: 2026-12-08

## Context

The initial planning kit split business logic between Rust (`crates/engine`, `crates/catalog`) and TypeScript (`packages/core`), transferring raw Git bytes across Tauri IPC and sharing a TypeScript parser between the desktop renderer and a Node.js MCP server backed by a separate Rust reader helper (`crates/reader`).

## Decision

Adopt a **Rust-Centric Modular Monolith** with **6 workspace crates** under `crates/` plus `apps/desktop/src-tauri` as the desktop composition root:

1. `crates/domain` — Pure domain models, value objects, error taxonomy, capability flags, remote-key normalization, matching precedence, and filter specifications. Zero framework, I/O, SQLite, HTTP, Tauri, or MCP dependencies.
2. `crates/git` — Typed Git CLI execution (argv arrays, Windows Job Objects, bounded pipe readers), byte-level `--porcelain=v2 -z` and log parsers, filesystem discovery (`discovery` module), secret scanning, ripgrep search, and local launchers.
3. `crates/storage` — SQLite persistence (WAL, foreign keys, busy timeout), versioned transactional migrations, online backup/restore, operation journal, and read-only connection mode.
4. `crates/providers` — Capability-based provider adapter trait, strict HTTPS client, OS credential manager integration, GitHub adapter, GitLab adapter, and generation-based pagination.
5. `crates/application` — Use-case orchestration, concurrency scheduler, single-use review store, reconciliation, batch orchestration, reporting, and a compile-time-isolated read-only facade (`default` feature is read-only; `writes` and `providers` features are enabled only by `apps/desktop/src-tauri`).
6. `crates/mcp` — Standalone Rust stdio MCP executable (`spidergit-mcp`) linking `crates/application` in read-only mode only.

React + TypeScript (`apps/desktop/src/`) owns presentation, user interactions, TanStack Query cache management, Zustand UI state, and thin typed IPC calls.

## Consequences

- Eliminates `packages/core`, `packages/mcp`, `crates/reader`, raw Git byte transfer to the renderer, and duplicated validation/models.
- Guarantees acyclic Rust dependencies with zero Tauri or MCP coupling in core crates.
- Enforces MCP read-only boundaries at compile time via Cargo features.
