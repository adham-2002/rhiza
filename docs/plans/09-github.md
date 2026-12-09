# 09 · GitHub adapter

**Goal** Catalog user, collaborator and organization repositories with explicit visibility.

**Requires** [08](08-providers.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/providers/src/github/{mod.rs,models.rs}, crates/providers/tests/github.rs, apps/desktop/src/features/accounts/GitHub.tsx`

**Focused suite** `pnpm verify:plan 09` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 09.1 · Inventory

- [x] **Reproduce** Mock private, public, archived and forked repositories split across three pages. Capture the failing assertion or baseline observation.
- [x] Resolve the authenticated user.
- [x] Fetch GET /user/repos with explicit affiliation and visibility, per_page=100.
- [x] Follow same-origin next links.
- [x] Map immutable ID, full name, parent, clone URLs, permissions and timestamps.
- [~] Keep API version configurable and tested. **Hardcoded to `"2022-11-28"` in `GitHubAdapter::new`** — no constructor parameter or setting exposes it; sent correctly as a header either way.
- [x] **Verify** A 205-item fixture appears once per accessible ID. A fork stays separate from its parent. (Limited token scope is distinguished in the adapter's error mapping, but there is no UI to visibly label it — no dedicated account view exists.)
- [x] Record the test name, command, result and remaining manual checks for 09.1.

## 09.2 · Ownership and errors

- [x] **Reproduce** Mock SSO restriction, 401, denied organization, rate-limited 403 and a renamed repo. Capture the failing assertion or baseline observation.
- [x] Distinguish authentication, authorization and throttling from headers and body.
- [ ] Preserve old aliases on rename. **Not implemented** — see `docs/evidence/09.md`.
- [x] Resolve personal versus organization creation targets and expose private-create capability only where available.
- [ ] **Verify** A rename keeps notes. **Not possible without the above.** Denial never produces a false empty list (verified). Mock-only evidence (labelled as such).
- [x] Record the test name, command, result and remaining manual checks for 09.2.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/09.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [11](11-matching.md).
