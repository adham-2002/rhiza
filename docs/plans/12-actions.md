# 12 · Operation journal and sync

**Goal** Make every external action traceable and prevent silent merges.

**Requires** [07](07-organization.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/storage/src/journal.rs, crates/git/src/{sync.rs,launch.rs}, crates/application/src/sync.rs, apps/desktop/src/features/{activity,actions}/`

**Focused suite** `pnpm verify:plan 12` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 12.1 · Journal

- [ ] **Reproduce** Crash after starting an operation but before saving the result. Capture the failing assertion or baseline observation.
- [ ] Insert a sanitized plan before side effects.
- [ ] Implement the operation state machine in the safety guide, bounded diagnostics and activity view with last 200 actions, failure filters and safe copy.
- [ ] Mark abandoned operations interrupted after checking ownership.
- [ ] **Verify** A restart never replays an operation. Logging failure blocks writes. Copy excludes credentials, raw payloads and private messages.
- [ ] Record the test name, command, result and remaining manual checks for 12.1.

## 12.2 · Fetch and pull

- [ ] **Reproduce** Use a temporary bare remote with clean, behind, dirty, diverged and no-upstream clones. Capture the failing assertion or baseline observation.
- [ ] Probe with ls-remote and distinguish an empty remote from transport failure.
- [ ] Implement fetch for a selected remote.
- [ ] For pull, recheck clean state and upstream, fetch, compare ancestry and fast-forward only to the reviewed target.
- [ ] Disable auto-stash and recursive submodule changes.
- [ ] **Verify** A clean branch advances. Divergence, missing upstream, changed target or dirty worktree blocks integration. Refresh shows updated tracking evidence even after a blocked merge.
- [ ] Record the test name, command, result and remaining manual checks for 12.2.

## 12.3 · Local launch

- [ ] **Reproduce** Try a missing editor and a path containing spaces, Arabic and shell metacharacters. Capture the failing assertion or baseline observation.
- [ ] Resolve approved launchers for VS Code, Cursor, Windows Terminal and Explorer.
- [ ] Use direct executable arguments and checked working directories.
- [ ] Avoid shell wrappers.
- [ ] Display a configure action for missing binaries.
- [ ] **Verify** Each available launcher opens the selected copy. A missing launcher leaves a recoverable diagnostic. No command text executes from a path.
- [ ] Record the test name, command, result and remaining manual checks for 12.3.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/12.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [13](13-clone.md) · [14](14-writes.md) · [18](18-insights.md).
