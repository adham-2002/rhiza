# Catalog and Git truth

## Domain model

A workspace owns roots and a default author profile. A project is a user-defined product. A repository is a logical codebase. A checkout is one working directory. An endpoint is a provider repository or a known Git URL. One project can include several codebases. One codebase can have many checkouts and explicitly linked mirrors. Grouping never changes Git configuration.

| Table | Required fields and invariants |
|---|---|
| workspace, root | UUID, label, identityRef, canonicalPath, filesystemKey, depth, exclusions, enabled. One active owner per root. Resolve overlap before writes. |
| project, repository | UUID, workspaceId, label, archivedAt. Repository has optional projectId. Support an unassigned inbox. |
| local_item | UUID, rootId, optional projectId for a folder or repoId for a checkout, displayPath, volumeFileId, canonicalKey, commonGitDirKey, kind, trust, lastSeenGeneration. Unique active canonicalKey. |
| account | UUID, provider, instanceKey, principalId, label, credentialRef, lastSuccessAt. Unique provider + instance + principal. |
| endpoint, access | Endpoint ID, provider, instanceKey, externalId, namespace, cloneKeys, optional repoId. Unique verified provider + instance + externalId. Access joins account and endpoint with permissions and generation. |
| remote_link | localItemId, remoteName, direction, ordinal, normalizedKey, optional endpointId, resolution, provenance. Unique checkout + name + direction + ordinal. |
| collection, tag, membership | Workspace-scoped normalized labels. Use typed association tables with foreign keys for each supported target. |
| annotation, saved_view | Target ID, note, pinned, revision. Versioned filter JSON, sort, visible columns and scope. Detect concurrent note edits. |
| observation | One latest successful row per checkout with schemaVersion, generation, scannedAt, elapsedMs and compact status JSON. Keep lastAttemptAt and error independently. |
| action, batch | Operation UUID, parentId, actor, target IDs, review digest, state, start/end time, sanitized arguments, error code, exit and redacted summary. Preserve audit on detach. |

Use UTC for persisted instants and local time for display. Index workspace membership, normalized path, endpoint lookup keys, tag joins and descending action time. User metadata survives cache cleanup. Prune expired detached snapshots after seven days. Keep last 200 actions in the default view and make retention configurable. Never store raw token-bearing URLs. Backups include private notes and use the same local-user access controls.

## Git status contract

Run inside the verified checkout through an argv array. This display form is for comparison in an isolated fixture.

```sh
git --no-optional-locks -c core.quotepath=false -c core.fsmonitor=false status --porcelain=v2 --branch --show-stash --untracked-files=normal -z
```

Parse bytes before display decoding. Read NUL-delimited records. Headers include branch.oid, branch.head, branch.upstream, branch.ab and stash. For records 1, 2 and u consume exactly 8, 9 and 10 space-delimited prefix fields respectively including the record type. Preserve the remaining path bytes including leading spaces. Type 2 consumes the next NUL field as the original path. Type u counts once as conflict. For 1 and 2 count X and Y independently when non-dot. Preserve submodule flags. Count ? as an untracked entry, skip ! and tolerate unknown headers. Unknown body records or truncation make the result incomplete.

An unborn branch has no commit. A detached head has no active branch. Absent divergence data is null. An upstream name without a tracking ref is a separate missing state. Ahead/behind compare local tracking refs and can be stale until fetch. A normal untracked entry may represent a whole directory. Never use this list as a complete security scan.

Example fixture expectation for one MM entry, one untracked directory and no upstream

```json
{"staged":1,"unstaged":1,"untrackedEntries":1,"conflicts":0,"upstream":null,"ahead":null,"behind":null,"complete":true}
```

## Refresh sequence

Read last success, show age, issue generation, stream rows, discard superseded responses, persist accepted snapshots in short transactions. A timeout updates attempt status only. A lost root preserves the previous records. On external mutation, explicit refresh or foreground return, recompute live state. Query keys include workspace, checkout ID and operation parameters. The native host validates DTO schema versions before caching. Treat all cached fields as display data when approving writes.
