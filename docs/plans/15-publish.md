# 15 · Folder onboarding and private publication

**Goal** Convert a selected plain folder into a reviewed private repository on either provider.

**Requires** [13](13-clone.md) · [14](14-writes.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src/features/publish/, crates/application/src/onboard.rs, crates/git/src/onboard.rs, crates/providers/src/{github,gitlab}/create.rs`

**Focused suite** `pnpm verify:plan 15` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 15.1 · Initialize

- [ ] **Reproduce** Choose a nested checkout, pre-existing .gitignore and a plain folder containing .env. Capture the failing assertion or baseline observation.
- [ ] Recheck ancestors and descendants.
- [ ] Reject accidental nesting.
- [ ] Preview init branch and Node, Python or .NET ignore template.
- [ ] Create missing files exclusively.
- [ ] Show a diff for manual merge with existing rules.
- [ ] Reclassify the same catalog entry.
- [ ] **Verify** Existing ignore content survives. Ignored secrets appear as excluded names only. Tags and notes remain attached.
- [ ] Record the test name, command, result and remaining manual checks for 15.1.

## 15.2 · Publish

- [ ] **Reproduce** Mock an unavailable namespace, a name collision and timeout after successful creation. Capture the failing assertion or baseline observation.
- [ ] Reuse reviewed first commit.
- [ ] Preview account, owner or namespace, private visibility and file summary.
- [ ] Request separate write capability.
- [ ] Create an empty private remote with the provider adapter, verify returned visibility, add a nonconflicting remote and invoke reviewed push.
- [ ] **Verify** No public fallback. If creation succeeds and push fails, resume at the verified remote. Ambiguous creation requires lookup and explicit selection before retry. Never delete a remote as compensation.
- [ ] Record the test name, command, result and remaining manual checks for 15.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/15.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [16](16-batch.md).
