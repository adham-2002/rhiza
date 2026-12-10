# 37 - GitHub account section and repo import

Status: in progress
Depends on: 08/09 (provider framework), 22 (GitHub adapter), 33 (clone picker), 35 (batch selection), 36 (appearance)

## Goal

A GitHub account section in Settings that proves which account is connected, and a repo
list that lets the user pick repositories to clone into a folder they choose. Nothing is
ever pushed to GitHub by this feature.

## What already exists

- `crates/providers/src/github/mod.rs`: `probe` (`GET /user`), `list_page`
  (`GET /user/repos?affiliation=owner,collaborator,organization_member&visibility=all&per_page=100`),
  `lookup_repository`, `create_private`.
- `crates/application/src/dashboard.rs`: `connect_provider_account` /
  `disconnect_provider_account`, plus `store_protected_token` / `load_protected_token` /
  `delete_protected_token` (DPAPI, outside SQLite).
- `crates/application/src/clone.rs`: `clone_repository(root_id, folder_name, source_url,
  scheduler, cancel)` with a staging directory and a no-replace promote, so a failed or
  partial clone never lands in the user's folder.
- `apps/desktop/src/App.tsx` providers view: PAT form, connect, list, disconnect.

The feature is built on these. No second GitHub client, no second token store.

## Gaps to close

1. **Identity for display.** `ProviderPrincipal { principal_id, display_name, capabilities }`
   carries no login and no avatar. Add `login: String` and `avatar_url: Option<String>`.
   GitHub `GhUser` already parses `login`; add `avatar_url`.
2. **Avatar bytes.** The webview should not load `avatars.githubusercontent.com` directly
   (CSP and a network round trip per render). Add a command `get_provider_avatar(account_id)`
   that fetches the avatar through the existing HTTP transport and returns a data URL,
   mirroring `get_background_image` from plan 36.
3. **Repo facts the table needs.** `RemoteRepoRecord` has `full_path`, `visibility`,
   `default_branch`, `archived`, `is_fork`, clone URLs. Add `size_kb: u64` and
   `updated_at: Option<String>` so the table can show size and last push without a second
   API call.
4. **No-token path.** A GitHub username with no token lists public repos only. Add an
   anonymous client mode that calls `GET /users/{login}/repos?type=owner&per_page=100`
   without auth headers, and make the application service refuse private entries in that
   mode even if the API were to return one.

## UI

Settings -> GitHub account:

- Connected: avatar, display name, `@login`, provider, connected since. Token is never
  rendered; show `Token stored on this machine` and a Replace / Disconnect action.
- Not connected: paste a fine-grained PAT, validate against `GET /user`, then connect.
  One line of copy above the field: what scope to grant (read-only Contents) and why
  (to list repositories and clone them; the app never pushes).
- Second entry point: `Use a public username instead` -> username field -> public-only list.

Repo list (below the account section):

- Columns: name, owner, private/public, size, last updated, default branch, already here.
- Search box and visibility filter above the list; both operate on the loaded page set.
- Per-row checkbox, plus Select all. Select all only changes selection. It never clones.
- Bottom bar: `N selected` -> `Review`.

Review step, before any byte is written:

- Destination folder (picked with the existing folder picker).
- Which selected repos already exist locally (match on remote URL in the catalog).
- Which folder names collide with each other or with existing files.
- Confirm button is the only thing that starts a clone.

Clone:

- One `clone_repository` call per selected repo, sequential, with per-repo state
  (queued / cloning / done / failed) and a per-repo failure reason from
  `provider_error_to_ipc` or the git error, not a single collapsed message.
- Cancel stops the queue and leaves completed clones in place.

## Tests

- Domain: `RemoteRepoRecord` size/updated round-trip; anonymous mode filtering of private
  repos (a public repo passes, a private one is dropped).
- Application: review-before-clone refuses a colliding folder name; a clone failure for one
  repo does not stop the rest of the queue.
- Desktop: `BackgroundControls`-style component tests for the repo table (search, filter,
  select all selects without cloning) and the review panel (shows already-present rows).

## Evidence

Record screenshots in `docs/evidence/37.md`: account section with avatar, repo list with
search and selection, review panel with a collision, and per-repo clone results.
