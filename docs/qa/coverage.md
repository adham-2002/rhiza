# Reference coverage

| Uploaded reference | Implementation modules | Deliberate change |
|---|---|---|
| Preparation and source layout | 01–03 | Native runner and typed contracts from the start |
| Scanner, status, SQLite and dashboard | 02–06 | Cache age, trust and stale results made explicit |
| Fetch, probe, pull, editors and logs | 12, 16 | Reviewed target and recoverable journal |
| Native execution and cloud inventory | 03, 08–11, 13 | Account-scoped GitHub and GitLab, extension contract |
| Plain folders and private repositories | 04, 14–15 | Publication depends on reviewed commit and push |
| Workspaces, identity and organization | 02, 07 | Product grouping, saved views and reversible linking |
| Commit, push and secret warnings | 14 | Scan outgoing history as well as staged content |
| Standalone MCP | 17 | Read-only local helper with explicit workspace scope |
| Batch, search and weekly report | 16, 18 | Frozen selections and deduplicated activity |
| Windows pitfalls, CI and updates | 01, 03–06, 19 | Restore drills and measured release evidence |

## Deferred with reasons

- PR and issue dashboards need additional provider permissions and pagination. Revisit after inventory sync is reliable.
- Worktree creation, switching and removal touch external work. Recognition of existing worktrees is included now.
- Agent writes, force push, remote deletion, bulk commit and unattended publication require separate authority and recovery designs.
- Semantic search, global filesystem watchers, cloud syncing, a public plugin runtime and mobile clients add operational scope beyond a personal local organizer.
- Bitbucket, Azure DevOps, Gitea and GitHub Enterprise are future adapter candidates. Their hosted inventory support is not included in v1.
