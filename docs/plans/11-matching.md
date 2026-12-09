# 11 · Reconciliation

**Goal** Show where each repository lives without merging unrelated work.

**Requires** [07](07-organization.md) · [09](09-github.md) · [10](10-gitlab.md)

**Read** [Design contract](../design/providers.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/domain/src/{remote_key.rs,matching.rs}, crates/storage/src/links.rs, crates/application/src/reconcile.rs, apps/desktop/src/features/matching/`

**Focused suite** `pnpm verify:plan 11` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 11.1 · Remote normalization

- [ ] **Reproduce** Compare SCP-style SSH, ssh://, HTTPS, an SSH alias, a credential-bearing URL and the same leaf on two hosts. Capture the failing assertion or baseline observation.
- [ ] Parse structurally, strip userinfo and terminal .git, preserve nested namespaces, instance prefixes and meaningful ports.
- [ ] Resolve aliases only via explicit mappings.
- [ ] Keep fetch and push endpoints separate.
- [ ] Apply provider-specific case rules.
- [ ] **Verify** Equivalent verified endpoints converge. Unmapped aliases prompt review. A credential never appears in display text.
- [ ] Record the test name, command, result and remaining manual checks for 11.1.

## 11.2 · Resolution

- [ ] **Reproduce** Import two clones, a linked worktree, origin fork, upstream parent and a second provider mirror. Capture the failing assertion or baseline observation.
- [ ] Follow matching precedence in the provider guide.
- [ ] Maintain many-to-many links by remote name and direction.
- [ ] Review uncertain matches side by side.
- [ ] Allow link, ignore, detach and undo.
- [ ] Keep provider IDs independent even for mirrors.
- [ ] **Verify** Two clones have separate dirty flags. No fork/parent collapse. A moved remote with stable ID retains user metadata. Identical names never trigger automatic linking.
- [ ] Record the test name, command, result and remaining manual checks for 11.2.

## 11.3 · Inventory views

- [ ] **Reproduce** Simulate a lost account, disconnected drive and missing local copy. Capture the failing assertion or baseline observation.
- [ ] Derive available locally, remote only, no remote, unresolved, missing and stale states.
- [ ] Show last verification and source coverage.
- [ ] Make clone available only for verified remote targets.
- [ ] Add provider, account and visibility filters.
- [ ] **Verify** Totals reconcile by unit. Unknown access does not become deletion. Repeating reconciliation produces zero new links.
- [ ] Record the test name, command, result and remaining manual checks for 11.3.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/11.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [13](13-clone.md) · [17](17-mcp.md).
