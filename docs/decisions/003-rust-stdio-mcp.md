# ADR 003 · Standalone Rust MCP Server via `rmcp`

- **Status**: Accepted
- **Date**: 2026-12-08

## Context

The initial design proposed a Node.js stdio MCP server (`packages/mcp`) spawning a separate Rust reader helper (`crates/reader`) per request, requiring Node.js at runtime and duplicating Git parsing in TypeScript.

## Decision

Implement MCP as a standalone Rust executable (`crates/mcp` → `spidergit-mcp`) using the official **`rmcp`** Rust SDK over stdio:

- Links `crates/application` with read-only features only (`default-features = false`), guaranteeing at compile time that no write operations, provider HTTP clients, or OS credential access are present.
- Opens SQLite in read-only mode with schema-version verification and runs ephemeral live Git reads through `crates/git`.
- Operates with the desktop application closed, uses stdio only (stdout protocol-only, sanitized diagnostics to stderr), requires no Node.js runtime, and starts no HTTP server.

## Consequences

- Single native binary bundled alongside the Windows installer with zero Node.js dependency.
- One Git runner, one byte parser, and one SQLite reader shared across desktop and MCP.
