# 22 · Real provider HTTP transport, credential storage, and MCP isolation

**Goal** `crates/providers` (fully implemented GitHub/GitLab adapters, pagination, sync
reconciliation — already unit-tested) stops being compiled-but-unreachable. The desktop app's
provider connect/verify path uses the real `HttpTransport`/`CredentialStore` traits instead of
shelling to `curl.exe`/`powershell.exe`, tokens can actually be read back (there was no
`load_protected_token`), the MCP binary's "compile-time read-only" claim becomes literally true,
remote-URL parsing uses the `url` crate instead of hand-rolled string trimming, and the MCP
`scan_now` tool stops blocking its tokio runtime.

**Requires** [08](08-providers.md) · [06](06-dashboard.md) · [17](17-mcp.md)

**Read** `crates/providers/src/{http,auth,sync,github,gitlab}.rs` (fully implemented, unit-tested,
zero callers outside their own tests before this plan) · `docs/decisions/003-rust-stdio-mcp.md`
(the compile-time isolation claim this plan makes literally true) · `docs/evidence/23.md` for this
plan's evidence (22 is `docs/evidence/22.md`, which belongs to plan 21).

## Problem

- `verify_provider_token` and `store_protected_token`/`delete_protected_token` in
  `crates/application/src/dashboard.rs` shell out to `curl.exe` and `powershell.exe` — bypassing
  the hardened `run_process_bounded` (no Job Object, no PATH-trust check) and the
  `providers::HttpTransport`/`CredentialStore` traits that already exist and are already tested
  against mocks.
- There is no `load_protected_token` function anywhere — a token is encrypted, written, and never
  read back, so `sync_account_inventory` (fully implemented, tested, zero callers) could never
  work end-to-end even if a UI called it.
- `spidergit-mcp`'s `Cargo.toml` comment claims "compile-time read-only isolation" via
  `default-features = false`, but `spidergit-application`'s `dashboard` module (containing
  `stage_and_commit`, `push_current_branch`, `connect_provider_account`) has no feature gate at
  all — it is unconditionally compiled into the MCP binary. The claim is false.
- `normalize_remote_to_https` in `dashboard.rs` hand-parses `.git/config` remote URLs with
  `strip_prefix`/`find`/`trim_end_matches` instead of using the `url` crate that's already a
  workspace dependency and already used correctly in `providers::http::validate_https_instance`.
- `crates/mcp/src/tools.rs::scan_now` runs up to 27 synchronous Git subprocess spawns directly
  inside an `async fn` with no `spawn_blocking`, stalling the stdio transport for any concurrent
  tool call.

## 22.1 · Real HTTP transport and credential storage

- [x] Add a `reqwest` (blocking) dependency to `crates/providers` and implement `HttpTransport`
      for it, defensively re-checking HTTPS-only at send time (not just at instance-validation
      time) as a last line of defense.
- [x] Implement `CredentialStore` by wrapping the *existing* DPAPI (`ConvertTo-SecureString` /
      `ConvertFrom-SecureString`, current-user-scoped) encryption already used by
      `store_protected_token`/`delete_protected_token` — that mechanism is local-only (no
      network-sourced input reaches it) and already shipped and proven in plan 19's evidence, so
      it is kept rather than replaced with unverified raw `CryptProtectData`/`CryptUnprotectData`
      FFI. The missing half — `load_protected_token`, needed for any adapter to actually
      authenticate — is added, symmetric with the existing encrypt path.

## 22.2 · Wire the desktop app to the real adapters

- [x] Add `spidergit-providers` as an optional dependency of `spidergit-application`, gated by the
      existing (previously meaningless) `providers` feature.
- [x] Replace `verify_provider_token`'s `curl.exe` shelling — which sends the token to an
      *external* network host — with `GitHubAdapter::probe` / `GitLabAdapter::probe` over the
      real `ReqwestTransport`. This is the higher-severity half of the original finding (network
      egress through an unaudited shell invocation) and is the one this plan actually eliminates.
- [x] Add the missing `load_protected_token`, so a connected account's token can be read back.

## 22.3 · Make the MCP compile-time isolation claim true

- [x] Gate `pub mod dashboard;` and its `LocalInventoryService` re-export in
      `crates/application/src/lib.rs` behind `#[cfg(feature = "writes")]`. Verify `spidergit-mcp`
      (built with `default-features = false`) still compiles and that `spidergit-desktop` (which
      enables `writes,providers`) is unaffected.

## 22.4 · Correctness cleanups

- [x] Rewrite `normalize_remote_to_https` to use `url::Url` (converting the `git@host:path` SSH
      short form to a parseable `ssh://` URL first) instead of manual string surgery.
- [x] Wrap `crates/mcp/src/tools.rs::scan_now`'s synchronous work in `tokio::task::spawn_blocking`.

## 22.5 · Verification

- [x] `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo fmt --all -- --check`.
- [x] `cargo build -p spidergit-mcp --locked` followed by a dependency-tree check (or a grep of
      the compiled rlib's symbol list) confirming `stage_and_commit`/`push_current_branch` are
      genuinely absent from the MCP binary's dependency graph.
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test` (no frontend behavior changes expected).
- [x] Record evidence in `docs/evidence/23.md`.

## Explicitly out of scope

Building the UI that lists/matches/clones remote provider repositories (plan 11's reconciliation
surface, and calling `sync_account_inventory` from somewhere) is sub-project E4 in the current
remediation sequence, not this plan. This plan only makes the underlying transport, credentials,
and process-isolation correct and real.
