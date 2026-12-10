# Plan 36 — Whole-window transparency and a background the user chooses

Adham's feedback on the Clear theme after it shipped (`8a0d391`): the transparency stopped at the
centre column, the sidebar still read as a solid dark panel, and he wants to pick what sits behind
the window instead of only seeing the desktop.

## Scope

- [x] 36.1 — One backdrop layer for the whole window. `apps/desktop/src/features/shell/BackgroundLayer.tsx`
  paints the picture and the single theme tint; the shell root, header, sidebar and status bar
  paint nothing in backdrop mode (`App.css`, `[data-backdrop="on"] .sg-shell-root/.sg-shell`). The
  old rules stacked the window's 35% canvas tint under a 55% chrome tint, which is why the sidebar
  read as a solid panel; the tint is now applied exactly once.
- [x] 36.2 — A Background section under Appearance: source `Image` (default) or `Desktop`, a
  thumbnail of what is painted, "Choose image" opening a native file picker, and "Use default".
  Frost blurs the picture; Tint lays the theme colour over it.
- [x] 36.3 — The choice is device-wide, stored in `app_setting` beside the launcher templates
  (`appearance.background.source`, `appearance.background.image`) through
  `LocalInventoryService::get_appearance_background`/`save_appearance_background`, with Tauri
  commands and `ipc.ts` wrappers. The picture is never copied into the catalog: the path is
  stored and the bytes are read on demand.
- [x] 36.4 — A picture that has moved or been deleted resolves to the shipped default plus one
  line of explanation (`crates/domain/src/appearance.rs::resolve_background`, unit-tested), not a
  broken window and not a silent reset.
- [x] 36.5 — The shipped default picture lives at
  `apps/desktop/public/backgrounds/ribbon-default.jpg` and is served from the bundle itself, so no
  file-system permission and no CSP exception are needed for it.
- [x] 36.6 — Desktop mode still asks Windows for the acrylic material; image mode clears it, so
  the OS material and the painted picture never stack.

## Explicitly out of scope

- Per-workspace backgrounds: this is a machine-wide preference, like the launcher commands.
- Arbitrary file types as a backdrop (video, SVG, animated GIFs): only PNG, JPEG, WebP, BMP and
  GIF are accepted, capped at 20 MB.
- A second theme system: the picture rides on the existing Clear theme and its Frost/Tint tokens.

## Default asset

`ribbon-default.jpg` in this commit is a stand-in rendered to the approved direction (dark base,
magenta, purple, orange and teal ribbons). Adham's own 4K render replaces that one file; no code
changes with it.
