# 19 · Release and updates

**Goal** Install, upgrade and recover a Windows build with reproducible evidence.

**Requires** [16](16-batch.md) · [17](17-mcp.md) · [18](18-insights.md)

**Read** [Design contract](../design/safety.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src-tauri/tauri.conf.json, .github/workflows/release.yml, docs/runbooks/windows.md`

**Focused suite** `pnpm verify:plan 19` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 19.1 · Candidate

- [ ] **Reproduce** Attempt an inconsistent version and install on a clean Windows VM without developer tooling. Capture the failing assertion or baseline observation.
- [ ] Validate package, Cargo and Tauri versions from one release version.
- [ ] Bundle required binaries (`spidergit-mcp.exe` with zero Node.js runtime) or document optional dependencies (`ripgrep`).
- [ ] Test install, launch, upgrade, tray behavior, quit, uninstall and user-data retention.
- [ ] Run the full verification matrix.
- [ ] **Verify** Record installer hash, build inputs and limitations. Git missing is actionable. Optional MCP and ripgrep failures do not block dashboard use.
- [ ] Record the test name, command, result and remaining manual checks for 19.1.

## 19.2 · Signed update

- [ ] **Reproduce** Try an invalid signature, missing feed, interrupted download and migration failure. Capture the failing assertion or baseline observation.
- [ ] Use a project-owned updater key, protected backup and HTTPS feed.
- [ ] Separate installer signing from updater signatures.
- [ ] Create a draft manifest and artifacts in staging.
- [ ] Test previous build to candidate with metadata backup and recovery.
- [ ] Keep production publication a separate owner action.
- [ ] **Verify** Tampered artifacts fail closed. Offline startup succeeds. Restore with a compatible binary and DB backup. Attach measured results and unresolved release blockers.
- [ ] Record the test name, command, result and remaining manual checks for 19.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/19.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** None.
