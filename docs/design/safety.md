# Operation safety and recovery

## Authority

Folder discovery can inspect directory markers. Git commands on untrusted projects are blocked until the owner trusts the specific checkout. A repository can configure filters, hooks, helpers or SSH programs. Argument arrays alone do not prevent execution through Git configuration. Disable optional integrations on automatic reads, reject unsafe remote transports and validate effective URLs including rewrites and push URLs. Quarantine unsupported configurations. Never weaken safe.directory, certificate checks, host key checking or antivirus settings.

Use known executables, no shell interpolation, no embedded credentials and no inherited repository-routing variables. Disable interactive prompts for background operations including credential manager and SSH prompts. Prompt for authentication through a separate user-initiated flow. Confirm editor launch for untrusted directories.

## Execution budget

| Operation | Initial timeout | Concurrency |
|---|---|---|
| Status | 8 s | Six read slots |
| Probe | 15 s | Shared action pool of three |
| Fetch and push | 60 s each | One writer per common Git directory |
| Clone | 180 s | Two within the action pool |
| Search | 10 s total | One active query per window |
| Local mutations | 30 s per step | Serialize and reconcile on timeout |

## Review lifecycle

Preview has no mutation. Present checkout path, account, effective target, exact refs, author, selected files, excluded sensitive names and the proposed effect. Bind the review to the operation, immutable target IDs, file identity, HEAD, index tree, relevant content fingerprints and expected remote state. Store a short-lived single-use review on the native side. Revalidate after acquiring the operation lock. Changes invalidate the review.

Persist queued before side effects. Move to running, then succeeded, failed, cancelled, interrupted or outcome unknown. Record per-step progress for multi-step operations. A timeout after a server request can mean success. Verify before a retry. Keep sanitized diagnostic codes and at most 2 KiB of redacted error text. Strip URL credentials, headers, secret-looking fragments and commit messages before persistence. Reject writes if the journal cannot start.

## Action-specific gates

- **Fetch** changes remote-tracking refs. Show the target remote. Never silently prune or fetch during status refresh.
- **Fast-forward** fetch first with approval, then resolve exact upstream OID. Recheck ancestry, current branch, index, worktree and in-progress operations. Require renewed approval if the target changed. Use fast-forward only. Never merge divergent histories or stash work automatically.
- **Stage** use literal pathspecs and explicit selection. Evaluate new, deleted, renamed and partially staged paths. Show both sides of a rename. Block unsupported path encodings and nested repository changes until handled explicitly.
- **Commit** stage reviewed selections only. Review all existing staged data and author before committing. Preserve the user's signing and hook policy. A hook can change the result, so verify commit tree and parents and block follow-on steps on mismatch.
- **Push** allow one verified destination and one explicit refspec. Reject mirror configuration, implicit tag publication, forced updates and multiple push targets. Verify effective Git transport separately from provider login. Recheck remote state and validate the resulting remote ref. No automatic retries.
- **Secret review** flag sensitive names such as .env, PEM keys and credential files. Inspect selected file bytes, staged blobs and every newly reachable outgoing commit including intermediate changes. For a new branch without a trusted baseline scan all reachable history. Include commit messages. Block high-confidence secrets and incomplete scans, including unavailable shallow history or unsupported objects. Report rule and path only. Offer local remediation and rescan. This reduces risk and cannot certify absence of secrets.

## Recovery matrix

| Failure | Recovery |
|---|---|
| Disk full before journal start | Refuse mutation, free space, preview again |
| Clone interrupted | Reap children, verify staging ownership, quarantine unexpected contents |
| Init completed, commit rejected | Keep initialized repository and index, inspect and resume |
| Private remote created, push rejected | Keep verified private endpoint, show failed step and retry from fresh preview |
| Push response lost | Compare remote ref with approved OID, distinguish success, failure and unknown |
| External edit or lock | Invalidate review, show changed state, never delete a foreign lock |
| Update fails | Preserve installed version when possible. Restore prior compatible binary and verified catalog backup together. |
