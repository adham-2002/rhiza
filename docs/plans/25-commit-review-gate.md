# 25 · Real review-gated commit and secret-scanned push

**Goal** Close the gap recorded in `docs/evidence/14.md`: `ReviewStore` (stale-index protection,
fully implemented and tested since before this plan) is actually called by the commit path, a
commit can no longer silently clobber unstaged changes on a partially-staged file or sweep in
unrelated already-staged content, and a push inspects every outgoing commit's own history for
secrets — not just the net diff, which can miss a secret added in one commit and removed in the
next.

**Requires** [12](12-actions.md) · [14](14-writes.md)

**Read** `docs/evidence/14.md` (the gap this plan closes) · `docs/design/safety.md`.

## Problem

`crates/application/src/writes.rs::ReviewStore` existed, was unit-tested, and was never called
by anything. `LocalInventoryService::stage_and_commit` ran `git add` + `git commit` for exactly
the caller's selection with no review step, no staleness check, and no inspection of what else
might already be staged. `push_current_branch` ran a bare `git push` with no inspection of
outgoing history at all.

## 25.1 · Review-gated commit

- [x] Split `stage_and_commit` into `preview_commit` (rejects already-staged content outside the
      selection and selected files with both staged and unstaged changes, then issues a
      short-lived single-use review bound to HEAD + index tree + message via `ReviewStore`) and
      `confirm_commit` (re-fingerprints, calls `ReviewStore::consume_and_verify`, then performs
      the actual `git add`/`git commit` — unchanged from the old `stage_and_commit`'s mechanics
      otherwise, including the existing per-file secret scan).
- [x] `App.tsx`'s one-shot commit button now chains `previewCommit` then `confirmCommit`
      automatically (no new preview-screen UI — that's deferred; the safety property is real
      starting now regardless of whether a user ever sees an intermediate screen).
- [x] `CommitPreview` DTO added to `spidergit-domain` with `ts-bindings`, consistent with plan
      24's established pattern for IPC-exposed types.

## 25.2 · Secret-scanned push

- [x] `push_current_branch` now scans every outgoing commit's own patch (`git log -p
      <upstream>..HEAD`, falling back to the last 50 commits' patches when no upstream is
      configured) for the same high-confidence secret patterns used for commits, before the push
      subprocess runs. A plain `git diff` of the net range would miss a secret added in one
      outgoing commit and removed in the next; per-commit patches do not.

## 25.3 · Verification

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo test --workspace --locked` (51/51, +4 new: a full preview→confirm round
      trip that verifies a real commit landed, rejection of unrelated-staged and
      partially-staged content, a stale-review rejection after an external commit moves HEAD,
      and the outgoing-history scan catching a secret introduced in one commit and redacted in
      the next).
- [x] `cargo test -p spidergit-domain --features ts-bindings --locked` (`CommitPreview.ts`
      generated and verified against drift).
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test`, `cargo build -p spidergit-desktop`.
- [x] Record evidence in `docs/evidence/26.md`.

## Explicitly out of scope

A dedicated preview UI (showing the staged diff, letting the user explicitly confirm a second
screen rather than the two IPC calls firing back-to-back) is deferred — the backend safety
property (reject-on-conflict, reject-on-staleness, scan-before-push) is real and enforced
regardless of whether the UI surfaces an intermediate step. Plan 14.3's "resolve exact push URL,
old remote OID, destination ref" and "preview first publication and tracking separately" remain
open; this plan fixes the more severe gap (the actual secret-leak risk), not the full ref/OID
preview machinery.
