# 26 · Real clone execution

**Goal** Close the gap recorded in `docs/evidence/13.md`: the app can actually clone a
repository. Before this plan, `GitOperation` had no `Clone` variant and nothing in
`crates/application` ever ran `git clone` — only destination-planning (13.1) existed.

**Requires** [11](11-matching.md) · [12](12-actions.md) · [13](13-clone.md)

**Read** `docs/evidence/13.md` (the gap this plan closes) · `crates/git/src/clone.rs` (13.1's
existing, reused destination planner).

## 13.2 · Execution (plan 13's own numbering)

- [x] `LocalInventoryService::clone_repository` (new `crates/application/src/clone.rs`):
      validates the source URL (HTTPS, SSH, or `file://` only; rejects option-like or
      control-character strings), reuses `plan_clone_destinations` for the destination.
- [x] Creates an exclusive staging directory with a *sibling* ownership-record file (not a file
      inside the staging directory — `git clone` refuses a non-empty destination, which a first
      implementation attempt discovered the hard way: see the real bug caught below).
- [x] Runs `git clone` through `OperationScheduler::run_action` with `OperationClass::Clone`
      (180s timeout, scheduler-enforced 2-concurrent-clone limit — both already existed from
      plan 21/the original scheduler, just never exercised by a real clone before).
- [x] Verifies the clone actually produced a `.git` directory before proceeding.
- [x] Re-checks the destination for a collision immediately before promoting (protects against a
      folder created externally after the original destination plan, per 13.1's own
      requirement) and promotes via `std::fs::rename` (no-replace: re-checked just before, and
      Windows' own rename semantics refuse to replace a non-empty directory regardless).
- [x] On a failed promotion, the staging directory is deliberately **not** deleted — reported as
      a named recovery location in the error message, not silently discarded, since it may be
      the only complete copy of the clone.
- [x] Registers, scans, and trusts the result only after promotion succeeds, by re-running the
      same `scan_and_persist_root` the normal discovery path uses (not a parallel
      reimplementation) and then calling the existing `trust_item_and_scan`.
- [x] Exposed as a Tauri command (`clone_repository`) and an `ipc.ts` function
      (`cloneRepository`). No UI calls it yet — a clone entry point (destination picker, URL
      input, progress feedback) is itself a UI design task, deferred to sub-project E3.

## Verification

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo test --workspace --locked` (54/54, +3 new, against a real local source
      repository and a real registered destination root — no mocks).
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test`, `cargo build -p spidergit-desktop`.
- [x] Record evidence in `docs/evidence/27.md`.

## Real bug caught before shipping

The first implementation pre-created the staging directory and wrote its ownership-record marker
*inside* it before cloning, making the destination non-empty — `git clone` refuses to clone into
an existing non-empty directory and failed every time. The new end-to-end test (which actually
clones a real fixture repository and checks for a promoted `.git` directory, not just a success
return value) caught this immediately. Fixed by writing the ownership marker as a sibling file
and letting `git clone` create the staging directory itself.

## Explicitly out of scope

Handling clone progress reporting (percentage, current phase) and a UI flow to initiate a clone
are both deferred to sub-project E3. This plan makes the backend capability real and correct,
nothing more.
