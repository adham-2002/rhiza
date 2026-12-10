# Plan 31 — Sub-project E overview: four new UI surfaces

Umbrella design for sub-project E. Each of the four surfaces below is a thin UI layer over an
already-complete, already-tested backend (plans 26–29 for clone, commit review, publish, batch,
and search). No new business logic is added to React — every mutation and validation decision
stays in Rust; the UI calls IPC, shows loading/error states, and renders results.

This plan is the design and decomposition only. Each surface gets its own implementation plan
and evidence doc, built in order:

| Order | Plan | Surface |
|---|---|---|
| 1 | [32 · Search panel](32-search-panel.md) | New "Search" nav tab |
| 2 | [33 · Clone picker](33-clone-picker.md) | Toolbar button + modal on the main table |
| 3 | [34 · Publish form](34-publish-form.md) | Row action on plain-folder rows |
| 4 | [35 · Batch selection](35-batch-selection.md) | Select mode + action bar on the main table |

## Shared conventions

- Reuse existing visual patterns: `sg-card`/`sg-border` section chrome, `sg-btn-primary`/
  `sg-btn-secondary` buttons, inline error text with `lucide-react`'s `AlertCircle`, the
  `runMutation`/`actionError`/`actionNotice` pattern already used throughout `App.tsx` for every
  other mutation.
- No new abstractions beyond what each surface needs — no shared "modal framework" or "form
  framework" invented speculatively; each surface's modal/form is its own small component, same
  as `RootPicker`.
- Each plan's commit is local only — not pushed, merged, tagged, or released. The user pushes
  their own code for this sub-project (a narrower instruction than the standing push
  authorization used for plans 21–30).

## 1. Search panel (plan 32)

New top-level nav entry (next to Activity), its own `features/search/SearchView.tsx`. A text
input + regex toggle calls `searchCode(query, regexMode)` on submit (not on every keystroke —
it fans out to every trusted checkout). Results group by `checkoutLabel`, each match showing
`path:lineNumber` and `lineText`. Clicking a match's checkout label opens it via the existing
`openInLauncher(itemId, "vscode")`. States: idle (empty query), loading, "ripgrep not found"
(the `unavailable` IpcError surfaced distinctly as an expected condition), a truncated-results
banner, and a per-checkout "unavailable" footnote.

## 2. Clone picker (plan 33)

A "Clone..." button in the main table's header toolbar opens a small modal: target root
(dropdown of registered roots), folder name, source URL. Calls
`cloneRepository(rootId, folderName, sourceUrl)`. Inline validation (empty fields) before the
IPC call; IPC errors shown via the existing `actionError` pattern. On success, closes and the
dashboard snapshot refreshes via the same `runMutation` flow as every other mutation.

## 3. Publish form (plan 34)

A "Publish..." button appears on rows where `kind === "plain_folder"` (visible under "Folders"
nav). Opens a form: pick a connected provider account (from `snapshot.providerAccounts`),
owner/namespace, repo slug. Submits by calling `initializePlainFolder` (if not already a
repository) then `publishRepository(itemId, accountId, ownerId, repoSlug)`. If no provider
account is connected, the form shows that state and links to "Providers" nav instead of
silently failing.

## 4. Batch selection (plan 35)

A "Select" toggle in the table toolbar turns on row checkboxes, scoped to the currently
filtered/visible rows (selecting under "Attention" only offers Attention rows — matches how the
health minimap and table already respect the active filter). Selecting ≥1 row shows a bottom
action bar: an operation dropdown restricted to whatever `BulkOperationKind` the backend
actually accepts (`Clone`/`MetadataAssign` stay excluded — the backend rejects them), a
"Preview" step calling `previewBatch` first (showing per-row disposition before anything runs),
then "Run" calling `executeBatchOperation` on confirmation. Clearing selection or switching nav
exits select mode.

## Explicitly out of scope (for all four)

- Live progress streaming for clone/publish/batch (none of the backends support it yet).
- A visible commit diff/preview screen (the review gate runs automatically back-to-back,
  unchanged by this sub-project).
- Per-project launcher overrides, or any other scope already explicitly deferred in earlier
  plans.

## Verification (per plan)

`pnpm typecheck`, `pnpm lint`, `pnpm test` after each surface. No Rust changes are expected in
this sub-project (all four backends are already complete), so `cargo build -p spidergit-desktop`
is not re-run unless a surface turns out to need a new Tauri command signature change. Each
surface is manually exercised against a disposable fixture workspace — never the user's real
repositories or accounts — described in its own evidence doc.
