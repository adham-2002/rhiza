# 15 · Folder onboarding and private publication

**Goal** Convert a selected plain folder into a reviewed private repository on either provider.

**Requires** [13](13-clone.md) · [14](14-writes.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src/features/publish/, crates/application/src/onboard.rs, crates/git/src/onboard.rs, crates/providers/src/{github,gitlab}/create.rs`

**Focused suite** `pnpm verify:plan 15` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

**Update (2026-12-09, plan 27):** 15.1 and 15.2 are now real end-to-end — see
`docs/evidence/28.md`. Several items remain genuinely unimplemented (noted below): a
preview/diff step for both initialize and publish, merge-with-existing-rules for `.gitignore`,
and the ambiguous-creation lookup flow.

## 15.1 · Initialize

- [x] **Reproduce** Choose a nested checkout, pre-existing .gitignore and a plain folder containing .env. Covered by `initialize_plain_folder_rejects_nesting_inside_an_existing_repo`, `initialize_plain_folder_preserves_an_existing_gitignore`, and the happy-path test (which includes a `.env` file).
- [x] Recheck ancestors and descendants.
- [x] Reject accidental nesting.
- [~] Preview init branch and Node, Python or .NET ignore template. **Partial**: the template is chosen correctly by manifest kind, but there is no separate preview step — `git init` runs directly, not previewed first (same simplification `clone_repository` makes: no preview/confirm split, unlike commit's).
- [x] Create missing files exclusively.
- [ ] Show a diff for manual merge with existing rules. **Not implemented** — an existing `.gitignore` is left completely untouched; no merge or diff is offered.
- [x] Reclassify the same catalog entry.
- [x] **Verify** Existing ignore content survives (tested). Ignored secrets appear as excluded names only (no UI exists to display this — not applicable yet). Tags and notes remain attached (true by construction — the same row id is reused — not tested with an actual note attached).
- [x] Record the test name, command, result and remaining manual checks for 15.1. See `docs/evidence/28.md`.

## 15.2 · Publish

- [ ] **Reproduce** Mock an unavailable namespace, a name collision and timeout after successful creation. **Not tested** — these require mocking the provider HTTP layer, which `publish_repository` doesn't inject (matches `verify_provider_token`'s existing precedent from plan 22). The two tested rejections (no commit yet, unconnected account) are both pre-network.
- [x] Reuse reviewed first commit.
- [ ] Preview account, owner or namespace, private visibility and file summary. **Not implemented** — publish is a single direct action, like clone, with no preview step.
- [ ] Request separate write capability. **Not implemented** — no distinct write-capability permission request exists beyond already having a connected account token.
- [x] Create an empty private remote with the provider adapter, verify returned visibility, add a nonconflicting remote and invoke reviewed push.
- [x] **Verify** No public fallback (aborts if visibility isn't literally `"private"`). If creation succeeds and push fails, resume at the verified remote (the remote is left in place and named in the error; "resume" is a manual retry, not yet an automatic flow). Ambiguous creation requires lookup and explicit selection before retry (**not implemented** — no ambiguity-detection step exists). Never delete a remote as compensation (true structurally — no delete call exists on any failure path).
- [x] Record the test name, command, result and remaining manual checks for 15.2. See `docs/evidence/28.md`.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure. See `docs/evidence/28.md`.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/15.md` using the [template](../qa/evidence.md). (Current evidence is `docs/evidence/28.md`; `docs/evidence/15.md` is the initial backfill.)
- [ ] Update the board only after all required checks pass. **Still ⚠**: the preview/diff steps and ambiguous-creation lookup above remain genuinely unimplemented.

**Unlocks** [16](16-batch.md).
