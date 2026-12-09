# 23 · Repository and evidence hygiene

**Goal** Fix the output-truncation hard failure that makes a large repository permanently
unreadable, stop tracking a redundant 7.5 MiB archive, and backfill evidence for the seven plans
that had never had it recorded — which, on verification, turned out to be genuinely incomplete
rather than just undocumented.

**Requires** None directly; backfilled plans individually require their own prerequisites
already listed in `docs/plans/README.md`.

**Read** `docs/evidence/{09,10,13,14,15,16,18,19,20}.md` (several corrected by this plan) ·
`docs/plans/README.md` (corrected board).

## Problem

- `SpiderGit.rar` (7.5 MiB, ~97% of the repository's tracked bytes) has been committed since the
  initial commit and is a redundant snapshot of content already present in the working tree.
- `run_process_bounded` raised a hard `RunError::OutputTruncated` whenever a Git subprocess's
  stdout or stderr crossed its safety-bound byte limit — even though `parse_status_porcelain_v2_z`
  already degrades a truncated/malformed trailing record into `complete: false` rather than
  panicking. A large enough untracked tree or vendored-dependency directory made that repository
  permanently report itself as "corrupt" instead of showing a (correctly flagged) partial result.
- Plans 09, 10, 13, 14, 15, 16, and 18 had no evidence file at all, and — unlike every other
  plan — their own per-item checklists were found 100% unchecked (`[ ]` throughout) despite the
  board marking each ☑. Verifying them for real surfaced that 13 (clone execution), 14 (the
  review-gate safety property), 15 (publish orchestration), 16 (batch execution), and 18 (search
  execution) are genuinely unbuilt at the backend level, not merely lacking a UI.

## 23.1 · Repository hygiene

- [x] Remove `SpiderGit.rar` from the tracked working tree (`git rm --cached`) and add `*.rar`,
      `*.zip`, `*.7z` to `.gitignore`. (Purging it from git *history* would require rewriting and
      force-pushing `main`, which is a destructive operation on shared history — explicitly not
      done without separate explicit authorization; noted as a known limitation.)

## 23.2 · Output-truncation correctness

- [x] `RunOutput` now carries `stdout_truncated`/`stderr_truncated` flags instead of
      `run_process_bounded` returning a hard `RunError::OutputTruncated`. The bytes up to the
      safety bound are still returned and still valid; truncation is reported, not treated as
      failure, which lets `parse_status_porcelain_v2_z`'s existing graceful-degradation path
      actually run instead of never being reached.

## 23.3 · Evidence backfill (and honest correction where warranted)

- [x] Plans 09, 10: backfilled with real evidence; board kept ☑ (adapters genuinely implement
      and test their stated goals), with specific unimplemented sub-items (rename-alias
      preservation, GitLab namespace ID, pagination-incomplete status) called out rather than
      glossed over.
- [x] Plans 13, 14, 15, 16, 18: backfilled with real evidence; board corrected from ☑ to ⚠ since
      each plan's actual goal — not just its named Rust module — is not met. See each plan's
      evidence file for the precise gap and `docs/plans/README.md`'s legend.
- [x] Added a correction note to `docs/evidence/19.md`, whose "all 19 plans complete" closing
      claim does not hold; its own release-mechanics verification (build/test/sign-free-install)
      remains accurate.
- [x] Added a correction note to `docs/evidence/20.md` in a prior session (see that file) for the
      same class of issue, kept consistent here.

## 23.4 · Verification

- [x] `cargo test --workspace --locked` (covers the `RunOutput` behavior change via the rewritten
      `dual_pipe_drain_truncation_timeout_and_cancel_are_distinct` test), `cargo clippy
      --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all -- --check`.
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test` (no frontend behavior changes expected).
- [x] Record evidence in `docs/evidence/24.md`.

## Explicitly out of scope

Rebuilding the backend pieces found missing in plans 13/14/15/16/18 (clone execution, the
review-gated commit/push safety property, publish orchestration, batch execution, search
execution) is substantial new engineering, not hygiene — it is not attempted in this plan. Those
gaps are now documented precisely enough to scope as their own follow-on plan(s) before
sub-project E's UI work can be built on top of them.
