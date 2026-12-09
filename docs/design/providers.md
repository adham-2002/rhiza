# Provider and reconciliation contract

## Boundary

Use one Rust adapter per service. The UI asks what an account supports. It never branches on provider-specific raw response fields. Native Git owns clone, fetch and push. An API session and SSH access can represent different principals.

| Method | Input | Result |
|---|---|---|
| probe | validated instance, credential reference | principal ID, display name, observed capabilities and limitations |
| listPage | account ID, scope, opaque cursor | items, next cursor, coverage, optional retry time |
| getRepository | account ID, stable ID or verified full path | canonical record or typed error |
| listNamespaces | account ID, cursor | eligible owner IDs and creation hints |
| createPrivate | approved owner ID, slug, operation ID | verified remote record or ambiguous outcome |
| disconnect | account ID | credential removal and access-view invalidation |

A normalized record contains provider, instanceKey, externalId as string, fullPath, displayName, visibility, archived, parentId if known, defaultBranch if available, webUrl, safe transport endpoints, observedAt and capability hints. Treat missing permission data as unknown. A local operation ID does not guarantee server-side idempotency.

## Account lifecycle

1. Choose provider and instance. Validate HTTPS and an explicit host and base path. Reject embedded credentials, invalid certificates and changed origins. Never forward credentials across redirects.
2. Start with read access. A user-supplied scoped token through a native prompt is the initial implementation choice. Validate with the identity endpoint and store through the OS credential manager. Offer reauthentication for expired access. Avoid broad scopes for listing.
3. Fetch pages under an account-scoped generation. Deduplicate by stable remote identity. Record restricted coverage explicitly. Treat 401 as sign-in required, 403 as permission or throttling depending on headers, 404 as missing or inaccessible, 429 as throttled and 5xx as transient. Retry only idempotent reads with capped jitter and server delay. Cancel repeated cursors.
4. Commit the generation only when complete. A missing item loses that account's visibility after successful reconciliation. Other accounts and local links survive. On disconnect remove private metadata no longer accessible, preserving user-authored organization and sanitized local references.
5. For publication request appropriate write authorization just in time. GitHub personal creation uses POST /user/repos, organization creation uses POST /orgs/{org}/repos. GitLab uses POST /api/v4/projects with namespace_id. Request private explicitly and no initial content. Recheck provider documentation, instance constraints and actual response before enabling push.

## Matching precedence

| Input | Decision |
|---|---|
| Prior explicit binding plus unchanged verified identity | Retain the binding. A contradictory new ID opens review. |
| Same instance and stable ID with a new path | Keep endpoint and annotations, retain old path as a hint. Reused names never override a contradictory ID. |
| Unique verified exact clone key | Propose a checkout link with recorded provenance. A primary origin can auto-link when no conflict exists. |
| Additional upstream or push URL | Store a relationship only. Never infer that fork, upstream and mirror are one codebase. |
| Unresolved alias, identical basename, matching commit or conflicting hints | Show candidates and require manual review. |
| No associated remote | Show local only. A configured but unmatched remote is unresolved. |
| Provider record without any known copy | Show remote only within the scanned scope. A previously known unavailable copy stays missing. |

Examples: git@github.com:team/app.git and https://github.com/team/app map to the same public-host key. git@work:team/app needs an explicit alias. gitlab.example/a/b/app and gitlab.example/a/c/app differ. Preserve original case for display. Include non-default ports unless a configured mapping establishes equivalence.

## Add another provider

- [ ] Define instance and identity semantics, visibility boundary and supported transports.
- [ ] Implement a list-only adapter first. Supply fixtures for nested names, duplicates, pagination, throttling, account loss and rename.
- [ ] Register capabilities and pass the shared contract suite without editing the dashboard.
- [ ] Add creation only after independent permission, private visibility and ambiguous-retry tests. Unsupported providers continue as Git URL links.
