# 01 · Foundation

**Goal** Launch a Windows desktop shell and demonstrate a typed round trip.

**Requires** None

**Read** [Design contract](../design/interfaces.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `apps/desktop/src/{App.tsx,lib/ipc.ts,lib/bindings/}, apps/desktop/src-tauri/src/{lib.rs,commands/health.rs}, crates/{domain,git,application}/, .github/workflows/ci.yml`

**Focused suite** `pnpm verify:plan 01` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 01.1 · Toolchain

- [x] **Reproduce** Start in a clean Windows profile missing Git. Expect a readable diagnostic while the app still starts. Capture the failing assertion or baseline observation.
- [x] Record Node LTS, pnpm, Rust MSVC, WebView2, C++ build tools and Git versions.
- [x] Scaffold Tauri 2 with Vite React TS in a temporary directory and merge only scaffold files.
- [x] Keep existing planning files.
- [x] Pin compatible dependencies and both lockfiles.
- [x] **Verify** Build and start the installer without a terminal. Show detected versions and a retry after Git installation. *(Unsigned NSIS installer built at 1.40 MiB; missing-Git + retry verified via automated tests; interactive clean-VM launch marked pending in `docs/evidence/01.md`.)*
- [x] Record the test name, command, result and remaining manual checks for 01.1.

## 01.2 · Boundary

- [x] **Reproduce** Make health reject an invalid payload and surface a typed error in a component test. Capture the failing assertion or baseline observation.
- [x] Create pnpm workspace (`apps/*`) and Cargo workspace (`crates/*`, `apps/desktop/src-tauri`).
- [x] Add strict TS, Vitest, ESLint, Prettier, `ts-rs` binding generation with CI drift test, and Rust core crates (`domain`, `git`, `application`).
- [x] Wire health through a thin Rust Tauri command delegating to `crates/application`, and one IPC module (`lib/ipc.ts`).
- [x] Limit capabilities to the main local window.
- [x] Deny arbitrary process launch.
- [x] **Verify** A valid response renders once. A malformed payload fails without a stack trace or raw path. CI rejects a component importing invoke.
- [x] Record the test name, command, result and remaining manual checks for 01.2.

## 01.3 · Build gates

- [x] **Reproduce** Make a failing core test break the root check. Capture the failing assertion or baseline observation.
- [x] Define root scripts from the verification guide.
- [x] Run frozen installs, format checks, tests, lint, clippy and build on windows-latest.
- [x] Add staged-file checks and a synthetic fixture job.
- [x] Keep signing out of PR jobs.
- [x] **Verify** Demonstrate fail then pass. Retain the unsigned installer and test report as private build artifacts.
- [x] Record the test name, command, result and remaining manual checks for 01.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/01.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [02](02-storage.md) · [03](03-runner.md).
