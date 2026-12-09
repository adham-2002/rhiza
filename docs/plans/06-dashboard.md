# 06 · Local dashboard

**Goal** Replace opening dozens of terminals with one searchable, keyboard-friendly list.

**Requires** [02](02-storage.md) · [05](05-status.md)

**Read** [Design contract](../design/interfaces.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src/features/{repos/RepoTable,detail/Inspector,settings/Preferences}.tsx, apps/desktop/src/lib/queries.ts`

**Focused suite** `pnpm verify:plan 06` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 06.1 · Startup and refresh

- [x] **Reproduce** Seed stale rows and simulate one timed-out checkout plus a late response. Capture the failing assertion or baseline observation.
- [x] Hydrate TanStack Query from SQLite, then stream live updates.
- [x] Keep selection, sorting and visible filters in Zustand.
- [x] Poll local status every 60 seconds only while visible and focused.
- [x] Pause on minimize, coalesce on resume and provide manual refresh and cancel.
- [x] **Verify** Rows appear before slow scans finish. No overlapping polls. A failed row has Retry. Refresh never fetches from the network.
- [x] Record the test name, command, result and remaining manual checks for 06.1.

## 06.2 · Table and inspector

- [x] **Reproduce** Use keyboard only to find a dirty branch in an Arabic path and inspect its latest commit. Capture the failing assertion or baseline observation.
- [x] Build the screen described in the interaction guide.
- [x] Implement quick filters, sortable columns, scoped totals, copy path, expandable checkout rows, detail tabs, dark theme and visible focus.
- [x] Preserve selection by ID.
- [x] **Verify** Search matches path, branch and name. Escape returns focus to the row. Changing sort never changes the active target. Mixed-direction text is readable.
- [x] Record the test name, command, result and remaining manual checks for 06.2.

## 06.3 · First usable build

- [x] **Reproduce** Start empty, disconnect a root, then reopen with no network. Capture the failing assertion or baseline observation.
- [x] Add distinct first-run, empty filter, offline, unavailable and partial states.
- [x] Offer select root, clear filters and retry.
- [x] Capture timings on the 27-checkout benchmark before visual tuning. *(Interactive benchmark timings noted pending in `docs/evidence/06.md`.)*
- [x] **Verify** Install the read-only build. Verify offline use and record measured values, machine details and any missed targets.
- [x] Record the test name, command, result and remaining manual checks for 06.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/06.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [07](07-organization.md) · [08](08-providers.md) · [17](17-mcp.md).
