# 08 · Provider framework

**Goal** Connect multiple accounts through a stable capability contract.

**Requires** [02](02-storage.md) · [06](06-dashboard.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/providers/src/{lib.rs,auth.rs,sync.rs,http.rs}, apps/desktop/src/features/accounts/, crates/providers/tests/contract.rs`

**Focused suite** `pnpm verify:plan 08` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 08.1 · Adapter contract

- [ ] **Reproduce** Use a fake provider that can list repositories but cannot create them. Capture the failing assertion or baseline observation.
- [ ] Implement the provider contract, capability flags, host validation and error taxonomy in the provider guide.
- [ ] Keep raw response types private.
- [ ] Build account connect, test, rename, refresh and disconnect flows.
- [ ] **Verify** A list-only provider needs no UI fork. Unsupported controls show a reason. Unknown Git hosts remain usable locally.
- [ ] Record the test name, command, result and remaining manual checks for 08.1.

## 08.2 · Credentials

- [ ] **Reproduce** Connect two accounts on one host and simulate credential revocation. Capture the failing assertion or baseline observation.
- [ ] Use a native credential prompt or system authentication flow.
- [ ] Keep secrets in OS credential storage keyed by account UUID.
- [ ] Validate principal before binding.
- [ ] Separate inventory credentials from Git transport.
- [ ] Redact logs and reject cross-origin pagination.
- [ ] **Verify** One account can fail or disconnect independently. No token appears in SQLite, telemetry, IPC responses or exported diagnostics.
- [ ] Record the test name, command, result and remaining manual checks for 08.2.

## 08.3 · Sync engine

- [ ] **Reproduce** Fail page two after a successful initial sync. Retry with duplicate rows. Capture the failing assertion or baseline observation.
- [ ] Use ten-minute inventory TTL, manual refresh, cancellation, serial pagination per account and bounded host concurrency.
- [ ] Stage a complete generation before marking missing items.
- [ ] Honor server retry guidance and preserve last success.
- [ ] **Verify** No rows disappear on a partial response. Exact-page-size and more-than-200 tests pass. Disconnect removes the credential and hides account-private inventory.
- [ ] Record the test name, command, result and remaining manual checks for 08.3.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/08.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [09](09-github.md) · [10](10-gitlab.md).
