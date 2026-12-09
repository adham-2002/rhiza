# 04 · Discovery

**Goal** Find projects without crawling dependencies or modifying unknown folders.

**Requires** [02](02-storage.md) · [03](03-runner.md)

**Read** [Design contract](../design/catalog.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/discovery.rs, crates/domain/src/discovery.rs, crates/application/src/discovery.rs, apps/desktop/src/features/roots/RootPicker.tsx`

**Focused suite** `pnpm verify:plan 04` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 04.1 · Root registration

- [x] **Reproduce** Choose overlapping roots, a case variant of a drive letter and a nested folder inside an existing checkout. Capture the failing assertion or baseline observation.
- [x] Use a native folder chooser.
- [x] Save display path and filesystem identity.
- [x] Check ancestors before registration.
- [x] Expose depth default 3, exclusion preview, remove and rescan.
- [x] Removing a root detaches catalog scope only.
- [x] **Verify** Duplicates resolve once. A removed drive shows unavailable. Removing a root leaves all user files intact.
- [x] Record the test name, command, result and remaining manual checks for 04.1.

## 04.2 · Traversal

- [x] **Reproduce** Construct .git directories, gitfiles, a broken gitfile, a loop, a denied directory and an excluded subtree. Capture the failing assertion or baseline observation.
- [x] Walk breadth first from depth zero.
- [x] Skip reparse points, .git internals, node_modules, dist, target, .venv and configured paths.
- [x] Stop at Git boundaries.
- [x] Validate gitfile targets before trusting them.
- [x] Classify bare repos separately and linked worktrees as distinct checkouts.
- [x] **Verify** No traversal outside roots. Corruption and permission failures appear individually. Bare repos have no worktree actions.
- [x] Record the test name, command, result and remaining manual checks for 04.2.

## 04.3 · Folder candidates

- [x] **Reproduce** Create a Node monorepo, a Python folder, a .NET project and a plain notes directory. Capture the failing assertion or baseline observation.
- [x] Detect package.json, pyproject.toml, requirements.txt, solution and project files.
- [x] Keep plain folders opt-in via manual add.
- [x] Group nested manifests under the nearest project while still detecting independent Git boundaries.
- [x] Reconcile moves only by reliable file identity or user relink.
- [x] **Verify** A new scan preserves tags on a verified move. A replacement folder at the same path needs trust again.
- [x] Record the test name, command, result and remaining manual checks for 04.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/04.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [05](05-status.md).
