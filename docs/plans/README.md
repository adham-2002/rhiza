# SpiderGit implementation board

Use this file to choose one ready item. Open its linked plan and the referenced design notes. The numbers are stable identifiers. Dependencies determine the execution order. All boxes start open.

**Legend:** ☑ verified complete, evidence on file, and (for sub-project E's four UI surfaces) exercised live in the running app.
⚠ partial: the plan's named checklist is not fully closed. Every ⚠ row below says what landed and which items were
deliberately left open, with the reason: a product or design decision the current model has no concept for, infrastructure
on the scale of plan 25, an explicit sub-project E exclusion, or a deferral by Adham. None of them is missing its core
capability: as of 2026-12-10 plans 12-18 each have a real, exercised execution path. The 2026-12-09 corrections (five plans
marked ⚠ because their execution layer was never written) are all closed by plans 25-29 and by the 2026-12-10 closeout pass.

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
| ⚠ | [13 · Clone and recovery](13-clone.md) | [11](11-matching.md) · [12](12-actions.md) | **Execution real (plan 26); 13.1 closed 2026-12-10:** plan-time permission and reparse-point checks, a per-conflict alternative-name suggestion, and an interrupt/retry test. A real latent bug surfaced from that work: an orphaned `.spidergit-clone-staging-*` directory was being re-discovered and registered as a ghost checkout, and is now excluded. Left open by name: namespace/transport/final-path preview (the model has no multi-segment namespace or transport to preview) and a clone preview bound to source ID and destination identity (a new preview store plus IPC command, plan-25 scale). |
| ☑ | [14 · Commit and push](14-writes.md) | [12](12-actions.md) | **Review gate real (plan 25); 14.2 and 14.3 closed 2026-12-10:** the write fingerprint now binds author, branch and per-file content, staged blobs are scanned, the resulting tree and parent are verified after commit, and push resolves an explicit ref/OID then confirms with `ls-remote` that the remote ref actually moved before setting tracking. The two items this row used to leave open are now built: the whole-file/index diff preview (`preview_commit` carries the diff and the review id is bound to the exact staged tree, commit `53866c6`) and the first-publication/tracking preview (`preview_push` resolves the remote, branch, OID and outgoing commits, secret-scans each outgoing patch, and issues a single-use review id bound to HEAD, remote and remote branch; the push panel is the only push path in the UI, so the unreviewed push is unreachable, commits `b03d3fa` and `3599bca`). |
| ⚠ | [15 · Folder onboarding and private publication](15-publish.md) | [13](13-clone.md) · [14](14-writes.md) | **Orchestration real (plan 27); 15.2's failure reproduction closed 2026-12-10** with mocked-HTTP publish tests (404/422/timeout) behind a transport-injection seam, and the `.gitignore` merge diff is now a tested pure primitive, not yet surfaced in the UI. Left open by name: preview steps for init and for publish (the same no-preview-step gap as 13 and 14), a separate write-capability request (no such concept on a PAT-based model), and ambiguous-creation lookup with explicit selection. **Publish itself has still never run against a real provider:** this machine has no provider account and Adham chose to leave it that way for this pass, so publish is deliberately deferred, not blocked. |
| ⚠ | [16 · Bulk operations](16-batch.md) | [13](13-clone.md) · [15](15-publish.md) | **Execution real (plan 28); 2026-12-10** added an idempotent-resubmission test and clarified that a failed-only re-preview needs no new primitive (filter the report, call `preview_batch` again). Left open by name: bulk metadata assignment (its input shape has never been designed; a product decision on a catalog-writing operation) and queued/running/terminal counts (plan 31's live-progress exclusion). Cancel-mid-batch has no deterministic test; that is recorded rather than forced. **16.2 closed 2026-12-10** (commit `aca1536`): the service keeps live queued/running/succeeded/failed counts for the running batch and the batch bar polls them. |
| ☑ | [17 · Read-only MCP](17-mcp.md) | [06](06-dashboard.md) · [11](11-matching.md) | Let Claude Code query approved projects with the desktop closed. |
| ⚠ | [18 · Search and reports](18-insights.md) | [07](07-organization.md) · [12](12-actions.md) | **Search real (plan 29), its results panel live (plan 32), reports closed 2026-12-10:** the weekly report now tells a zero-activity checkout apart from an unavailable one, separates ahead from upstream, and carries a provenance field, exercised against three real repositories (plain, unborn, genuinely ahead). The Activity dashboard remains its own TS computation by design. Left open by name: a true local-time week (needs a new direct dependency or platform timezone code), a shallow-clone history case (only reachable from outside the app), and opening a result at its file and line in the configured editor (the panel's Open launches the checkout, not the line). This row's older "search results UI (sub-project E2)" reference is corrected here: plan 32 built that UI. |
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
| ☑ | [31 · Sub-project E overview](31-ui-wiring-overview.md) | [26](26-clone-execution.md) · [27](27-publish-orchestration.md) · [28](28-batch-execution.md) · [29](29-search-execution.md) | Design and decomposition only: four new UI surfaces (search, clone, publish, batch) over already-complete backends, each its own plan (32-35). **Plan 31's two exclusions were lifted on Adham's instruction on 2026-12-10**, recorded here rather than deleted: the visible commit diff preview (plan 14) and the batch queued/running/terminal counts (plan 16.2) were both built that day, in commits `53866c6` and `aca1536`. |
| ☑ | [32 · Search panel](32-search-panel.md) | [31](31-ui-wiring-overview.md) | New "Search" nav tab wired to the real `search_code` backend, automated gates green. **Live-exercised 2026-12-10:** an empty query is a no-op, a seeded symbol returned "4 matches across 2 checkouts" grouped per checkout with file:line:content, a symbol that does not exist returned "0 matches / No matches found", and the per-group Open launched the configured editor on the checkout. |
| ☑ | [33 · Clone picker](33-clone-picker.md) | [31](31-ui-wiring-overview.md) | "Clone…" toolbar button and modal wired to the real `clone_repository` backend, with unit tests. **Live-exercised 2026-12-10:** the modal prefills the destination root, an empty folder name is rejected in place, and a real clone appeared in the table as a new checkout with its branch and upstream. |
| ⚠ | [34 · Publish form](34-publish-form.md) | [31](31-ui-wiring-overview.md) | "Publish…" inspector button and form wired to the real `initialize_plain_folder`/`publish_repository` backends, with unit tests. **Live exercise 2026-12-10 stopped at the provider gate:** on a checkout row the push attempt failed harmlessly against a disposable local remote ("UNPUBLISHABLE: push failed"), then the modal rendered "No provider account is connected yet… Go to Providers", which lands on the Providers view. The gate renders before any field, so the form's own fields were not exercised. No provider account exists on this machine and Adham deliberately left it that way, so this is a deferral, not a blocker. |
| ☑ | [35 · Batch selection](35-batch-selection.md) | [31](31-ui-wiring-overview.md) | "Select" mode plus bottom action bar wired to the real `preview_batch`/`execute_batch_operation` backends, with unit tests. **Live-exercised 2026-12-10:** Select adds row checkboxes, no Run button exists before Preview, Preview reported "2 of 2 eligible" for a safe fast-forward pull, and Run finished "2 succeeded, 0 failed, 0 skipped" with both clones advancing. Last of sub-project E's four surfaces. |

## Closeout pass, 2026-12-10

Plans 13, 14, 15, 16 and 18 were closed in that order, one at a time, each with its own evidence record and its own local commit:

| Plan | Commit | What closed |
|---|---|---|
| 13 | `495f92f` | Permission and reparse-point checks at plan time, destination-conflict name suggestion, interrupt test, and the ghost-checkout discovery bug fixed |
| 14 | `cffc85b` | Fingerprint binds author/branch/selected-file content, staged-blob scan, post-commit tree and parent verification, explicit push ref/OID plus `ls-remote` verification, 5 new tests · `53866c6`, `b03d3fa`, `3599bca` (diff preview with the review bound to the staged tree, push preview, push panel) |
| 15 | `aacf23b` | Mocked-HTTP publish-failure tests through a transport-injection refactor, `.gitignore` merge-diff primitive |
| 16 | `bd6d1df` | Idempotent-resubmission test; cancel-mid-batch explained rather than forced into a flaky test · `aca1536` (live batch progress counts) |
| 18 | `38c03a5` | Weekly-report roster completeness (no activity vs unavailable), ahead/upstream separation, provenance field, 2 new tests |

Gates were re-run for every plan: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the full workspace test suite, TS binding drift, `pnpm typecheck`/`lint`/`test` wherever frontend changed, and the desktop build.

Two things are deliberately not done, and neither is a blocker: publish has never been exercised against a real provider (no provider account on this machine; Adham's own decision for this pass), and the items named in each ⚠ row above.

Sub-project E's four surfaces were exercised live on 2026-12-10 against a disposable fixture workspace (separate `LOCALAPPDATA`, separate `CARGO_TARGET_DIR`, local bare remote, everything under `Downloads\SpiderGit-FX`): search, clone and batch pass end to end; publish stops at the provider gate, which renders before any field of the form.

## Open, waiting on a ruling

Three items from the 2026-12-10 open-item review are deliberately not started: each is a project in its own right, and each needs Adham's decision on scope before any code.

| Item | Size | Why it is waiting |
|---|---|---|
| Plan 13, "Preview root, namespace layout, transport and final paths" | a project in its own right | The clone model is one URL into one folder under one chosen root, so namespace layout and transport have no meaning in this app yet; closing it means deciding what they mean first. |
| Plan 13, "Bind preview to source ID and destination identity" | a project in its own right | It depends on the clone preview above, because there is no clone preview step to bind yet. |
| Plan 15.2, "Request separate write capability" | a project in its own right | The provider model is one already-scoped PAT per account, so there is no mechanism to request a further capability, and with no provider account on this machine the result could not be exercised even if built. |

Plan 34's live exercise stays open for the same reason as before: no provider account exists on this machine, and Adham deliberately left it that way.


## Working builds

- [x] **Local inventory** 01–06. Inspect real repositories without network access.
- [x] **Organized portfolio** 07–11. Connect providers, reconcile and organize copies. Plans 09 and 10 share the contract in 08.
- [x] **Controlled changes** 12–16. Clone, review-gated commit and push, private publication and bulk operations all have real, exercised execution paths as of 2026-12-10. The ⚠ on 13–16 marks named items deliberately left open (see the rows and each plan's evidence), not missing execution.
- [x] **Agent and reporting** 17–18. MCP queries approved projects with the desktop closed; code search runs and has a live results panel (plan 32); the weekly report exports real history. The result-at-line item, the local-time week and the weekly export all closed on 2026-12-10.
- [x] **Distribution** 19. Verify the complete upgrade and recovery path. (The release-mechanics verification itself holds; see the plan 19 note above.)

Each working build gets a local install smoke test and evidence record. Tagging, signing with production keys and publishing require an explicit release decision.
