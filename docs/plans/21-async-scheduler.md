# 21 · Wire the operation scheduler into the catalog mutation path

**Goal** Every Git-invoking path in `LocalInventoryService` goes through `OperationScheduler`
(bounded concurrency, per-repo exclusive lock, real cancellation) instead of holding the catalog
`Mutex` for the full duration of a Git subprocess. Batch operations (`fetch_all`, `refresh_all`)
run items concurrently instead of serially, and both support real cancellation from the UI.

**Requires** [06](06-dashboard.md) · [12](12-actions.md)

**Read** [Architecture](../architecture/overview.md) · `crates/application/src/scheduler.rs`
(already fully implemented and unit-tested, but unused by any caller) · `docs/evidence/21.md` from
the prior session (secret-review / hostile-config bypass fixes — unrelated to this plan; this
plan's evidence goes in `docs/evidence/22.md` since 21 is taken by that prior fix).

## Problem

- `fetch_all` and `refresh_all` hold `self.catalog.lock()` for one giant synchronous loop,
  running each repo's Git fetch/status serially (up to 60s each). Every other command that needs
  the catalog — including a plain `get_dashboard_snapshot` click — blocks for the full batch
  duration because they share one `Mutex<Catalog>`.
- Every mutation path (`fetch_item`, `pull_fast_forward`, `push_current_branch`,
  `stage_and_commit`) holds the same catalog lock across its own Git subprocess call, for the
  same reason, one item at a time.
- `OperationScheduler` (6 read slots, 3 action slots, max 2 concurrent clones, per-common-git-dir
  exclusive lock, cancellable queueing) is constructed, `.manage()`d, and exposed via
  `cancel_job`, but no command ever calls `register_job_token`, `run_read`, or `run_action` — so
  `cancel_job` can only ever return `false`, and nothing actually bounds concurrency or prevents
  two mutations racing on the same repo.

## 21.1 · Release the catalog lock around subprocess calls

- [x] In every `LocalInventoryService` method that runs a Git subprocess
      (`fetch_item`, `pull_fast_forward`, `push_current_branch`, `stage_and_commit`), restructure
      to: lock catalog → build registry + read whatever DB state is needed → **drop the lock** →
      run the Git operation → **re-acquire the lock** → journal/refresh/build snapshot.
- [x] Add a storage query to fetch one item's `common_git_dir_key` (already persisted by
      discovery; currently never read back) so it can be used as the scheduler's exclusive-lock
      key.

## 21.2 · Route every Git-invoking call through the scheduler

- [x] Add `scheduler: &OperationScheduler` as a parameter to the `LocalInventoryService` methods
      above (not stored as a field — kept as an explicit dependency passed in from the thin Tauri
      command layer, matching the existing architecture).
- [x] Wrap single-item mutations in `scheduler.run_action(class, common_git_dir_key, cancel, ...)`
      with the matching `OperationClass` (`Fetch`, `Push`, `LocalMutation`).
- [x] Wrap read-only snapshot/detail fetches in `scheduler.run_read(...)`.

## 21.3 · Parallelize and make batch operations cancellable

- [x] Rewrite `fetch_all` / `refresh_all` to: snapshot the trusted item list once (briefly locking
      the catalog), spawn one OS thread per item that acquires the catalog lock only for its own
      short journal/refresh step, each wrapped in `scheduler.run_action`/`run_read` so the
      scheduler's slot limits bound real concurrency, then join all threads before building the
      final snapshot.
- [x] Register each batch run's shared `CancelToken` under a well-known job id
      (`"fetch_all"` / `"refresh_all"`) via `scheduler.register_job_token` before dispatch, so the
      existing `cancel_job` Tauri command can actually stop an in-flight batch.

## 21.4 · Frontend wiring

- [x] Add a visible **Stop** action next to "Fetch all" / "Refresh all" while one is running,
      calling the existing `cancel_job` command with the matching job id.
- [x] Update `ipc.ts` / `App.tsx` only as needed to surface the Stop control; no other UI change.

## 21.5 · Verification

- [x] `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo fmt --all -- --check`.
- [x] New test: two long-running single-item mutations on *different* repos run concurrently
      (not serialized by the catalog mutex) and a batch fetch is observably cancellable mid-run.
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test`.
- [x] Record evidence in `docs/evidence/22.md`.
