# Plan 32 — Search panel (sub-project E, surface 1 of 4)

A new "Search" nav tab that calls the already-real `search_code` backend (plan 29). Pure UI
wiring — no new Rust, no new Tauri command.

## Scope

- [x] 32.1 — `NavSection` gains `"search"`; a new "Search" entry in the left nav, next to
  Activity.
- [x] 32.2 — `features/search/SearchView.tsx`: text input + regex toggle, submits on form submit
  (not per keystroke) calling `searchCode(query, regexMode)`.
- [x] 32.3 — Results grouped by `checkoutLabel`, each match showing `path:lineNumber` and
  `lineText`. A per-checkout "Open" button calls the existing `openInLauncher(itemId, "vscode")`
  via `App.tsx`'s `handleLaunch` — no new launcher concept.
- [x] 32.4 — States: idle, loading, `unavailable` IpcError surfaced distinctly (ripgrep missing —
  "every other feature is unaffected"), a truncated-results banner, a per-checkout unavailable
  footnote, generic error fallback for anything else.

## Explicitly out of scope

- Opening a specific line at the matched line number (the IDE launcher opens the project root,
  not a line — no backend support for line-targeted opening exists).
- Search history or persistence of any kind.
- Debounce-as-you-type search (explicitly a submit-triggered search, since it fans out to every
  trusted checkout via `rg`).

## Verification

- `pnpm typecheck`, `pnpm lint`, `pnpm test`
- No Rust changes — `cargo build -p spidergit-desktop` not re-run.
- See `docs/evidence/32.md` for what was and wasn't manually exercised.
