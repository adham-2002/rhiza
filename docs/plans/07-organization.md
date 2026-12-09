# 07 · Workspaces and collections

**Goal** Organize multiple repositories under one product while keeping work and personal identities separate.

**Requires** [06](06-dashboard.md)

**Read** [Design contract](../design/catalog.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src/features/{workspaces,collections,projects}/, crates/storage/src/organization.rs, crates/domain/src/filters.rs, crates/application/src/organization.rs`

**Focused suite** `pnpm verify:plan 07` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 07.1 · Product grouping

- [ ] **Reproduce** Group web, API and mobile repositories into one product, then split one out. Capture the failing assertion or baseline observation.
- [ ] Create, rename, archive and restore projects.
- [ ] Assign repository records and plain folders.
- [ ] Show per-repository state and a project rollup.
- [ ] Allow reversible manual merge and split via transactional link changes.
- [ ] Preview affected notes and assignments.
- [ ] **Verify** Three repositories still have independent Git states. Undo restores membership without touching disk. Archived projects remain searchable.
- [ ] Record the test name, command, result and remaining manual checks for 07.1.

## 07.2 · Collections

- [ ] **Reproduce** Pin a project, tag two repos, edit a private note and restart. Capture the failing assertion or baseline observation.
- [ ] Implement many-to-many groups, tags, notes, pins and saved views.
- [ ] Use AND between filter types and OR within a type.
- [ ] Persist sort and view definitions.
- [ ] Provide an ungrouped view and bulk assignment preview.
- [ ] **Verify** Reproduce four groups across 27 folders. Filters survive restart. Deleting a group leaves every repository and note.
- [ ] Record the test name, command, result and remaining manual checks for 07.2.

## 07.3 · Identity

- [ ] **Reproduce** Assign conflicting workspaces to overlapping roots and attempt a commit preview. Capture the failing assertion or baseline observation.
- [ ] Resolve explicit checkout override then workspace identity then effective Git identity.
- [ ] Require resolution for conflicts.
- [ ] Show author email, authenticated account and SSH alias separately.
- [ ] Scope name and email to app commits only.
- [ ] Use existing SSH aliases and agents.
- [ ] **Verify** Switching accounts cannot silently change author. No global Git config change. A workspace with no identity has an explicit fallback warning.
- [ ] Record the test name, command, result and remaining manual checks for 07.3.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/07.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [11](11-matching.md) · [12](12-actions.md) · [18](18-insights.md).
