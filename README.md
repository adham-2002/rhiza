# Rhiza

Rhiza is a Windows desktop app for people who keep a lot of Git repositories on one machine. It finds every repository under the folders you point it at, shows the state of all of them in one place, and gets you into the one that needs attention without opening a terminal.

![The Rhiza dashboard, showing the repository health strip, filters and repo cards](docs/assets/rhiza-dashboard.jpg)

## Install (Windows)

1. Open the [latest release](https://github.com/adham-2002/rhiza/releases/latest).
2. Download `Rhiza_<version>_x64-setup.exe`.
3. Run it and follow the installer. Rhiza opens when it finishes.

Requirements: Windows 10 or 11, 64-bit, plus [Git for Windows](https://git-scm.com/download/win) 2.30 or newer on your `PATH`. Rhiza uses the `git` already installed on your machine.

**Windows SmartScreen will warn you.** The build is not code-signed yet, so Windows shows "Windows protected your PC" for an unknown publisher. Choose **More info**, then **Run anyway**. If you would rather not, build it yourself from source; the steps are below.

## The problem it solves

Once you have twenty or fifty repositories, the questions that matter are not about one repository. They are "what did I leave uncommitted", "what is ahead of its remote", "which folder is not a repo at all", and "which of these did I forget about". Answering that with `ls`, `cd` and `git status` in a loop is slow and easy to get wrong.

Rhiza answers it in one screen: a health strip that summarises the whole inventory, a filter row that narrows to what you care about, and a card or table row per repository with its branch, changes, sync state and last commit. Nothing is pushed, ever.

## Features

- **Inventory scan**: point Rhiza at a folder, set a depth, and it finds every checkout, plain folder and hidden repository under it.
- **Health at a glance**: a proportional bar across the whole list (uncommitted, stashed, ahead, plain folder, in sync) with counts, which collapses to per-repo squares when you filter down to 40 or fewer.
- **Filters that compose**: repository name and path search, per-group tags, status filters (changed, ahead, behind, stashes, issues), and starred, remote, local-only and hidden views.
- **Repository detail**: branch, upstream, ahead/behind, staged, unstaged, untracked, conflicts, stashes, recent commits and the files behind them.
- **Providers**: connect GitHub or GitLab with a personal access token, or browse any GitHub account's public repositories without a token. Tokens are encrypted with Windows DPAPI and never written to the app database.
- **Clone with a review step**: choose repositories, see what will be cloned, what already exists locally and which names collide, then clone with per-repository progress and git's own error message when one fails.
- **Activity and analytics**: a 14-day view of what moved across the workspace, top authors, per-group distribution.
- **Themes**: 21 built-in themes, including a transparent one that uses the Windows acrylic backdrop, with tint and frost controls and a background picture.
- **MCP server**: an optional read-only server that exposes the inventory to MCP clients such as Claude Code.

## Development

| Tool | Version | Notes |
| --- | --- | --- |
| Node.js | 20 or newer | `node -v` |
| pnpm | 9 or newer | `corepack enable` picks up the pinned version |
| Rust | stable | `rustup default stable` |
| Visual Studio Build Tools | 2022 | the "Desktop development with C++" workload, for the MSVC linker |
| WebView2 | current | preinstalled on Windows 11, ships with Edge on Windows 10 |
| Git | 2.30 or newer | on `PATH` |

```powershell
git clone https://github.com/adham-2002/rhiza.git
cd rhiza
pnpm install
pnpm dev
```

Build a release binary and the installer:

```powershell
pnpm tauri build --bundles nsis
```

The installer lands in `apps/desktop/src-tauri/target/release/bundle/nsis/`.

Run the checks CI runs:

```powershell
pnpm typecheck
pnpm lint
pnpm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow, commit conventions and what review expects.

## Project structure

```
apps/desktop/          Tauri desktop app
  src/                 React + TypeScript UI
  src-tauri/           Rust shell, commands and bundled config
crates/
  domain/              core types, no IO
  application/         use cases: scan, status, clone, publish, dashboard
  git/                 git invocation, status parsing, secret scanning
  providers/           GitHub and GitLab adapters
  storage/             SQLite persistence
  mcp/                 the read-only MCP server binary
docs/                  architecture, design notes, plans, runbooks, evidence
scripts/               repository tooling
```

The rules that keep the layers honest: `domain` has no IO, `application` depends on traits rather than on git or HTTP, and the Tauri layer only wires commands to use cases.

## Roadmap

- Code signing, so SmartScreen stops warning on install.
- A licence decision, then a `LICENSE` file.
- Provider write operations behind an explicit confirmation step.
- macOS and Linux builds.

## Contributing

Issues and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and open an issue before a large change so we can agree on the shape first.

## Status

Early. The app is used daily by its author on a workspace of about a hundred repositories, but the API and the database schema can still change between releases.
