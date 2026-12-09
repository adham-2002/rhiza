# 28 · Real batch execution

**Goal** Close the gap recorded in `docs/evidence/16.md`: a reviewed bulk operation can actually
run against a frozen selection, with real per-item results, real cancellation, and child actions
genuinely linked to a batch record — not just previewed.

**Requires** [13](13-clone.md) · [15](15-publish.md) · [16](16-batch.md) — built on plan 21's
scheduler (bounded concurrency, real cancellation) and the `batch`/`action` journal tables,
which had a real foreign key (`action.parent_id REFERENCES batch(id)`) that nothing had ever
satisfied before this plan.

**Read** `docs/evidence/16.md` (the gap this plan closes).

## 16.1 · Preview (plan 16's own numbering)

- [x] `LocalInventoryService::preview_batch` (new `crates/application/src/batch.rs`): builds
      `BulkTargetInput`s from each item's last persisted observation (no live Git calls — stays
      fast and touches no disk) and calls the already-tested `preview_bulk_operation` unchanged.
- [x] `BulkOperationKind`, `BulkRowDisposition`, `BulkPreviewRow` gained `ts-bindings` (they were
      pure-domain types with no IPC exposure before this plan) so `preview_batch` is reachable
      as a Tauri command for the first time.

## 16.2 · Execute

- [x] `LocalInventoryService::execute_batch_operation`: takes the frozen eligible item ids from
      a prior preview (does not re-derive eligibility from current filters), **revalidates each
      one immediately before running** (re-checks it still exists on disk — a real check, not
      assumed from the preview), runs through `OperationScheduler` exactly like every other
      command since plan 21, and **genuinely links every child action to a batch record** via
      the new `Catalog::create_batch`/`finish_batch` — a real end-to-end gap this plan found:
      `action.parent_id` already had a foreign key to `batch(id)`, but nothing had ever inserted
      a `batch` row, so passing a parent id to `journal_queue_action` failed its FK check and
      was silently swallowed by the existing `.ok()` call, meaning **no child action had ever
      actually been linked to anything** even where the plumbing looked complete.
- [x] Stops scheduling new items once cancelled; already-running ones finish or are reaped the
      same way any other operation is. Returns a final `BatchExecutionReport` (total/succeeded/
      failed/skipped + per-item results) rather than a live progress stream — nothing else in
      the app streams progress either.
- [x] Supports `Refresh`, `Fetch`, and `SafeFastForward`. `Clone` is explicitly rejected — a bulk
      clone needs a distinct `(root, folder, source URL)` per item, not an existing checkout id,
      so it has no meaningful shape under this preview model. `MetadataAssign` is explicitly
      rejected as not yet implemented (its own input shape — what metadata, applied how — isn't
      designed yet).

## Verification

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo test --workspace --locked` (65/65, +6 new: 2 in `spidergit-storage`
      proving `create_batch`/`finish_batch`'s real foreign-key linkage and terminal-state
      transition, 4 in `spidergit-application` covering preview blocking a missing path,
      execution against 3 real repositories with their journal rows verified linked by SQL
      query — not just a success return value, revalidation skipping an item deleted after
      preview, and rejection of `Clone`/`MetadataAssign`).
- [x] `cargo test -p spidergit-domain --features ts-bindings --locked` (5 new bindings
      generated and verified: `BulkOperationKind`, `BulkRowDisposition`, `BulkPreviewRow`,
      `BatchItemResult`, `BatchExecutionReport`).
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test`, `cargo build -p spidergit-desktop`.
- [x] Record evidence in `docs/evidence/29.md`.

## Real bug caught before shipping

The first implementation generated a batch id as a plain formatted string and queued child
actions under it directly. Every `journal_queue_action(Some(batch_id), ...)` call returned an
`Err` (the batch id didn't exist as a row anywhere, and `action.parent_id` has a real foreign
key to `batch(id)`), which the existing call pattern silently converts to `None` via `.ok()` —
so the batch ran successfully and reported correct per-item results, but **zero** actions were
ever actually linked to it. The new test asserting the linked count via a direct SQL query (not
trusting the report's own success) caught this. Fixed by adding `Catalog::create_batch` and
calling it before queuing any child action.

## Explicitly out of scope

Live progress streaming (queued/running counts updating in real time) and a UI to select a
selection, preview it, and watch it run are both deferred — this plan makes the execution layer
real and correct; sub-project E5 builds the UI on top of it.
