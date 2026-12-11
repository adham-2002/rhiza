# Contributing to Rhiza

Thanks for taking the time. This file is the whole workflow: how to get a working build, how to shape a change, and what review will ask you about.

If you are here to use the app rather than change it, you want the [install steps in the README](README.md#install-windows) instead.

## Before you start

- Small fixes (a typo, an obvious bug) can go straight to a pull request.
- Anything larger, open an issue first. A short issue that says what you hit and what you expected is enough; it saves you building something we then have to reshape.
- Security problems do not belong in a public issue. Open a private security advisory on the repository instead.

## Dev environment from zero (Windows)

1. **Git for Windows** from [git-scm.com](https://git-scm.com/download/win). Accept the defaults; the important part is that `git` ends up on `PATH`.
2. **Node.js 20 LTS or newer** from [nodejs.org](https://nodejs.org/). The Windows installer includes npm.
3. **pnpm**. Enable Corepack, which reads the pinned version:
   ```powershell
   corepack enable
   corepack prepare pnpm@latest --activate
   ```
4. **Rust** through [rustup](https://rustup.rs/): install the `stable-x86_64-pc-windows-msvc` toolchain and let it add `cargo` to your `PATH`.
5. **Visual Studio Build Tools 2022**, with the **Desktop development with C++** workload. Rust links with the MSVC linker; without this, `cargo build` fails with a linker error.
6. **WebView2**. Windows 11 has it. On Windows 10 it arrives with Microsoft Edge; if the app opens a blank window, install the [Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

Check the toolchain:

```powershell
git --version
node -v
pnpm -v
rustc -V
```

Then:

```powershell
git clone https://github.com/adham-2002/rhiza.git
cd rhiza
pnpm install
pnpm dev
```

`pnpm dev` starts the Vite dev server and the Tauri window together. The window reloads when you edit the frontend; Rust changes need a restart of the dev task.

## Build and test commands

| Command                                                                | What it does                                              |
| ---------------------------------------------------------------------- | --------------------------------------------------------- |
| `pnpm dev`                                                             | dev server plus the desktop window                        |
| `pnpm build`                                                           | typecheck and build the frontend into `apps/desktop/dist` |
| `pnpm typecheck`                                                       | `tsc --noEmit`                                            |
| `pnpm lint`                                                            | ESLint plus a Prettier check                              |
| `pnpm test`                                                            | frontend unit tests (Vitest)                              |
| `cargo fmt --all`                                                      | format Rust                                               |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Rust lints, warnings are errors                           |
| `cargo test --workspace --all-features`                                | Rust tests                                                |
| `pnpm tauri build --bundles nsis`                                      | release build plus the Windows installer                  |

Run the same set before you open a pull request; CI runs exactly these and a red run blocks the merge.

## Branches and commits

Branch from `main`, named by the kind of change:

```
feat/short-description
fix/short-description
docs/short-description
chore/short-description
```

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): summary`, imperative mood, lower case after the colon.

```
feat(dashboard): show stash count in the health legend
fix(providers): read the checkbox before the state update
docs(readme): explain the SmartScreen warning
```

Keep commits focused. If a commit needs "and" to describe it, it is probably two commits.

## Pull requests

1. Fork, branch, make the change.
2. Run the checks above locally.
3. Open the pull request and fill in the template. Link the issue it closes.
4. Keep the description about the change, not about the process. If you made a trade-off, say what you rejected and why.
5. A maintainer reviews. Expect comments on naming, on error messages a user will read, and on tests for anything with a branch in it.

What review looks for, in order:

- Does it do what the pull request says, and only that?
- Are user-facing strings written the way a person would say them?
- Does it handle the failure path: missing git, a repository that moved, a network error, a permission problem?
- Are the tests meaningful, or do they only exercise the happy path?
- Does it keep the layering: `domain` with no IO, `application` behind traits, Tauri only wiring?

## Code style

- TypeScript: strict mode, no `any` without a comment that says why. Function components with explicit prop types. Prettier decides formatting; do not hand-format.
- Rust: `cargo fmt`, and clippy with `-D warnings` must pass. Prefer returning `Result` with a typed error over `unwrap`.
- CSS: one stylesheet driven by CSS variables from the theme registry. Add a token, do not hardcode a colour in a component.
- User-facing text: plain words, sentence case, no exclamation marks. Error messages say what failed and what to do next.

## Reporting a bug

Open an issue with the bug template. What makes a bug report useful:

- What you did, in order, and what you expected.
- What happened instead, with the exact text of any error.
- The app version, your Windows version, and your `git --version`.
- Whether it reproduces on a fresh scan.

Screenshots help when the problem is visual. Blur anything private first: repository names, paths, account names.

## Releases

Maintainers cut releases. Tagging `vX.Y.Z` triggers the release workflow, which builds the installer and attaches it to the GitHub release. The changelog is updated in the same pull request as the version bump.
