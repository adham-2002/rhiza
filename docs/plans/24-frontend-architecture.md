# 24 · TanStack Query adoption and a real weekly-report capability

**Goal** `App.tsx` actually uses the TanStack Query dependency it has carried since plan 20
(zero `useQuery`/`useMutation` calls existed before this plan) for its one piece of server
state — the dashboard snapshot — per `.claude/rules/desktop.md`'s "use TanStack Query for IPC
cache" rule. Separately, give plan 18.2's weekly-activity-report capability (tested and correct
in Rust since before this plan, per `docs/evidence/18.md`) a real, reachable entry point, rather
than leaving `ActivityView.tsx`'s own TypeScript computation as the only thing a user can see.

**Requires** [06](06-dashboard.md) · [18](18-insights.md)

**Read** `docs/evidence/18.md` (this plan's second half directly addresses its gap) ·
`.claude/rules/desktop.md`.

## Problem

- `App.tsx` held the dashboard snapshot in a plain `useState`, manually refetched it in an
  `useEffect`, and every one of its ~20 mutation call sites updated that state by hand after
  each IPC call — despite `@tanstack/react-query` being installed and `QueryClientProvider`
  mounted since plan 20. The caching/invalidation/loading-state layer the dependency exists for
  was never used.
- `ActivityView.tsx` computes a 14-day activity dashboard (day buckets, author avatars, health
  ring, group mix) from the already-fetched `InventoryRow[]` snapshot — a legitimate UI feature
  in its own right, but a *different* thing from plan 18.2's weekly report (which needs real
  per-commit history, not just each repo's single last-commit timestamp) and was never connected
  to it. `build_weekly_report` had no caller anywhere in the shipped app.

## 24.1 · TanStack Query for the dashboard snapshot

- [x] `App` now owns its own `QueryClient` (via `useState(() => new QueryClient(...))`) and wraps
      its content in `QueryClientProvider`, rather than relying on a wrapper only present in
      `main.tsx` — this keeps `<App />` self-contained for both production and the existing tests
      that render it directly.
- [x] The dashboard snapshot is now a `useQuery(["dashboardSnapshot"], snapshotLoader)`; its
      initial manual fetch in a `useEffect` is removed (the query owns that).
- [x] `runMutation`'s internals now route through a `useMutation` + `queryClient.setQueryData`
      instead of a raw `setSnapshot` — every one of its ~20 existing call sites is unchanged
      (same signature, same behavior), so this is a scoped internal-plumbing change, not a
      rewrite of the mutation call sites themselves.
- [x] `main.tsx` no longer wraps `<App />` in its own `QueryClientProvider` (now redundant and
      would have been shadowed by `App`'s own).

## 24.2 · A real weekly-report capability

- [x] `RepoActivitySummary` and `WeeklyActivityReport` moved from `crates/application/src/report.rs`
      into `crates/domain/src/report.rs` with `ts-bindings` derives (they are IPC-exposed DTOs;
      `crates/application` isn't part of the ts-rs pipeline), re-exported from `application::report`
      so `build_weekly_report`'s signature is unchanged for its existing caller and tests.
- [x] Added `LocalInventoryService::get_weekly_activity_report`: gathers each trusted checkout's
      real commit log (bounded, scheduler-routed, same pattern as every other read since plan 21)
      into `RepoCommitInput`s and calls the existing, tested `build_weekly_report` — not a new
      reimplementation.
- [x] Exposed as a new Tauri command and `ipc.ts` function; `ActivityView.tsx` gained an
      **Export report** button that fetches it and copies the JSON, explicitly scoped as a
      separate capability from the 14-day dashboard it sits next to (not a replacement — the
      dashboard's visualization needs different, finer-grained data than the weekly report
      produces, so merging them would have been a regression, not a fix).
- [x] A real boundary bug was caught by the new test before shipping: passing `now_epoch` as both
      the report's `window_end_epoch` and `now_epoch` argument excludes a commit made in the same
      second as the call, because the window is half-open `[start, end)`. Fixed by passing
      `now_epoch + 1` as the window's exclusive end.

## 24.3 · Verification

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D
      warnings`, `cargo test --workspace --locked` (47/47, +1 new test exercising the real
      commit-log path through 2 live fixture repos).
- [x] `cargo test -p spidergit-domain --features ts-bindings --locked` (new `RepoActivitySummary.ts`/
      `WeeklyActivityReport.ts` bindings generated and verified against drift).
- [x] `pnpm typecheck`, `pnpm lint`, `pnpm test` (5/5 unchanged — the TanStack Query migration
      changed no externally-visible mutation behavior).
- [x] `cargo build -p spidergit-desktop` from `apps/desktop/src-tauri`.
- [x] Record evidence in `docs/evidence/25.md`.

## Explicitly out of scope

A full rewrite of every mutation call site to `useMutation` directly (rather than through the
`runMutation` wrapper) was considered and rejected as unnecessary risk for a 2875-line file with
no behavior to gain from it — `runMutation`'s signature already gives every call site the
loading/error/success semantics `useMutation` would, and it now stores its result through
TanStack Query's cache either way.
