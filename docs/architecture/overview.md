# SpiderGit Architecture Overview

SpiderGit is a Windows-first, local-first project organizer built as a **Rust-Centric Modular Monolith** with a **Tauri 2 + React + TypeScript** desktop shell and a standalone **Rust MCP** stdio executable.

## Crate Topology

| Crate / App | Role | Allowed Workspace Dependencies |
|---|---|---|
| `crates/domain` | Pure domain types, IDs, invariants, error taxonomy, capability flags, remote-key normalization, matching rules, filter models, feature-gated `ts-rs` DTO derives | None (leaf crate) |
| `crates/git` | Trusted `git.exe` resolution, Windows Job Object runner, byte-level `--porcelain=v2 -z` and log parsers, `discovery` module, secret scanner, ripgrep search, local launchers | `domain` |
| `crates/storage` | SQLite catalog (WAL, FK, busy timeout), versioned transactional migrations, online backup/restore, operation journal, read-only reader mode | `domain` |
| `crates/providers` | Capability-based `ProviderAdapter` trait, strict HTTPS client, OS credential manager, GitHub adapter, GitLab adapter, generation-based pagination | `domain` |
| `crates/application` | Use-case orchestration, concurrency pools, single-use review store, reconciliation, batch orchestration, reporting, read-only MCP query facade | `domain`, `git`, `storage`, optional `providers` |
| `crates/mcp` | Standalone `spidergit-mcp` stdio executable via official `rmcp` SDK | `domain`, `application` (read-only feature only) |
| `apps/desktop/src-tauri` | Thin Tauri 2 desktop composition root: window lifecycle, tray, native pickers, Tauri events, thin `#[tauri::command]` wrappers | `domain`, `application` (`writes`, `providers` features) |
| `apps/desktop/src` | React + strict TypeScript UI, TanStack Query (IPC cache), Zustand (UI state), `lib/ipc.ts` + `ts-rs` generated bindings | Consumes Tauri IPC only |

## Architectural Rules

1. **No circular Cargo dependencies**: `domain` is a pure leaf; `git`, `storage`, and `providers` depend only on `domain`.
2. **Framework independence**: `domain`, `git`, `storage`, `providers`, and `application` never depend on `tauri` or `rmcp`.
3. **Single IPC boundary**: Only `apps/desktop/src/lib/ipc.ts` may import `@tauri-apps/api/core` (enforced by ESLint).
4. **Rust is the single source of truth**: Business logic, Git execution, Git byte parsing, validation, and DTO schemas live in Rust. TypeScript types are generated via `ts-rs` and verified by CI drift checks.
5. **Compile-time MCP isolation**: `crates/mcp` compiles without `writes` or `providers` features.
6. **Zero generic shell execution**: Only typed, audited operations are exposed to React.

## Architecture Decision Records

- [ADR 001 · Rust-Centric Modular Monolith](../decisions/001-rust-centric-architecture.md)
- [ADR 002 · TypeScript Binding Generation with `ts-rs`](../decisions/002-ts-binding-generation.md)
- [ADR 003 · Standalone Rust MCP Server via `rmcp`](../decisions/003-rust-stdio-mcp.md)
