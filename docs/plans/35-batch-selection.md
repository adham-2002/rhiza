# Plan 35 — Batch selection (sub-project E, surface 4 of 4)

A "Select" mode and a bottom action bar on the main table, calling the already-real
`preview_batch`/`execute_batch_operation` backends (plan 28). Pure UI wiring — no new Rust, no
new Tauri command.

## Scope

- [x] 35.1 — A "Select" toggle in the table toolbar turns on row checkboxes in all three view
  modes (table, grid, compact). Checkboxes render only for rows in `filteredRows` — scoping
  selection to whatever the active nav/filter currently shows, per the approved design.
- [x] 35.2 — `features/batch/BatchActionBar.tsx`: a fixed bottom bar shown once ≥1 row is
  selected. An operation dropdown restricted to `refresh`/`fetch`/`safe_fast_forward` — `clone`
  and `metadata_assign` are never offered, since the backend rejects them outright. "Preview"
  calls `preview_batch` and shows per-row disposition (blocked/skipped rows listed with their
  reason); "Run" (enabled only once previewed, and only if ≥1 row is Eligible) calls
  `execute_batch_operation` and shows a succeeded/failed/skipped summary. Changing the operation
  after a preview resets back to needing a fresh preview, since the prior preview was for a
  different operation.
- [x] 35.3 — Switching nav tabs exits select mode entirely (clears both the mode and the
  selection) — matches the approved design ("selecting under Attention only offers Attention
  rows," enforced by exiting on nav change rather than trying to reconcile a stale selection
  against a new filter).

## A known gap, recorded rather than hidden

Changing a filter *within* the same nav tab (the search box, the group pills, the status pill)
does not retroactively prune a selection that's no longer visible under the new filter — only
switching nav tabs does. The approved design (plan 31) only specified nav-tab scoping explicitly;
intra-nav filter changes while mid-selection are a narrower edge case this plan doesn't handle.
Not fixed here because it adds meaningfully more state-tracking for a UI-polish edge case, not a
correctness bug — the backend's own `preview_batch` would still correctly reject/skip any item
that's no longer eligible regardless.

## Explicitly out of scope

- `Clone`/`MetadataAssign` as batch operations — the backend rejects them (plan 28).
- Live per-item progress during execution — `execute_batch_operation` returns a single final
  report, not a progress stream.

## Verification

- `pnpm typecheck`, `pnpm lint`, `pnpm test` — including 3 new unit tests for `BatchActionBar`
  (preview-before-run gating with per-row disposition display, resetting to idle when the
  operation changes after a preview, and the Clear button).
- No Rust changes — `cargo build -p spidergit-desktop` not re-run.
- See `docs/evidence/35.md` for what was and wasn't manually exercised.
