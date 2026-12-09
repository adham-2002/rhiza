# 20 · Desktop UI/UX Redesign

**Goal** Elevate SpiderGit from a functional prototype into a polished, high-craft, Windows-native dark developer desktop app (Linear / Raycast / GitHub Desktop caliber).

**Requires** [06](06-dashboard.md) · [19](19-release.md)

**Read** [Interfaces](../design/interfaces.md) · [Architecture](../architecture/overview.md)

**Proposed stack additions**
- `tailwindcss` v4 + `@tailwindcss/vite` (design tokens, responsive spacing, focus rings, dark surfaces)
- `lucide-react` (crisp 14–16px SVG icons — zero raw ASCII/emoji hacks)
- `tauri-plugin-dialog` + `@tauri-apps/plugin-dialog` (1-click native Windows Folder Picker)
- `tauri-plugin-single-instance` (focus existing window if launched twice — eliminates WebView2 `0x800700AA` collision)

## 20.1 · Visual System, Icons & Desktop Polish

- [ ] Install Tailwind CSS v4, `lucide-react`, `tauri-plugin-dialog`, and `tauri-plugin-single-instance`.
- [ ] Define OLED-friendly dark design tokens (`#0B0F17` canvas, `#111827` sidebar/chrome, `#161E2E` elevated cards, `#22C55E` primary CTA, semantic status tones `ok`/`warn`/`danger`/`info`/`neutral`) and tabular-nums monospace (`JetBrains Mono` / `Cascadia Code` + `IBM Plex Sans` / `Segoe UI`).
- [ ] Replace raw text controls (`S:1 M:2 U:0`, `✕`, `↑`/`↓`) with crisp `lucide-react` icons, visual diff-stat pills, branch chips, and deterministic tinted project initials/icons.
- [ ] Enforce single-instance window focus on Windows (`tauri-plugin-single-instance`).

## 20.2 · Onboarding & Native Folder Picker

- [ ] Redesign Welcome / Empty State into a clean centered onboarding card with 1-click **Browse Folder...** (native Windows picker), depth selector, exclusion chips, and instant scan feedback.
- [ ] Redesign `Roots & Settings` view with styled cards, per-root status pills, **Trust all & scan**, **Rescan**, and **Detach** controls.

## 20.3 · Portfolio Table, Command Bar & Slide-Over Inspector

- [ ] Upgrade top bar with a proper command-style search input (`Ctrl+K`, leading search icon, one-click clear button), quick filter pills (`All`, `Dirty`, `Conflicts`, `Untrusted`, `Clean`), and compact summary KPI strip.
- [ ] Elevate repository rows with 2-line hierarchy (repo avatar + bold name + muted `<bdi>` path), branch pill with GitBranch icon, semantic status lozenge, visual staged/modified/untracked/ahead/behind counters, and hover quick actions (`Trust & Scan`, `Open in VS Code`, `Open Terminal`, `Reveal in Explorer`).
- [ ] Polish the right slide-over Inspector (`Overview`, `Changes`, `History`, `Remotes`) with clean header actions, file-status badges (`M`, `A`, `D`, `R`, `?`, `!`), commit timeline styling, and smooth transitions (`prefers-reduced-motion` respected).

## 20.4 · Full Navigation Views & Verification

- [ ] Add dedicated sidebar views wired to the Rust backend: **Workspaces & Collections**, **Providers (GitHub / GitLab)**, **Code Search**, **Activity & Weekly Report**, and **MCP Status & Setup** (1-click copy Claude Code JSON config).
- [ ] Update Vitest component tests, run `pnpm typecheck`, `pnpm lint`, `pnpm test`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `pnpm desktop:build`.
- [ ] Record evidence in `docs/evidence/20.md`.
