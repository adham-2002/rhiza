# 05 · Status and history

**Goal** Produce trustworthy, comparable status records for each checkout.

**Requires** [03](03-runner.md) · [04](04-discovery.md)

**Read** [Design contract](../design/catalog.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/parsers/{status.rs,log.rs}, crates/git/tests/fixtures/status/, crates/git/src/{status.rs,detail.rs}, crates/domain/src/status.rs`

**Focused suite** `pnpm verify:plan 05` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 05.1 · Byte fixtures

- [x] **Reproduce** Capture raw Git output for clean, unborn, detached, conflicted, renamed, partially staged, stashed and untracked paths. Capture the failing assertion or baseline observation.
- [x] Use the command and byte grammar in the catalog design.
- [x] Preserve NULs as binary fixtures with .gitattributes.
- [x] Handle XY independently, retain raw path IDs and consume the second rename path.
- [x] Distinguish missing upstream and unavailable counts.
- [x] **Verify** Assert exact counts and path round trips including Arabic, spaces, leading dash, tabs and a POSIX newline fixture. Coverage of parser branches reaches 80% or higher.
- [x] Record the test name, command, result and remaining manual checks for 05.1.

## 05.2 · Freshness

- [x] **Reproduce** Edit an unstaged file without touching HEAD or the index. Remove an upstream tracking ref. Capture the failing assertion or baseline observation.
- [x] Always rerun live status on explicit refresh.
- [x] Render cache age first.
- [x] Record scan time independently from fetch observation.
- [x] Use one status invocation per checkout on the list path.
- [x] Enrich remote metadata outside this path.
- [x] **Verify** New edit appears. Missing tracking data displays unknown. A failed refresh retains stale rows with a warning.
- [x] Record the test name, command, result and remaining manual checks for 05.2.

## 05.3 · Detail queries

- [x] **Reproduce** Open a large repo then immediately switch to a different row. Capture the failing assertion or baseline observation.
- [x] Load paged commits, changed paths, remotes and last fetch evidence on selection.
- [x] Use bounded machine-readable log formatting.
- [x] Resolve FETCH_HEAD through Git for linked worktrees and label mtime approximate.
- [x] Cancel obsolete requests.
- [x] **Verify** No cross-row detail leak. Unborn history is empty. Untracked directory counts are labelled as entries. Verify against three real checkouts read-only.
- [x] Record the test name, command, result and remaining manual checks for 05.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/05.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [06](06-dashboard.md).
