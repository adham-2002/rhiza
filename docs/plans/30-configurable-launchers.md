# Plan 30 — Configurable IDE, terminal, and file-explorer launchers

Sub-project E1. The user's standalone request: "I want to be able to choose the default IDE,
not only VS Code." Scoped to cover all three launcher slots (IDE, terminal, file explorer), not
just the IDE, since none of the three should stay hardcoded once one becomes configurable.

## Scope

- [x] 30.1 — `crates/storage/migrations/002_settings.sql`: a minimal `app_setting` key/value
  table, device-wide (not tied to a workspace). `Catalog::get_setting`/`set_setting`.
- [x] 30.2 — `crates/application/src/launcher.rs` (new, pure, unit-tested): `build_launcher_argv`
  tokenizes a user command template (quote-aware, no shell metacharacters), substitutes the
  literal `{path}` placeholder, and requires it be present. `validate_launcher_template` checks a
  template without a real path, for use before persisting a setting. Default templates match the
  app's previous hardcoded behavior exactly (`code.cmd {path}`, `wt.exe -d {path}`,
  `explorer.exe {path}`).
- [x] 30.3 — `crates/domain/src/launcher.rs` (new): `LauncherSettings` DTO with `ts-rs` bindings.
- [x] 30.4 — `LocalInventoryService::open_in_launcher`'s `"vscode"`/`"terminal"`/`"explorer"` arms
  now read the saved template (falling back to the default if never set) instead of hardcoding
  the binary; `"remote"` (open the web URL for the origin remote) is unchanged — it isn't a
  user-configurable launcher slot. New `get_launcher_settings`/`save_launcher_settings` methods;
  save validates all three templates before persisting any of them.
- [x] 30.5 — Tauri commands `get_launcher_settings`/`save_launcher_settings`, registered in
  `lib.rs`; `ipc.ts` wrappers and the `LauncherSettings` type export.
- [x] 30.6 — `apps/desktop/src/features/settings/LauncherSettingsPanel.tsx`: three labeled text
  inputs (IDE, terminal, file explorer) with per-field "reset to default" and a save button,
  slotted into the existing "Roots & Settings" view (`activeNav === "settings"`) rather than a
  new nav entry or modal. Existing launch call sites (double-click, QuickSwitcher, detail panel
  buttons) are unchanged — they already just pass `"vscode"`/`"terminal"`/`"explorer"` strings;
  the backend now resolves what those strings actually run.

## Explicitly out of scope

- Per-project overrides (one IDE for one checkout, another for the rest) — this is a single
  device-wide default per slot, matching the original single-default behavior.
- A curated dropdown of known editors — free-text command templates cover any installed tool
  without needing to special-case each one.
- Making `"remote"` (open the origin's web URL) configurable — it isn't a launcher command, it's
  a URL-open helper.

## Verification

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo test -p spidergit-domain --features ts-bindings --locked` (new `LauncherSettings.ts`
  binding, generated and verified)
- `pnpm typecheck`, `pnpm lint`, `pnpm test`
- `cargo build -p spidergit-desktop`
