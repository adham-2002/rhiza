# 10 · GitLab adapter

**Goal** Support GitLab.com and explicitly configured self-managed hosts with nested namespaces.

**Requires** [08](08-providers.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/providers/src/gitlab/{mod.rs,models.rs}, crates/providers/tests/gitlab.rs, apps/desktop/src/features/accounts/GitLab.tsx`

**Focused suite** `pnpm verify:plan 10` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 10.1 · Inventory

- [ ] **Reproduce** Model group/subgroup/service and another group with the same leaf name, plus an identically numbered project on another host. Capture the failing assertion or baseline observation.
- [ ] Validate the HTTPS instance base including any path prefix.
- [ ] Resolve /api/v4/user then GET /api/v4/projects?membership=true&per_page=100.
- [ ] Preserve path_with_namespace, project ID, namespace ID, visibility, archived state and both clone URLs.
- [ ] **Verify** All three remain distinct. Full path survives nested groups. A membership-limited listing explains its scope.
- [ ] Record the test name, command, result and remaining manual checks for 10.1.

## 10.2 · Compatibility

- [ ] **Reproduce** Simulate an instance without total-count headers, a forbidden group and invalid TLS. Capture the failing assertion or baseline observation.
- [ ] Follow trusted next links or documented next-page headers.
- [ ] Handle endpoint-specific pagination limits with an incomplete status.
- [ ] Map permissions and namespace-based private creation.
- [ ] Refuse insecure TLS and foreign redirects.
- [ ] **Verify** Contract suite passes on both host profiles. Repeated page cursors stop safely. An unsupported create operation leaves read access working.
- [ ] Record the test name, command, result and remaining manual checks for 10.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/10.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [11](11-matching.md).
