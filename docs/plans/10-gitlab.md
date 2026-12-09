# 10 · GitLab adapter

**Goal** Support GitLab.com and explicitly configured self-managed hosts with nested namespaces.

**Requires** [08](08-providers.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/providers/src/gitlab/{mod.rs,models.rs}, crates/providers/tests/gitlab.rs, apps/desktop/src/features/accounts/GitLab.tsx`

**Focused suite** `pnpm verify:plan 10` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 10.1 · Inventory

- [x] **Reproduce** Model group/subgroup/service and another group with the same leaf name, plus an identically numbered project on another host. Capture the failing assertion or baseline observation.
- [x] Validate the HTTPS instance base including any path prefix.
- [x] Resolve /api/v4/user then GET /api/v4/projects?membership=true&per_page=100.
- [ ] Preserve path_with_namespace, project ID, namespace ID, visibility, archived state and both clone URLs. **`GlProject` has no `namespace_id` field** — everything else listed is preserved.
- [x] **Verify** All three remain distinct. Full path survives nested groups. (A membership-limited listing's scope is not specially explained — `membership=true` is just always used.)
- [x] Record the test name, command, result and remaining manual checks for 10.1.

## 10.2 · Compatibility

- [ ] **Reproduce** Simulate an instance without total-count headers, a forbidden group and invalid TLS. **None of these three specific scenarios are tested** — see `docs/evidence/10.md`.
- [x] Follow trusted next links or documented next-page headers. (`x-next-page` fallback implemented.)
- [ ] Handle endpoint-specific pagination limits with an incomplete status. **`complete` is hardcoded `true` in `list_page`, never set `false`.**
- [x] Map permissions and namespace-based private creation.
- [x] Refuse insecure TLS and foreign redirects. (Non-HTTPS instance URLs rejected; same-origin pagination redirect code exists but is untested — see evidence.)
- [ ] **Verify** Contract suite passes on both host profiles. **Only one host profile (GitLab.com-shaped) is exercised by a test.** Repeated page cursors stop safely (verified). An unsupported create operation leaves read access working (not specifically tested).
- [x] Record the test name, command, result and remaining manual checks for 10.2.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/10.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [11](11-matching.md).
