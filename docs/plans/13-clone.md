# 13 · Clone and recovery

**Goal** Bring remote-only projects onto disk without overwriting existing work.

**Requires** [11](11-matching.md) · [12](12-actions.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/clone.rs, crates/application/src/clone.rs, apps/desktop/src/features/clone/, crates/git/tests/clone.rs`

**Focused suite** `pnpm verify:plan 13` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

**Update (2026-12-09, plan 26):** 13.2 (execution) is now real — see `docs/evidence/27.md`.
Several 13.1 items remain genuinely unimplemented (noted below), so this plan stays ⚠, not ☑.

## 13.1 · Destination plan

- [x] **Reproduce** Select two same-name repositories and a reserved Windows folder name. Covered by `clone_plan_rejects_reserved_names_case_collisions_and_existing_empty_folders`.
- [ ] Preview root, namespace layout, transport and final paths. **Partial**: previews root + final path only; there is no "namespace layout" or "transport" concept in the current single-URL, single-folder-name design.
- [ ] Check permissions, case collisions, occupied paths, traversal and reparse points. **Partial**: case collisions, occupied paths, traversal, and reserved names are checked; filesystem permissions and reparse points are not checked at plan time (reparse points *are* checked later, at execution, by the existing trust-verification path — just not during the preview itself).
- [ ] Offer one destination change per conflict. **Not implemented** — a conflict is rejected outright, not offered an alternative.
- [ ] Bind preview to source ID and destination identity. **Not implemented** — there is no separate preview step for clone (unlike the commit review gate added in plan 25); the destination is validated and then cloned in one call.
- [x] **Verify** No writes during preview (true by construction — `plan_clone_destinations` is pure). A folder created externally after preview is protected (now verified at execution time via the pre-promotion re-check, tested in `clone_repository_rejects_a_destination_that_already_exists`). Existing empty folders are also refused (tested).
- [x] Record the test name, command, result and remaining manual checks for 13.1. See `docs/evidence/27.md`.

## 13.2 · Execution

- [ ] **Reproduce** Interrupt a clone during transfer and simulate app restart before final rename. **Not specifically tested** — cancellation reuses `run_process_bounded`'s already-tested Job Object reaping, but that reuse isn't re-verified with a real clone in flight.
- [x] Create an exclusive sibling staging directory with an ownership record.
- [x] Limit two concurrent clones and 180 seconds each. (Reuses the existing scheduler configuration and `OperationClass::Clone` timeout; concurrency itself isn't re-tested specifically for clone, only generically in `scheduler.rs`.)
- [x] Verify remote and checkout, then promote via no-replace rename.
- [x] Handle empty remotes. (True by construction — an empty-remote clone still exits 0 and produces a `.git` directory — not tested against a real empty remote fixture.)
- [x] Register, scan and link only after promotion.
- [x] **Verify** Cancellation reaps descendants (inherited, not re-tested here). Clean up only verified app-owned temporary contents (tested — no staging directory remains after a successful clone). Uncertain leftovers are reported (true by construction; not unit-tested, since deterministically forcing a rename failure is impractical). A crash after promotion recovers by discovery (true by design, not tested).
- [x] Record the test name, command, result and remaining manual checks for 13.2. See `docs/evidence/27.md`.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure. See `docs/evidence/27.md`.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/13.md` using the [template](../qa/evidence.md). (Current evidence is `docs/evidence/27.md`; `docs/evidence/13.md` is the initial backfill.)
- [ ] Update the board only after all required checks pass. **Still ⚠**: several 13.1 items above remain genuinely unimplemented.

**Unlocks** [15](15-publish.md) · [16](16-batch.md).
