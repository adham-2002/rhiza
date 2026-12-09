# 14 · Commit and push

**Goal** Review exactly what will be committed and sent, including earlier unpushed commits.

**Requires** [12](12-actions.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/{stage.rs,commit.rs,push.rs,secrets.rs}, crates/application/src/writes.rs, apps/desktop/src/features/changes/`

**Focused suite** `pnpm verify:plan 14` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

**Update (2026-12-09, plan 25):** the review-gate and outgoing-history scan below are now real
— see `docs/evidence/26.md`. Items left unchecked are genuinely not implemented, not just
undocumented; several (explicit ref/OID resolution, a visible diff-preview UI) remain open.

## 14.1 · Selection

- [x] **Reproduce** Prepare an unrelated staged file, a partially staged file and a filename beginning with pathspec magic. Covered by `preview_commit_rejects_unrelated_staged_and_partially_staged_files` (pathspec-magic filenames are handled by the existing `--` argv separator, not newly tested here).
- [x] Separate staged and unstaged lists. (Reused from `CheckoutStatus.entries`, already parsed per-file.)
- [ ] Preview selected whole-file changes and the entire index. **Not implemented** — `preview_commit` returns path lists and a review id, not a diff.
- [x] Stage explicit literal paths only after review.
- [x] Block whole-file staging of a partially staged path unless separately acknowledged.
- [x] Reject unrelated staged content until reviewed or resolved.
- [x] **Verify** Unselected files remain untouched (true by construction — `git add -- <paths>` only). A changed index invalidates approval (tested). No add-all, silent reset or destructive recovery (true, unchanged from before).
- [x] Record the test name, command, result and remaining manual checks for 14.1. See `docs/evidence/26.md`.

## 14.2 · Commit

- [x] **Reproduce** Change a file between preview and confirmation. Covered by `confirm_commit_rejects_a_stale_review_after_head_changes`. Hook rejection is not separately simulated (see below).
- [~] Scan selected content before staging and staged blobs before commit. **Partial**: the existing per-file secret scan runs on working-tree content before staging; there is no separate scan of already-staged blob content (made redundant in practice by 14.1's partial/unrelated-stage rejection, but not literally "staged blobs").
- [~] Bind author, branch, HEAD, index tree, message digest and selected file fingerprints. **Partial**: binds HEAD, index tree, and message digest; does not separately bind author, branch, or per-file fingerprints.
- [x] Commit only the reviewed index.
- [ ] Verify resulting tree and parent. **Not implemented** — no post-commit verification step.
- [ ] Preserve failed state for inspection. **Not implemented** as a distinct mechanism (errors propagate, but nothing is specially preserved).
- [x] **Verify** A stale preview requires renewed review (tested). Failed hooks preserve diagnostics and staged state (not tested — git's own hook-failure behavior is relied on, not verified). Unexpected tree changes block subsequent push (not implemented — commit and push are independent).
- [x] Record the test name, command, result and remaining manual checks for 14.2. See `docs/evidence/26.md`.

## 14.3 · Push

- [x] **Reproduce** Create a secret in an early outgoing commit and remove it in the next. Covered by `push_history_scan_catches_a_secret_introduced_then_removed_in_a_later_commit`. "Change a remote ref after preview" is not covered — push has no preview step.
- [x] Inspect all outgoing history using the safety guide.
- [ ] Resolve exact push URL, old remote OID, source OID and destination ref. **Not implemented** — push is still a bare `git push` relying on the branch's configured upstream.
- [ ] Preview first publication and tracking separately. **Not implemented.**
- [~] Push only the approved commit to one explicit ref without force. **Partial**: never forces; the ref and "approved" review gate are both implicit (push has no review step of its own, only the pre-flight secret scan).
- [ ] Verify remote and set tracking only on success. **Not implemented.**
- [x] **Verify** Historical secret blocks publication (tested, including the add-then-remove scenario). Non-fast-forward rejects cleanly (git's own exit code, surfaced as `IpcErrorCode::Unavailable`). Uncertain network result triggers verification before retry (not implemented). No other branches or tags move (true — bare push only affects the current branch).
- [x] Record the test name, command, result and remaining manual checks for 14.3. See `docs/evidence/26.md`.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure. See `docs/evidence/26.md`.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/14.md` using the [template](../qa/evidence.md). (This plan's current evidence is `docs/evidence/26.md`; `docs/evidence/14.md` predates the numbering split introduced in plan 21 and was the initial backfill.)
- [ ] Update the board only after all required checks pass. **Still ⚠, not ☑**: the explicit ref/OID resolution, publication-tracking preview, and diff-preview UI items above remain genuinely unimplemented.

**Unlocks** [15](15-publish.md).
