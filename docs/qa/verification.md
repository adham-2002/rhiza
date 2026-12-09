# Verification and delivery

## Bootstrap and command contract

Plan 01 creates these commands. Until then run version checks in Windows PowerShell and record missing dependencies. Use a clean temporary scaffold and inspect generated paths before merging.

```powershell
node --version
pnpm --version
rustc -Vv
cargo --version
git --version
pnpm create tauri-app
```

Choose React, TypeScript and pnpm. Verify the Vite template and current Tauri prerequisites. Add a root Cargo workspace including apps/desktop/src-tauri and crates/*. Define these root pnpm scripts and test their failure behavior.

| Command | Required behavior |
|---|---|
| pnpm dev | Start desktop development with hot reload |
| pnpm verify:plan 05 | Dispatch 05 to its registered Rust, TS and integration suites. Exit nonzero on unknown ID, missing suite or zero tests. |
| pnpm typecheck | Strict TS across desktop app |
| pnpm lint | ESLint and formatting checks |
| pnpm test | Run all Vitest suites once, no watch mode |
| pnpm test:integration | Run temporary Git, SQLite and mock-provider scenarios |
| pnpm desktop:build | Produce Windows installer after stopping dev process |

## Merge checklist

- [ ] Clean checkout installs with pnpm install --frozen-lockfile and committed Cargo.lock.
- [ ] Run pnpm typecheck, pnpm lint, pnpm test and pnpm test:integration separately. Record exit codes and test counts.
- [ ] Run cargo fmt --all -- --check, cargo clippy --workspace --all-targets --locked -- -D warnings and cargo test --workspace --locked (including ts-rs binding drift check).
- [ ] Run pnpm desktop:build on Windows. Include macOS or Linux parser fixtures for paths Windows cannot represent.
- [ ] Verify no credentials, raw sensitive output or private paths enter snapshots, artifacts or logs. Review changed capabilities.
- [ ] Demonstrate one successful workflow and one recovery path. Record unavailable checks as pending.

## Fixture lab

Create an isolated temporary HOME and Git config with a synthetic identity. Use a local bare remote and two disposable clones for divergent history. Disable real credential access. Keep synthetic account fixtures, binary Git captures and expected decoded values under version control. All integration writes target unique temporary roots. Test helpers may use local transport inside this lab only.

| Suite | Construct | Assert |
|---|---|---|
| Discovery | 27 checkouts, overlap, broken gitfile, denied root, placeholder, junction cycle and long path | Stable IDs, partial results, no external traversal |
| Parser | Rename plus next record, MM, conflict, stash, detached, no commits, Unicode and newline | Exact counters and paths. Add a fixture before every parser regression fix. |
| Identity | Two accounts, identical leaf names, two hosts using ID 17, reused slug and two clones | Stable organization and distinct worktrees |
| Provider | Empty page, 205 items, duplicate cursor, revoked token, throttling and mid-sync failure | No phantom deletions, no credential leakage |
| Write | Changed index, stale approval, secret removed in later commit, unknown push outcome | No unreviewed publication or automatic replay |
| MCP | Closed app, concurrent desktop, expired access, malformed input and broken stdout | Four tools only, correct counts and clean shutdown |
| Release | Clean Windows VM, prior schema, invalid signature and offline startup | Launch, safe refusal and recoverable data |

## Benchmark protocol

Record CPU, memory, storage, Windows, Git version, repo and file counts, untracked volume, network state and build mode. Use a release build. Run 20 trials per scenario, report median and p95. For cold trials clear app snapshots in an isolated profile and describe OS cache state. Keep a separate stress result for the largest real checkout with permission. No performance goal can override correctness.

| Measurement | Proposed target |
|---|---|
| Process start to first painted shell | Under 400 ms |
| Cached launch to 27 visible rows | Under 1.5 s |
| Fresh 27 local statuses to final row, network excluded | Under 4 s |
| Search across 27 fixtures | Under 3 s, hard cancel at 10 s |
| Steady process tree working set including WebView | Under 200 MiB |
| Installer download | Aim for 8–15 MiB. Record runtime and sidecar packaging separately. |
| Parser branch coverage | At least 80% plus all mandatory fixtures |

Targets originate in the reference or are proposed measurement conventions. No application benchmarks have been run. Report missed goals explicitly. Never disable endpoint protection to improve a score.
