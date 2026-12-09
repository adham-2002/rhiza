# 14 · Commit and push

**Goal** Review exactly what will be committed and sent, including earlier unpushed commits.

**Requires** [12](12-actions.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/{stage.rs,commit.rs,push.rs,secrets.rs}, crates/application/src/writes.rs, apps/desktop/src/features/changes/`

**Focused suite** `pnpm verify:plan 14` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 14.1 · Selection

- [ ] **Reproduce** Prepare an unrelated staged file, a partially staged file and a filename beginning with pathspec magic. Capture the failing assertion or baseline observation.
- [ ] Separate staged and unstaged lists.
- [ ] Preview selected whole-file changes and the entire index.
- [ ] Stage explicit literal paths only after review.
- [ ] Block whole-file staging of a partially staged path unless separately acknowledged.
- [ ] Reject unrelated staged content until reviewed or resolved.
- [ ] **Verify** Unselected files remain untouched. A changed index invalidates approval. No add-all, silent reset or destructive recovery.
- [ ] Record the test name, command, result and remaining manual checks for 14.1.

## 14.2 · Commit

- [ ] **Reproduce** Change a file between preview and confirmation, then simulate hook rejection. Capture the failing assertion or baseline observation.
- [ ] Scan selected content before staging and staged blobs before commit.
- [ ] Bind author, branch, HEAD, index tree, message digest and selected file fingerprints.
- [ ] Commit only the reviewed index.
- [ ] Verify resulting tree and parent.
- [ ] Preserve failed state for inspection.
- [ ] **Verify** A stale preview requires renewed review. Failed hooks preserve diagnostics and staged state. Unexpected tree changes block subsequent push.
- [ ] Record the test name, command, result and remaining manual checks for 14.2.

## 14.3 · Push

- [ ] **Reproduce** Create a secret in an early outgoing commit and remove it in the next. Change a remote ref after preview. Capture the failing assertion or baseline observation.
- [ ] Inspect all outgoing history using the safety guide.
- [ ] Resolve exact push URL, old remote OID, source OID and destination ref.
- [ ] Preview first publication and tracking separately.
- [ ] Push only the approved commit to one explicit ref without force.
- [ ] Verify remote and set tracking only on success.
- [ ] **Verify** Historical secret blocks publication. Non-fast-forward rejects cleanly. Uncertain network result triggers verification before retry. No other branches or tags move.
- [ ] Record the test name, command, result and remaining manual checks for 14.3.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/14.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [15](15-publish.md).
