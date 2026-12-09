# 17 · Read-only MCP

**Goal** Let Claude Code query approved projects with the desktop closed.

**Requires** [06](06-dashboard.md) · [11](11-matching.md)

**Read** [Design contract](../design/interfaces.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/mcp/src/{main.rs,tools.rs}, crates/mcp/tests/stdio.rs, crates/application/src/readonly.rs`

**Focused suite** `pnpm verify:plan 17` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 17.1 · Reader boundary

- [ ] **Reproduce** Start without the desktop, with an unknown ID, a denied workspace and a newer database schema. Capture the failing assertion or baseline observation.
- [ ] Build a standalone Rust stdio executable (`spidergit-mcp`) using the official `rmcp` SDK, linking `crates/application` in read-only mode only (compile-time exclusion of `writes` and `providers` features).
- [ ] Reuse the shared Rust Git runner, byte parser and read-only SQLite access directly with zero Node.js runtime dependency.
- [ ] Open SQLite read-only with schema checks.
- [ ] Scope IDs to an explicit opt-in list.
- [ ] Fresh reads return ephemeral snapshots.
- [ ] No provider tokens, filesystem paths as input or DB migrations.
- [ ] **Verify** Missing initialization explains how to proceed. Denied IDs reveal no metadata. Reading alongside desktop sync leaves the catalog unchanged by MCP.
- [ ] Record the test name, command, result and remaining manual checks for 17.1.

## 17.2 · Tool contracts

- [ ] **Reproduce** Send malformed JSON-RPC inputs, a hostile commit subject and an oversized result request. Capture the failing assertion or baseline observation.
- [ ] Implement the four tools in the interface guide with strict schemas, pagination, output limits and abort support.
- [ ] Reserve stdout for protocol.
- [ ] Route sanitized diagnostics to stderr.
- [ ] Include an example configuration with absolute paths.
- [ ] **Verify** Inspector lists exactly four tools. Compare counts and timestamps with desktop fixtures. No mutation tools, network fetch, raw code or private notes. Verify clean process exit.
- [ ] Record the test name, command, result and remaining manual checks for 17.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/17.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [19](19-release.md).
