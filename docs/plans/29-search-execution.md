# Plan 29 — Real code search execution

Closes the last backend gap recorded in `docs/evidence/23.md`'s backfill of plan 18: search could
build a `ripgrep` argv array but never actually run it. This plan makes code search real, end to
end — Rust execution, grouping, a Tauri command, and a frontend wrapper — while leaving the
search UI itself to sub-project E (per the user's chosen sequencing: finish missing backends
before building new UI surfaces).

## Scope

- [x] 29.1 — `crates/git/src/search.rs`: resolve a trusted `rg` strictly from `PATH` (never a
  binary smuggled in by a repository — mirrors `resolve_trusted_git`'s boundary check), parse
  ripgrep's `--json` line-delimited protocol into bounded, capped match records.
- [x] 29.2 — `crates/domain/src/search.rs`: `SearchMatch`/`SearchResults` DTOs with `ts-rs`
  bindings, generated and verified against drift.
- [x] 29.3 — `crates/application/src/search.rs`: `LocalInventoryService::search_code` — runs the
  trusted `rg` against every trusted checkout in the current workspace through the scheduler's
  bounded read slots, groups matches by checkout, enforces a global match cap, strips absolute
  host paths back to checkout-relative before returning anything.
- [x] 29.4 — Tauri command `search_code` wired thin in
  `apps/desktop/src-tauri/src/commands/dashboard.rs`, registered in `lib.rs`.
- [x] 29.5 — `apps/desktop/src/lib/ipc.ts`: `searchCode` wrapper plus `SearchMatch`/
  `SearchResults` type exports. No new UI entry point — deferred to sub-project E2.

## Explicitly out of scope

- A search results panel or any other new UI surface (sub-project E).
- Regex validation beyond ripgrep's own (a malformed regex simply yields ripgrep's own error,
  surfaced as an `unavailable` checkout rather than failing the whole search).
- Persisting search results or history.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked` (real git fixtures + a real installed `rg` — not graceful
  skips; see `docs/evidence/30.md`)
- `pnpm typecheck`, `pnpm lint`, `pnpm test`
- `cargo build -p spidergit-desktop` (confirms the new Tauri command compiles and is registered)
