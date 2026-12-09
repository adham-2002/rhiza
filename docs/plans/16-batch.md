# 16 · Bulk operations

**Goal** Apply a reviewed operation to a frozen set of repositories with partial recovery.

**Requires** [13](13-clone.md) · [15](15-publish.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/domain/src/batch.rs, crates/application/src/batch.rs, apps/desktop/src/features/batch/`

**Focused suite** `pnpm verify:plan 16` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

**Update (2026-12-09, plan 28):** execution is now real — see `docs/evidence/29.md`. `Clone` and
`MetadataAssign` remain genuinely unsupported as bulk ops (noted below), and progress is a final
summary, not a live stream.

## 16.1 · Preview

- [x] **Reproduce** Select a group with duplicates, missing paths, divergent branches and destinations that collide. Duplicates/missing/divergent covered by `bulk_preview_deduplicates_fetch_and_blocks_missing_or_diverged` and `preview_batch_blocks_a_missing_path_and_allows_a_present_one`; "destinations that collide" doesn't apply to this op set (that's a `Clone`-specific concern, and `Clone` isn't supported as a bulk op — see below).
- [~] Support refresh, fetch, clone, safe fast-forward and metadata assignment. **Partial**: refresh/fetch/safe-fast-forward are supported; `clone` is rejected by design (a bulk clone needs a distinct source URL per item, not an existing checkout id — no meaningful preview shape under this model); `metadata_assign` is rejected as not yet implemented (its input shape isn't designed).
- [x] Generate a read-only preview with eligible, blocked and skipped rows, explicit reasons and stable IDs.
- [x] Deduplicate fetch by common Git directory plus remote, retain per-checkout status.
- [x] **Verify** Changing filters after preview cannot change the targets (true by construction — both calls take an explicit item-id list, not filter state). Preview runs no fetch or mutation (true — `preview_batch` only reads the catalog). Bulk commit, push and deletion remain unavailable (true — not in `BulkOperationKind` at all).
- [x] Record the test name, command, result and remaining manual checks for 16.1. See `docs/evidence/29.md`.

## 16.2 · Execute

- [~] **Reproduce** Cancel a 27-item batch after several successes and change one remaining target externally. **Partial**: revalidation-after-external-change is tested (an item deleted after registration is skipped, not attempted); cancellation mid-run on a real 27-item batch is not specifically tested, only the cancel-stops-scheduling code path.
- [x] Revalidate each row.
- [x] Link child actions to a batch ID. (Found and fixed a real bug: the FK to `batch(id)` was never satisfied before this plan — see the evidence's "real bug caught" section.)
- [~] Show queued, running and terminal counts. **Partial**: a final summary (succeeded/failed/skipped) is returned; there is no live queued/running count during execution — nothing else in the app streams progress either.
- [x] Stop scheduling on cancel.
- [~] Reconcile interrupted actions and offer a new preview for failed items only. **Partial**: interruption reconciliation is real (the pre-existing `recover_abandoned_actions`, called at startup, applies to any action including batch children — not specific to this plan). "Offer a new preview for failed items only" is not built as a dedicated feature; a caller could filter `results` for `!succeeded` and call `preview_batch` again themselves, but nothing does that automatically.
- [x] **Verify** Totals equal frozen selection including skips (tested). Completed actions remain recorded (true — persisted in the action journal). Retrying never repeats successful work (**not implemented or tested** — there is no idempotency tracking across repeated batch submissions).
- [x] Record the test name, command, result and remaining manual checks for 16.2. See `docs/evidence/29.md`.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure. See `docs/evidence/29.md`.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/16.md` using the [template](../qa/evidence.md). (Current evidence is `docs/evidence/29.md`; `docs/evidence/16.md` is the initial backfill.)
- [ ] Update the board only after all required checks pass. **Still ⚠**: `Clone`/`MetadataAssign` support, live progress, and retry-failed-only remain genuinely unimplemented.

**Unlocks** [19](19-release.md).
