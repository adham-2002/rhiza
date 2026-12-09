# 09 · GitHub adapter

**Goal** Catalog user, collaborator and organization repositories with explicit visibility.

**Requires** [08](08-providers.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/providers/src/github/{mod.rs,models.rs}, crates/providers/tests/github.rs, apps/desktop/src/features/accounts/GitHub.tsx`

**Focused suite** `pnpm verify:plan 09` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 09.1 · Inventory

- [ ] **Reproduce** Mock private, public, archived and forked repositories split across three pages. Capture the failing assertion or baseline observation.
- [ ] Resolve the authenticated user.
- [ ] Fetch GET /user/repos with explicit affiliation and visibility, per_page=100.
- [ ] Follow same-origin next links.
- [ ] Map immutable ID, full name, parent, clone URLs, permissions and timestamps.
- [ ] Keep API version configurable and tested.
- [ ] **Verify** A 205-item fixture appears once per accessible ID. A fork stays separate from its parent. Limited token scope is visibly labelled.
- [ ] Record the test name, command, result and remaining manual checks for 09.1.

## 09.2 · Ownership and errors

- [ ] **Reproduce** Mock SSO restriction, 401, denied organization, rate-limited 403 and a renamed repo. Capture the failing assertion or baseline observation.
- [ ] Distinguish authentication, authorization and throttling from headers and body.
- [ ] Preserve old aliases on rename.
- [ ] Resolve personal versus organization creation targets and expose private-create capability only where available.
- [ ] **Verify** A rename keeps notes. Denial never produces a false empty list. Verify with a read-only test account if available and label mock-only evidence.
- [ ] Record the test name, command, result and remaining manual checks for 09.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/09.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [11](11-matching.md).
