# 03 · Git process boundary

**Goal** Run typed operations on trusted targets with cancellation and bounded output.

**Requires** [01](01-foundation.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/{operation.rs,runner.rs,windows.rs,trust.rs}, crates/application/src/scheduler.rs, apps/desktop/src-tauri/src/commands/git.rs`

**Focused suite** `pnpm verify:plan 03` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 03.1 · Trust and scope

- [x] **Reproduce** Pass an unknown ID, replaced junction, hostile Git config and an option-like remote to the boundary. Capture the failing assertion or baseline observation.
- [x] Resolve IDs through registered roots, recheck canonical containment and directory identity immediately before launch.
- [x] Treat new repos as untrusted until approved.
- [x] Disable automatic execution for quarantined items.
- [x] Resolve trusted git.exe outside project directories.
- [x] Clear inherited Git routing overrides.
- [x] **Verify** No process starts for denied targets. Only named operations are exposed. No generic run_git, shell or unrestricted filesystem IPC.
- [x] Record the test name, command, result and remaining manual checks for 03.1.

## 03.2 · Process lifetime

- [x] **Reproduce** Use a stub that writes to both pipes and starts a sleeping descendant. Capture the failing assertion or baseline observation.
- [x] Spawn with argv, hidden console, stdin closed, prompts disabled and bounded concurrent pipe readers.
- [x] Use a Windows Job Object for child cleanup.
- [x] Return bounded raw bytes internally for Rust parsing (never expose raw Git bytes over IPC).
- [x] Kill and reap on timeout, cancellation or app exit.
- [x] Distinguish truncated output from success.
- [x] **Verify** No orphan or console flash. Both pipes drain. Cancellation and timeout have different codes. Oversized output never becomes a clean status.
- [x] Record the test name, command, result and remaining manual checks for 03.2.

## 03.3 · Scheduling

- [x] **Reproduce** Queue 27 reads and cancel a queued operation while a write owns one repository. Capture the failing assertion or baseline observation.
- [x] Implement six scan slots, three action slots with at most two clones, exclusive mutation per common Git directory.
- [x] Coalesce equivalent reads.
- [x] Tag events by request ID and generation.
- [x] Use the timeout table.
- [x] **Verify** One failure leaves 26 results. Queued cancellation spawns nothing. A stale event cannot overwrite a newer row.
- [x] Record the test name, command, result and remaining manual checks for 03.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/03.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [04](04-discovery.md) · [05](05-status.md).
