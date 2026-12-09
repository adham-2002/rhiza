# 18 · Search and reports

**Goal** Find code across selected local copies and explain project activity.

**Requires** [07](07-organization.md) · [12](12-actions.md)

**Read** [Design contract](../design/interfaces.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/git/src/search.rs, crates/application/src/report.rs, apps/desktop/src/features/{search,reports}/`

**Focused suite** `pnpm verify:plan 18` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 18.1 · Search

- [x] **Reproduce** Search a literal beginning with a dash, a Unicode term and an excessive match set. Capture the failing assertion or baseline observation. (`ripgrep_argv_safely_handles_leading_dash_and_unicode`; the 500-match cap is enforced both by `--max-count` per file and a global cap across all checkouts in `search_code`, per plan 29.)
- [x] Resolve a trusted ripgrep binary. (`resolve_trusted_ripgrep`, PATH-only, boundary-checked against the checkout dir — plan 29.)
- [x] Use JSON output and literal matching by default, explicit regex mode, no symlink traversal, selected trusted roots only, 500-match cap and 10-second cancellation. Ripgrep's own default ignore-file handling applies; this was not independently re-verified. (plan 29)
- [ ] Group by project and open a line in the configured editor. Grouping by checkout is implemented (`SearchMatch.checkoutLabel`); "open a line in the configured editor" is UI work, deferred to sub-project E2.
- [x] **Verify** Matches identify the correct checkout. Partial and capped results are visible. No snippets persisted (results are returned, never written to the catalog). Missing ripgrep disables only code search (`IpcErrorCode::Unavailable`, every other command unaffected). (plan 29)
- [x] Record the test name, command, result and remaining manual checks for 18.1. See `docs/evidence/30.md`. The remaining manual check is end-to-end exercise through a search UI, which does not exist yet (sub-project E2).

## 18.2 · Report

- [ ] **Reproduce** Build two clones with shared commits, an unborn repo, shallow history and an inactive project. Capture the failing assertion or baseline observation.
- [ ] Compute distinct reachable commit OIDs per logical repository for a local-time week using committer time.
- [ ] Separate no upstream from ahead.
- [ ] Flag last reachable commit older than 30 days.
- [ ] Export versioned JSON with range, timezone, provenance and incomplete flags.
- [ ] **Verify** Duplicate clones do not double-count. A boundary commit belongs to exactly one interval. No activity and unknown history differ. Export omits paths, emails and credentials by default.
- [ ] Record the test name, command, result and remaining manual checks for 18.2.

## Exit gate

- [ ] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [ ] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/18.md` using the [template](../qa/evidence.md).
- [ ] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [19](19-release.md).
