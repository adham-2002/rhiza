# Changelog

All notable changes to Rhiza are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [0.1.7] - 2026-12-11

### Changed

- Refinements to the Clear theme's glass and background controls and the window composition check on Windows.

## [0.1.4] - 2026-12-11

### Fixed

- The Clear theme shows the desktop on Windows 10. Windows accepts both the acrylic and the blur-behind material on Windows 10 22H2 and composites either as a flat opaque sheet, with transparency effects on and with the tint alpha at zero, so nothing the app asked the system for could ever show. The app now reads the wallpaper Windows is painting and paints it inside the window, behind the shell, which works on any Windows build and does not depend on a system setting.
- Frost and Tint now visibly change the backdrop, because the picture they act on is finally there: Frost blurs the wallpaper and Tint lays the theme's ink over it.

### Changed

- The system material is still requested, but only as an enhancement; the painted wallpaper is what the window shows.

## [0.1.3] - 2026-12-11

### Fixed

- The desktop now shows through the Clear theme. Measured against a white window behind the app, the window read a flat 95 before and reads 190 with the fix; the theme had been laying 70% of its own ink over everything, which buried whatever Windows put behind the window.
- The Clear theme is readable over a bright desktop as well as a dark one: body text holds 4.67:1 over white and 12.88:1 over black, headings 6.64:1 and 18.3:1.

### Changed

- With a theme that paints its own surface, the Background and Glass controls are disabled and say why, instead of looking live and doing nothing.

## [0.1.2] - 2026-12-11

### Fixed

- The theme now reaches every surface. The static token defaults were scoped to the shell element, which re-declared them inside the app and shadowed the variables the theme sets at runtime, so switching a theme only changed the font.
- Native controls follow the theme accent instead of the browser's default blue, which is what the range slider and checkboxes were using.
- A window that cannot take an OS backdrop paints the theme's own opaque surfaces instead of showing the webview's white, so the Clear theme no longer turns the page white on a machine that refuses the material.

### Added

- A colour check that fails the build when a colour literal appears outside the token layer, wired into `pnpm lint` and therefore into CI.

## [0.1.1] - 2026-12-11

The app is now called Rhiza.

### Changed

- Renamed the app to Rhiza: window title, installer and build names, in-app strings, README and docs. Package names follow (`rhiza`, `@rhiza/desktop`).
- New identity palette on the Clear theme and the app chrome: Ink `#0B0D10`, Surface `#14171C`, Line `#232A33`, Paper `#E9EDF2`, Accent `#B6E05B`.
- New app icon and header mark, generated from the supplied artwork.
- The bundle identifier stays `com.spidergit.desktop` on purpose, so existing settings, themes and stored provider tokens keep working.

### Fixed

- Choosing "Desktop" as the window background crashed the app: the appearance record was written into the dashboard snapshot cache, and the next render read a missing field. Non-snapshot mutations no longer replace the snapshot.

### Added

- An error boundary, so one failing component shows a recovery screen instead of a blank window.
- The clone review now names selected repositories that the current filter hides.

## [0.1.0] - 2026-12-10

First working build.

### Added

- Repository inventory: scan a folder tree, detect checkouts and plain folders, and keep the state per repository.
- Dashboard with the repository health strip, stat filters, group tags, grid and table views.
- Repository detail: branch, upstream, ahead/behind, staged, unstaged, untracked, conflicts, stashes and recent commits.
- Activity view with a 14-day chart, top authors and per-group distribution.
- Search across repository names, paths, branches and tags.
- Provider accounts for GitHub and GitLab, with DPAPI-encrypted tokens, plus public GitHub browsing without a token.
- Clone with a review step, per-repository progress and git's own failure message per repository.
- 21 themes, including a transparent Clear theme with acrylic backdrop, tint and frost controls.
- Read-only MCP server exposing the inventory to MCP clients.
