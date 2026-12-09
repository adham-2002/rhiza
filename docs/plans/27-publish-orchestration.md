# 27 · Real publish orchestration

**Goal** Close the gap recorded in `docs/evidence/15.md`: a plain folder can actually become a
published private repository. Before this plan, the two halves (`crates/git/src/onboard.rs`'s
local-init primitives and the provider adapters' `create_private`) existed but nothing connected
them.

**Requires** [13](13-clone.md) · [14](14-writes.md) — specifically unblocked by plan 25 (the
commit review gate "reuse reviewed first commit" presumes) and plan 22 (the real provider HTTP
transport `create_private` needs to actually run).

**Read** `docs/evidence/15.md` (the gap this plan closes).

## 15.1 · Initialize (plan 15's own numbering)

- [x] `LocalInventoryService::initialize_plain_folder` (new `crates/application/src/publish.rs`):
      reuses `verify_plain_folder_for_init` (rejects nesting), runs `git init -b main` only if
      `.git` doesn't already exist, creates a manifest-appropriate `.gitignore` only if one is
      missing (never overwriting), and reclassifies the **same** catalog row from `plain_folder`
      to `checkout` (plus marking it `trusted`, since the user explicitly chose to onboard it) —
      not a new row, so any existing pinned note or tag on it survives.
- [x] Does not stage or commit anything itself; the caller reviews and commits normally via
      plan 25's `preview_commit`/`confirm_commit`.

## 15.2 · Publish

- [x] `LocalInventoryService::publish_repository`: requires `HEAD` to already resolve (rejects
      before touching the network if there's no commit yet — "reuse the reviewed first commit"
      means reuse, not create), loads the connected account's token, builds the real
      `GitHubAdapter`/`GitLabAdapter` over `ReqwestTransport` (reusing plan 22's work end to end
      for the first time), calls `create_private`, and **aborts if the returned visibility isn't
      literally `"private"`** rather than trusting the request succeeded as asked.
- [x] Adds a non-conflicting remote name (`origin`, then `origin1`, `origin2`, ... if taken) and
      pushes with `-u` (first publication sets tracking on success) through the same
      outgoing-history secret scan `push_current_branch` uses (plan 25).
- [x] Never deletes the created remote as compensation for a later local failure (remote-add or
      push failing) — the remote is left in place and the error says so, matching the plan's
      explicit "never delete a remote as compensation."

## Verification

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo test --workspace --locked` (59/59, +5 new: a real `initialize_plain_folder`
      round trip verifying `git init`, a real `.gitignore` with the correct template, and
      in-place reclassification visible in the returned snapshot; preservation of an existing
      `.gitignore`; nesting rejection; and two `publish_repository` pre-flight rejections — no
      commit yet, and an unconnected account — that are fully real and don't require network
      access or mocking, since they fail before any provider call is made).
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test`, `cargo build -p spidergit-desktop`.
- [x] Record evidence in `docs/evidence/28.md`.

## Explicitly out of scope

The full happy path of `publish_repository` (a real `create_private` call succeeding against a
live provider) is not covered by an automated test — `ReqwestTransport` is constructed directly
inside the method rather than injected, matching the same precedent `verify_provider_token` set
in plan 22, and testing it would require either live network access (ruled out by this project's
fixture-only testing rule) or building mock-HTTP-server infrastructure not otherwise needed. The
two adapters' `create_private` methods are already unit-tested against a mock transport in
`crates/providers/src/lib.rs` (see `docs/evidence/09.md`/`10.md`); this plan's tests cover
everything around that call that doesn't require the network. A UI entry point (folder picker,
account/namespace/slug form) is deferred to sub-project E3, same as plan 26's clone UI.
