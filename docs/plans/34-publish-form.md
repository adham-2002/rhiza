# Plan 34 — Publish form (sub-project E, surface 3 of 4)

A "Publish…" button in the checkout inspector, opening a form that calls the already-real
`initialize_plain_folder` and `publish_repository` backends (plan 27). Pure UI wiring — no new
Rust, no new Tauri command.

## Scope

- [x] 34.1 — `features/publish/PublishFormModal.tsx`: provider account dropdown, owner/namespace
  and repo-name fields. For a `plain_folder` row, an additional manifest-kind dropdown (Node /
  Python / .NET / Rust) and a notice that the folder isn't a Git repo yet. If no provider account
  is connected, shows that state with a "Go to Providers" action instead of a broken form.
- [x] 34.2 — The button appears in the inspector's action bar for `plain_folder` rows AND for
  `checkout` rows that have no `remoteWebUrl` yet (an initialized-but-unpublished checkout) — not
  only `plain_folder`, since a folder that was initialized in a prior session but never published
  needs the same entry point.
- [x] 34.3 — `App.tsx`'s `handlePublish` calls `initializePlainFolder` first only when the row
  still needs it, then `publishRepository`; rethrows on failure so the modal's own error display
  takes over. A successful `initializePlainFolder` step is kept in the dashboard cache even if the
  subsequent `publishRepository` call then fails — partial progress (the folder becoming a
  checkout) is real and shouldn't be hidden by a later failure.
- [x] 34.4 — Updated `publishRepository`'s doc comment in `ipc.ts`.

## A realistic nuance surfaced by this design (not a bug)

`publish_repository` requires `HEAD` to already resolve — it reuses the checkout's existing
reviewed first commit rather than creating one. For a brand-new plain folder with no commits yet,
clicking "Publish" will genuinely fail with "Commit at least one file before publishing…" right
after initialization succeeds. This is not a defect in this plan; the backend's own doc comment
(plan 27) states this is deliberate. The modal surfaces that message as-is rather than inventing
a multi-step wizard that walks the user through committing first — the existing Changes tab
already does that, and the error message itself tells the user what to do next.

## Explicitly out of scope

- A combined "initialize → commit → publish" wizard (the Changes tab already exists for the
  commit step; chaining UI flows across two already-separate existing UI surfaces is more scope
  than this plan needs).
- Ambiguous-creation lookup or namespace preview before publishing (plan 15's still-open item).

## Verification

- `pnpm typecheck`, `pnpm lint`, `pnpm test` — including 4 new unit tests for
  `PublishFormModal` (no-provider-account state, manifest picker shown/passed for a plain
  folder, manifest picker hidden/null for an already-initialized checkout, and a rejected
  publish's error shown without closing the modal).
- No Rust changes — `cargo build -p spidergit-desktop` not re-run.
- See `docs/evidence/34.md` for what was and wasn't manually exercised.
