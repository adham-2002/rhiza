# Plan 33 — Clone picker (sub-project E, surface 2 of 4)

A "Clone..." button on the main table's toolbar, opening a modal that calls the already-real
`clone_repository` backend (plan 26). Pure UI wiring — no new Rust, no new Tauri command.

## Scope

- [x] 33.1 — `features/clone/ClonePickerModal.tsx`: a modal with a destination-root dropdown
  (registered roots), folder name, and source URL fields. Inline validation (empty fields)
  before calling `onClone`; a caught rejection is shown inside the modal rather than closing it.
- [x] 33.2 — "Clone…" button in the main table's toolbar (next to Refresh / Sync All), opening
  the modal. `App.tsx`'s `handleClone` calls `cloneRepository`, updates the dashboard snapshot
  cache on success, shows a transient success notice, and closes the modal — rethrows on failure
  so the modal's own error display takes over instead of the generic app-wide error banner.
- [x] 33.3 — Updated `cloneRepository`'s stale doc comment in `ipc.ts` ("No UI calls this
  yet") now that one does.

## Explicitly out of scope

- Clone progress streaming (the backend call is synchronous from the UI's perspective; no
  progress events exist yet).
- Namespace/transport preview before cloning (plan 13's still-open item, unrelated to this UI).

## Verification

- `pnpm typecheck`, `pnpm lint`, `pnpm test` — including 3 new unit tests for
  `ClonePickerModal` (empty-field validation + trimming, a rejected clone's error shown without
  closing the modal, and the no-roots-registered state disabling submission).
- No Rust changes — `cargo build -p spidergit-desktop` not re-run.
- See `docs/evidence/33.md` for what was and wasn't manually exercised.
