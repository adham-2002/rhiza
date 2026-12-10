# SpiderGit implementation board

Use this file to choose one ready item. Open its linked plan and the referenced design notes. The numbers are stable identifiers. Dependencies determine the execution order. All boxes start open.

**Legend:** ☑ verified complete, evidence on file. ⚠ corrected 2026-12-09 after backfilling
missing evidence — the Rust *library* pieces this plan names are implemented and tested, but the
plan's actual goal (an orchestrated, usable capability) is not met: either an execution/
orchestration layer was never written, or a safety property the plan requires isn't wired into
the code path the app actually runs. See each plan's `docs/evidence/NN.md` for the precise gap.

| Done | ID and checklist | Requires | Observable result |
|---|---|---|---|
| ☑ | [01 · Foundation](01-foundation.md) | None | Launch a Windows desktop shell and demonstrate a typed round trip. |
| ☑ | [02 · Storage and identity](02-storage.md) | [01](01-foundation.md) | Keep organization data independent of disposable Git and provider caches. |
| ☑ | [03 · Git process boundary](03-runner.md) | [01](01-foundation.md) | Run typed operations on trusted targets with cancellation and bounded output. |
| ☑ | [04 · Discovery](04-discovery.md) | [02](02-storage.md) · [03](03-runner.md) | Find projects without crawling dependencies or modifying unknown folders. |
| ☑ | [05 · Status and history](05-status.md) | [03](03-runner.md) · [04](04-discovery.md) | Produce trustworthy, comparable status records for each checkout. |
| ☑ | [06 · Local dashboard](06-dashboard.md) | [02](02-storage.md) · [05](05-status.md) | Replace opening dozens of terminals with one searchable, keyboard-friendly list. |
| ☑ | [07 · Workspaces and collections](07-organization.md) | [06](06-dashboard.md) | Organize multiple repositories under one product while keeping work and personal identities separate. |
| ☑ | [08 · Provider framework](08-providers.md) | [02](02-storage.md) · [06](06-dashboard.md) | Connect multiple accounts through a stable capability contract. |
| ☑ | [09 · GitHub adapter](09-github.md) | [08](08-providers.md) | Catalog user, collaborator and organization repositories with explicit visibility. Rename-alias preservation not implemented (see evidence). |
| ☑ | [10 · GitLab adapter](10-gitlab.md) | [08](08-providers.md) | Support GitLab.com and explicitly configured self-managed hosts with nested namespaces. Namespace ID and pagination-incomplete status not implemented (see evidence). |
| ☑ | [11 · Reconciliation](11-matching.md) | [07](07-organization.md) · [09](09-github.md) · [10](10-gitlab.md) | Show where each repository lives without merging unrelated work. |
| ☑ | [12 · Operation journal and sync](12-actions.md) | [07](07-organization.md) | Make every external action traceable and prevent silent merges. |
| ⚠ | [13 · Clone and recovery](13-clone.md) | [11](11-matching.md) · [12](12-actions.md) | **Execution now real (plan 26):** staged, bounded, verified, promoted, and registered. Still open: namespace/transport preview and per-conflict alternative-name offers in 13.1. |
| ⚠ | [14 · Commit and push](14-writes.md) | [12](12-actions.md) | **Review gate now real (plan 25):** `ReviewStore` is wired, partial-stage/unrelated-staged-content is rejected, push scans outgoing history for secrets. Still open: explicit push ref/OID resolution, a visible diff-preview UI. |
| ⚠ | [15 · Folder onboarding and private publication](15-publish.md) | [13](13-clone.md) · [14](14-writes.md) | **Orchestrated now (plan 27):** initialize reclassifies in place; publish verifies private visibility, adds a remote, and pushes. Still open: preview/diff steps, ambiguous-creation lookup. |
| ⚠ | [16 · Bulk operations](16-batch.md) | [13](13-clone.md) · [15](15-publish.md) | **Execution now real (plan 28):** revalidated, scheduler-bounded, genuinely linked to a batch record (fixed a real unsatisfied foreign key). Still open: `Clone`/`MetadataAssign` as bulk ops, live progress. |
| ☑ | [17 · Read-only MCP](17-mcp.md) | [06](06-dashboard.md) · [11](11-matching.md) | Let Claude Code query approved projects with the desktop closed. |
| ⚠ | [18 · Search and reports](18-insights.md) | [07](07-organization.md) · [12](12-actions.md) | **Search execution now real (plan 29):** trusted ripgrep resolution, grouped, capped, scheduler-bounded. The report half is reachable (plan 24 added a real **Export report** action); the Activity dashboard remains its own separate TS computation by design, not a replacement for either. Still open: "open a line in the configured editor" and a search results UI (sub-project E2). |
| ☑ | [19 · Release and updates](19-release.md) | [16](16-batch.md) · [17](17-mcp.md) · [18](18-insights.md) | Install, upgrade and recover a Windows build with reproducible evidence. **Note:** this plan's own exit gate was recorded before 13/14/15/16/18 were found incomplete (see 2026-12-09 correction in `docs/evidence/19.md`); the *release mechanics* (build, sign-free installer, checksums) this plan actually verifies are still accurate. |
| ☑ | [20 · Desktop UI/UX redesign](20-ui-ux-redesign.md) | [06](06-dashboard.md) · [19](19-release.md) | Polished Windows-native dark dashboard (Tailwind, lucide icons, native folder picker, full nav views). Workspaces/Collections and Code Search views not built (see evidence). |
| ☑ | [21 · Operation scheduler wiring](21-async-scheduler.md) | [06](06-dashboard.md) · [12](12-actions.md) | Every mutation and batch fetch/refresh is scheduler-bounded, lock-released during Git subprocess calls, and really cancellable. |
| ☑ | [22 · Provider HTTP transport, credentials, MCP isolation](22-provider-http-credentials.md) | [08](08-providers.md) · [06](06-dashboard.md) · [17](17-mcp.md) | Provider connect uses the real HTTPS adapters (no `curl.exe`), tokens are readable back, and the MCP binary is verifiably provider-free. |
| ☑ | [23 · Repository and evidence hygiene](23-repo-evidence-hygiene.md) | None | `SpiderGit.rar` untracked, a large repository's status no longer hard-fails as "corrupt," and plans 09/10/13/14/15/16/18 have real, honest evidence (five corrected from ☑ to ⚠ above). |
| ☑ | [24 · TanStack Query adoption and a real weekly report](24-frontend-architecture.md) | [06](06-dashboard.md) · [18](18-insights.md) | `App.tsx` actually uses its TanStack Query dependency for the dashboard snapshot; plan 18.2's weekly report is now reachable via a real **Export report** button backed by real commit history. |
| ☑ | [25 · Review-gated commit and secret-scanned push](25-commit-review-gate.md) | [12](12-actions.md) · [14](14-writes.md) | `ReviewStore` is genuinely called; partial-stage and unrelated-staged content are rejected before anything is staged; push scans every outgoing commit's own patch for secrets. |
| ☑ | [26 · Real clone execution](26-clone-execution.md) | [11](11-matching.md) · [12](12-actions.md) · [13](13-clone.md) | The app can actually clone a repository: staged, scheduler-bounded, verified, no-replace promoted, and registered only after promotion. |
| ☑ | [27 · Real publish orchestration](27-publish-orchestration.md) | [13](13-clone.md) · [14](14-writes.md) | A plain folder can become a published private repository: init + reclassify, then verified-private remote creation, add, and secret-scanned push. |
| ☑ | [28 · Real batch execution](28-batch-execution.md) | [13](13-clone.md) · [15](15-publish.md) · [16](16-batch.md) | A reviewed bulk operation actually runs: revalidated, scheduler-bounded, real cancellation, genuinely linked to a batch record. |
| ☑ | [29 · Real code search execution](29-search-execution.md) | [18](18-insights.md) | Code search actually runs: a trusted `rg` resolved from `PATH`, grouped by checkout, globally capped, scheduler-bounded. Closes the last backend gap from the plan-23 backfill. |
| ☑ | [30 · Configurable launchers](30-configurable-launchers.md) | [06](06-dashboard.md) | Sub-project E1. IDE, terminal, and file-explorer launcher commands are user-configurable templates (not hardcoded to `code.cmd`), validated and persisted device-wide, with a settings UI. |
| ☑ | [31 · Sub-project E overview](31-ui-wiring-overview.md) | [26](26-clone-execution.md) · [27](27-publish-orchestration.md) · [28](28-batch-execution.md) · [29](29-search-execution.md) | Design and decomposition only: four new UI surfaces (search, clone, publish, batch) over already-complete backends, each its own plan (32-35). |
| ⚠ | [32 · Search panel](32-search-panel.md) | [31](31-ui-wiring-overview.md) | New "Search" nav tab wired to the real `search_code` backend. Automated gates pass; live manual exercise through the Tauri shell was not performed (see evidence). |
| ⚠ | [33 · Clone picker](33-clone-picker.md) | [31](31-ui-wiring-overview.md) | "Clone…" toolbar button and modal wired to the real `clone_repository` backend, with unit tests. Automated gates pass; live manual exercise through the Tauri shell was not performed (see evidence). |
| ⚠ | [34 · Publish form](34-publish-form.md) | [31](31-ui-wiring-overview.md) | "Publish…" inspector button and form wired to the real `initialize_plain_folder`/`publish_repository` backends, with unit tests. Shown for plain folders and already-initialized-but-unpublished checkouts. Automated gates pass; live manual exercise through the Tauri shell was not performed (see evidence). |
| ⚠ | [35 · Batch selection](35-batch-selection.md) | [31](31-ui-wiring-overview.md) | "Select" mode + bottom action bar wired to the real `preview_batch`/`execute_batch_operation` backends, with unit tests. Last of sub-project E's four surfaces. Automated gates pass; live manual exercise through the Tauri shell was not performed (see evidence). |

## Working builds

- [x] **Local inventory** 01–06. Inspect real repositories without network access.
- [x] **Organized portfolio** 07–11. Connect providers, reconcile and organize copies. Plans 09 and 10 share the contract in 08.
- [ ] **Controlled changes** 12–16. Plan 12 can start after 07. Plan 14 can proceed independently of the provider adapters. **Corrected 2026-12-09: 13/14/15/16 are ⚠, not done — see above.**
- [ ] **Agent and reporting** 17–18. MCP can start after reconciliation. Reports need local history and sync evidence. **Corrected 2026-12-09: 18 is ⚠ — search cannot run; the shipped report view doesn't use the tested backend.**
- [x] **Distribution** 19. Verify the complete upgrade and recovery path. (The release-mechanics verification itself holds; see the plan 19 note above.)

Each working build gets a local install smoke test and evidence record. Tagging, signing with production keys and publishing require an explicit release decision.
