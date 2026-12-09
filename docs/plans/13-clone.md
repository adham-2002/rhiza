# 13 · Clone and recovery

**Goal** Bring remote-only projects onto disk without overwriting existing work.

**Requires** [11](11-matching.md) · [12](12-actions.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/clone.rs, crates/application/src/clone.rs, apps/desktop/src/features/clone/, crates/git/tests/clone.rs`

**Focused suite** `pnpm verify:plan 13` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 13.1 · Destination plan

- [ ] **Reproduce** Select two same-name repositories and a reserved Windows folder name. Capture the failing assertion or baseline observation.
- [ ] Preview root, namespace layout, transport and final paths.
- [ ] Check permissions, case collisions, occupied paths, traversal and reparse points.
- [ ] Offer one destination change per conflict.
- [ ] Bind preview to source ID and destination identity.
- [ ] **Verify** No writes during preview. A folder created externally after preview is protected. Existing empty folders are also refused.
- [ ] Record the test name, command, result and remaining manual checks for 13.1.

## 13.2 · Execution

- [ ] **Reproduce** Interrupt a clone during transfer and simulate app restart before final rename. Capture the failing assertion or baseline observation.
- [ ] Create an exclusive sibling staging directory with an ownership record.
- [ ] Limit two concurrent clones and 180 seconds each.
- [ ] Verify remote and checkout, then promote via no-replace rename.
- [ ] Handle empty remotes.
- [ ] Register, scan and link only after promotion.
- [ ] **Verify** Cancellation reaps descendants. Clean up only verified app-owned temporary contents. Uncertain leftovers are reported. A crash after promotion recovers by discovery.
- [ ] Record the test name, command, result and remaining manual checks for 13.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/13.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [15](15-publish.md) · [16](16-batch.md).
