# User journeys and interfaces

## Main window

Use a quiet dark desktop layout. Left navigation holds workspace switcher, All projects, Needs attention, Remote only, Folders, Collections, Activity and Settings. The center stays visible when a right inspector opens. A top search field, scope breadcrumb, refresh time and cancelable progress remain available. At narrow widths move the inspector to a dedicated view with a back action that restores scroll and focus.

| View | Primary content | Main action |
|---|---|---|
| Welcome | Choose root, preview exclusions, review trusted checkouts. Account connection optional. | Scan locally |
| Portfolio | Product rows with repo and checkout counts. Expand to branch, staged, modified, untracked, conflict, stash, ahead/behind and last refresh. | Inspect a specific copy |
| Needs attention | Conflicts, missing upstream, unpublished changes, failed scans and stale data as separate reasons | Explain and resolve one reason |
| Remote only | Host, account access, full namespace, privacy, archived indicator and last inventory success | Preview clone |
| Folders | Manifest, path, suggested ignore rules and Git ancestry status | Review initialization |
| Inspector | Overview, Changes, History, Remotes, Notes and Activity. Show path and identity above actions. | Open editor or review a change |
| Connections | Host, principal, scope, sync time, transport diagnostics and limitations | Test or reconnect |
| Activity | Timestamp, operation, target, result, duration, sanitized detail and batch progress | Retry via fresh preview |
| Settings | Roots, identity, polling, exclusions, editor, backup, MCP access and updates | Preview effects before saving |

Count products, repositories and checkouts separately. A conflicted dirty checkout contributes once to Needs attention. Label overlapping filters. Distinguish clean from unknown with text and icon. Keep branch and path in isolated bidirectional elements. Ctrl+K focuses search, arrows navigate, Enter inspects and Escape returns. Never bind a single key to a mutation. Test high contrast, 125% and 150% scaling and long unbroken names.

## Typed IPC

The native Rust core issues IDs, enforces scope, parses Git status bytes and constructs typed DTOs. React calls `apps/desktop/src/lib/ipc.ts` using `ts-rs` generated bindings from Rust transport DTOs, verified by a CI drift test. Keep Tauri commands thin and avoid exposing native command strings or raw Git output to the renderer.

| Operation | Request | Response |
|---|---|---|
| register_root | native picker result, workspaceId, depth | rootId, scope summary |
| scan_root | rootId, generation | jobId with discovered, row, failure and finished events |
| status | checkoutId, generation | parsed typed status DTO and observation timestamp |
| detail | checkoutId, section, cursor | bounded typed page and next cursor |
| sync_account | accountId, generation | jobId and coverage events |
| preview_action | operation enum, target IDs, typed options | reviewId, effects, blocked reasons, expiry |
| confirm_action | single-use reviewId | jobId or stale-review error |
| cancel_job | jobId | cancellation requested or already terminal |

All events carry jobId, scope ID, sequence and generation. Error fields include code, safeMessage, retryable and optional diagnosticId. Map denied, missing, corrupt, unavailable, timeout, cancelled, invalid input, authentication, rate limit and stale review separately. Never interpret Git strings as markup.

## MCP v1

User enables access per workspace in desktop settings. Launch the standalone Rust stdio executable (`spidergit-mcp.exe`, built with the official `rmcp` SDK) without a web port or Node.js runtime. Link `crates/application` in read-only mode only, sharing the same Rust Git runner, byte parser and read-only SQLite access. Constrain concurrency and total response size.

| Tool | Valid input | Output |
|---|---|---|
| list_projects | optional allowed workspaceId, cursor, limit 1–50 | IDs, display names, compact last-known counts, observedAt, next cursor |
| get_status | allowed checkoutId | live status, completeness, observedAt, optional stale fallback marked explicitly |
| get_detail | allowed checkoutId, section changes or history, limit 1–20 | relative display paths or short commit summaries with truncation flags |
| scan_now | allowed workspaceId, optional cursor | fresh observations for up to 27 registered trusted checkouts, errors per item, next cursor |

Default deny until opt-in. Validate each call against current grants. Never accept a caller-supplied working directory. Treat filenames and commit messages as untrusted text. Return no notes, absolute paths, credentials or file bodies. Missing schema or unavailable cache returns a typed error. MCP read-only describes tool behavior and does not sandbox other local software.

Example client configuration after building, with paths to replace

```json
{"mcpServers":{"spidergit":{"command":"C:/Tools/SpiderGit/spidergit-mcp.exe","args":[]}}}
```
