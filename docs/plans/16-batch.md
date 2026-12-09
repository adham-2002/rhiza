# 16 · Bulk operations

**Goal** Apply a reviewed operation to a frozen set of repositories with partial recovery.

**Requires** [13](13-clone.md) · [15](15-publish.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/domain/src/batch.rs, crates/application/src/batch.rs, apps/desktop/src/features/batch/`

**Focused suite** `pnpm verify:plan 16` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 16.1 · Preview

- [ ] **Reproduce** Select a group with duplicates, missing paths, divergent branches and destinations that collide. Capture the failing assertion or baseline observation.
- [ ] Support refresh, fetch, clone, safe fast-forward and metadata assignment.
- [ ] Generate a read-only preview with eligible, blocked and skipped rows, explicit reasons and stable IDs.
- [ ] Deduplicate fetch by common Git directory plus remote, retain per-checkout status.
- [ ] **Verify** Changing filters after preview cannot change the targets. Preview runs no fetch or mutation. Bulk commit, push and deletion remain unavailable.
- [ ] Record the test name, command, result and remaining manual checks for 16.1.

## 16.2 · Execute

- [ ] **Reproduce** Cancel a 27-item batch after several successes and change one remaining target externally. Capture the failing assertion or baseline observation.
- [ ] Revalidate each row.
- [ ] Link child actions to a batch ID.
- [ ] Show queued, running and terminal counts.
- [ ] Stop scheduling on cancel.
- [ ] Reconcile interrupted actions and offer a new preview for failed items only.
- [ ] **Verify** Totals equal frozen selection including skips. Completed actions remain recorded. Retrying never repeats successful work.
- [ ] Record the test name, command, result and remaining manual checks for 16.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/16.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [19](19-release.md).
