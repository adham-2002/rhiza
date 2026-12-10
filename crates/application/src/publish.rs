use crate::dashboard::{
    LocalInventoryService, build_snapshot, build_target_registry, load_protected_token,
    parse_provider, scan_outgoing_history_for_secrets, scheduler_lock_key,
};
use crate::scheduler::OperationScheduler;
use spidergit_domain::{DashboardSnapshot, IpcError, IpcErrorCode, ManifestKind, ProviderKind};
use spidergit_git::onboard::{
    OnboardError, create_gitignore_if_missing, verify_plain_folder_for_init,
};
use spidergit_git::operation::OperationClass;
use spidergit_git::runner::{CancelToken, RunConfig, resolve_trusted_git, run_process_bounded};
use spidergit_providers::auth::{CredentialStore, InMemoryCredentialStore};
use spidergit_providers::github::GitHubAdapter;
use spidergit_providers::gitlab::GitLabAdapter;
use spidergit_providers::http::{HttpTransport, validate_https_instance};
use spidergit_providers::transport::ReqwestTransport;
use spidergit_providers::{ProviderAdapter, ProviderError};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn onboard_error_to_ipc(err: OnboardError) -> IpcError {
    match err {
        OnboardError::NestedInsideGitRepo => IpcError::new(
            IpcErrorCode::Denied,
            "This folder is inside an existing Git repository; initializing it here would create a nested repo.",
            false,
        ),
        OnboardError::ContainsChildGitRepo => IpcError::new(
            IpcErrorCode::Denied,
            "This folder already contains a Git repository inside it; initializing it here would nest repos.",
            false,
        ),
        OnboardError::Io(msg) => IpcError::new(IpcErrorCode::Internal, msg, true),
    }
}

fn provider_error_to_ipc(err: &ProviderError) -> IpcError {
    match err {
        ProviderError::AuthRequired => IpcError::new(
            IpcErrorCode::Authentication,
            "Authentication failed: invalid, expired, or insufficient-scope token.",
            false,
        ),
        ProviderError::Forbidden(msg) => IpcError::new(IpcErrorCode::Denied, msg.clone(), false),
        ProviderError::NotFound => {
            IpcError::new(IpcErrorCode::Missing, "Provider endpoint not found.", false)
        }
        ProviderError::Throttled { .. } => IpcError::new(
            IpcErrorCode::RateLimit,
            "Provider rate-limited this request. Try again shortly.",
            true,
        ),
        ProviderError::Transient(msg) => {
            IpcError::new(IpcErrorCode::Unavailable, msg.clone(), true)
        }
        ProviderError::InvalidHost(msg) => {
            IpcError::new(IpcErrorCode::InvalidInput, msg.clone(), false)
        }
        ProviderError::DuplicateCursor => IpcError::new(
            IpcErrorCode::Corrupt,
            "Provider returned a duplicate pagination cursor.",
            true,
        ),
        ProviderError::UnsupportedCapability(msg) => {
            IpcError::new(IpcErrorCode::InvalidInput, msg.clone(), false)
        }
    }
}

impl LocalInventoryService {
    /// Plan 15.1: converts a registered plain folder into a Git checkout in place — runs
    /// `git init` only if `.git` doesn't already exist, creates a manifest-appropriate
    /// `.gitignore` only if one is missing (never overwriting existing rules), and reclassifies
    /// the *same* catalog row from `plain_folder` to `checkout` rather than creating a new one
    /// (so pinned notes and tags on it survive). Does not stage or commit anything — the caller
    /// reviews and commits via the normal `preview_commit`/`confirm_commit` flow afterward.
    pub fn initialize_plain_folder(
        &self,
        item_id: &str,
        manifest: ManifestKind,
    ) -> Result<DashboardSnapshot, IpcError> {
        let (path, root_path, kind_raw): (PathBuf, PathBuf, String) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT li.display_path, r.display_path, li.kind
                     FROM local_item li JOIN root r ON r.id = li.root_id
                     WHERE li.id = ?1 AND r.enabled = 1 AND li.detached_at IS NULL",
                    [item_id],
                    |row| {
                        Ok((
                            PathBuf::from(row.get::<_, String>(0)?),
                            PathBuf::from(row.get::<_, String>(1)?),
                            row.get::<_, String>(2)?,
                        ))
                    },
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected item is not registered.",
                        false,
                    )
                })?
        };
        if kind_raw != "plain_folder" {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Only a plain folder (not already a Git checkout) can be initialized.",
                false,
            ));
        }

        verify_plain_folder_for_init(&path, Some(&root_path)).map_err(onboard_error_to_ipc)?;

        if !path.join(".git").exists() {
            let git_bin = resolve_trusted_git(&path, None).map_err(|e| e.to_ipc_error())?;
            let cfg = RunConfig {
                timeout: Duration::from_secs(30),
                ..RunConfig::default()
            };
            let out = run_process_bounded(
                &git_bin,
                &["init".to_string(), "-b".to_string(), "main".to_string()],
                &path,
                &cfg,
                &CancelToken::new(),
            )
            .map_err(|e| e.to_ipc_error())?;
            if out.exit_code != Some(0) {
                return Err(IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to initialize a new Git repository in this folder.",
                    true,
                ));
            }
        }
        let _ = create_gitignore_if_missing(&path, manifest);

        {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .execute(
                    "UPDATE local_item SET kind = 'checkout', trust = 'trusted', updated_at = datetime('now') WHERE id = ?1",
                    [item_id],
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Internal,
                        "Failed to reclassify this item as a checkout.",
                        true,
                    )
                })?;
        }

        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        build_snapshot(&catalog, &ws_id)
    }

    /// Plan 15.1's "preview init branch and ignore template" step, read-only: reports the branch
    /// `initialize_plain_folder` would create, whether a `.gitignore` would be written or left
    /// untouched (plus which template lines an existing one is missing), and how many files would
    /// make up the first commit. Writes nothing and runs no Git command.
    pub fn preview_initialize_plain_folder(
        &self,
        item_id: &str,
        manifest: ManifestKind,
    ) -> Result<spidergit_domain::onboard::InitPreview, IpcError> {
        let dir = self.checkout_dir_for(item_id)?;
        let folder_label = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| item_id.to_string());

        let already_initialized = dir.join(".git").exists();
        let existing_gitignore = std::fs::read_to_string(dir.join(".gitignore")).ok();
        let gitignore_exists = existing_gitignore.is_some();
        let gitignore_missing_lines = existing_gitignore
            .as_deref()
            .map(|existing| spidergit_git::onboard::gitignore_merge_diff(existing, manifest))
            .unwrap_or_default();
        let (file_count, file_count_capped) = count_files_for_init(&dir);

        Ok(spidergit_domain::onboard::InitPreview {
            checkout_id: item_id.to_string(),
            folder_label,
            branch: "main".to_string(),
            already_initialized,
            gitignore_exists,
            gitignore_missing_lines,
            file_count,
            file_count_capped,
        })
    }

    /// Plan 15's publish preview step, read-only: names the private repository publish would
    /// create and the account it would be created on, summarises the first commit, and reports
    /// what would stop the run right now (no commit yet, an empty owner or repository name). Talks
    /// to no provider and writes nothing; the only command it runs is the read-only `rev-parse`.
    pub fn preview_publish(
        &self,
        item_id: &str,
        account_id: &str,
        owner_id: &str,
        repo_slug: &str,
        manifest: ManifestKind,
    ) -> Result<spidergit_domain::onboard::PublishPreview, IpcError> {
        let transport: Arc<dyn HttpTransport> =
            Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
        self.preview_publish_with_transport(
            item_id, account_id, owner_id, repo_slug, manifest, transport,
        )
    }

    /// `preview_publish` with the HTTP transport supplied, so a test can script the provider's
    /// answer to "does this repository already exist?" instead of depending on a live network.
    pub(crate) fn preview_publish_with_transport(
        &self,
        item_id: &str,
        account_id: &str,
        owner_id: &str,
        repo_slug: &str,
        manifest: ManifestKind,
        transport: Arc<dyn HttpTransport>,
    ) -> Result<spidergit_domain::onboard::PublishPreview, IpcError> {
        let dir = self.checkout_dir_for(item_id)?;
        let folder_label = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| item_id.to_string());

        let kind_raw: String = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT kind FROM local_item WHERE id = ?1",
                    [item_id],
                    |row| row.get(0),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected item is not registered.",
                        false,
                    )
                })?
        };

        let (provider_raw, account_label, instance_key): (String, String, String) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT provider, label, instance_key FROM account WHERE id = ?1",
                    [account_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected provider account is not connected.",
                        false,
                    )
                })?
        };
        let provider = parse_provider(&provider_raw);
        if matches!(provider, ProviderKind::Other) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Unsupported provider type.",
                false,
            ));
        }

        let already_initialized = dir.join(".git").exists();
        let existing_gitignore = std::fs::read_to_string(dir.join(".gitignore")).ok();
        let gitignore_exists = existing_gitignore.is_some();
        let gitignore_missing_lines = existing_gitignore
            .as_deref()
            .map(|existing| spidergit_git::onboard::gitignore_merge_diff(existing, manifest))
            .unwrap_or_default();
        let (file_count, file_count_capped) = count_files_for_init(&dir);
        let has_commit = already_initialized && head_resolves(&dir);
        let needs_init = kind_raw == "plain_folder";

        let owner = owner_id.trim();
        let slug = repo_slug.trim();

        // Ask the provider whether this name is already taken, so a collision is a choice the
        // user makes rather than an error after the create call. An unanswerable lookup stays an
        // error: it must never be read as "the name is free".
        let existing_repository = if owner.is_empty() || slug.is_empty() {
            None
        } else {
            let token = load_protected_token(account_id)?;
            let instance = validate_https_instance(&format!("https://{instance_key}"))
                .map_err(|e| provider_error_to_ipc(&e))?;
            let creds: Arc<dyn CredentialStore> = Arc::new(InMemoryCredentialStore::default());
            creds
                .store_secret(account_id, &token)
                .map_err(|e| provider_error_to_ipc(&e))?;
            let found = match provider {
                ProviderKind::Github => GitHubAdapter::new(instance, transport, creds)
                    .lookup_repository(account_id, owner, slug),
                ProviderKind::Gitlab => GitLabAdapter::new(instance, transport, creds)
                    .lookup_repository(account_id, owner, slug),
                ProviderKind::Other => unreachable!("rejected above"),
            }
            .map_err(|e| provider_error_to_ipc(&e))?;
            found.map(|record| record.full_path)
        };

        let blocking_issue = if owner.is_empty() {
            Some("Enter an owner or namespace.".to_string())
        } else if slug.is_empty() {
            Some("Enter a repository name.".to_string())
        } else if !needs_init && !has_commit {
            Some(
                "Commit at least one file first: publishing reuses your reviewed first commit, it does not create one."
                    .to_string(),
            )
        } else {
            existing_repository.as_deref().map(|existing| {
                format!(
                    "A repository named {existing} already exists on this account. Choose a different name, or publish to that repository instead of creating a new one."
                )
            })
        };

        Ok(spidergit_domain::onboard::PublishPreview {
            checkout_id: item_id.to_string(),
            folder_label,
            account_id: account_id.to_string(),
            account_label,
            provider,
            owner_id: owner.to_string(),
            repo_slug: slug.to_string(),
            visibility: "private".to_string(),
            target: format!("{owner}/{slug}"),
            needs_init,
            gitignore_exists,
            gitignore_missing_lines,
            file_count,
            file_count_capped,
            has_commit,
            blocking_issue,
            existing_repository,
        })
    }

    /// Plan 15.2: publishes an already-initialized, already-committed checkout as a new private
    /// repository on `account_id`'s provider. Reuses the checkout's existing reviewed first
    /// commit (does not stage or commit anything itself — requires `HEAD` to already resolve),
    /// creates an empty private remote through the real provider adapter, verifies the returned
    /// visibility is actually private before proceeding, adds a non-conflicting remote name, and
    /// pushes with the same outgoing-history secret scan `push_current_branch` uses. Never
    /// deletes a remote as compensation for a later failure — if the push fails after the remote
    /// was created, the remote is left in place for the user to retry against.
    pub fn publish_repository(
        &self,
        item_id: &str,
        account_id: &str,
        owner_id: &str,
        repo_slug: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let transport: Arc<dyn HttpTransport> =
            Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
        self.publish_repository_with_transport(
            item_id, account_id, owner_id, repo_slug, scheduler, cancel, transport,
        )
    }

    /// Plan 15.2's actual implementation, taking the HTTP transport as a parameter so tests can
    /// substitute a mock and exercise real provider-adapter response parsing (status-code
    /// mapping, visibility verification) for scenarios that need the network to behave a
    /// specific way — a name collision, an unavailable namespace, a timeout after the provider
    /// already created the repository — none of which a live network call can deterministically
    /// reproduce in a test. `publish_repository` is the real entry point; it just supplies a
    /// real `ReqwestTransport` here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn publish_repository_with_transport(
        &self,
        item_id: &str,
        account_id: &str,
        owner_id: &str,
        repo_slug: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
        transport: Arc<dyn HttpTransport>,
    ) -> Result<DashboardSnapshot, IpcError> {
        let registry = {
            let catalog = self.catalog.lock().expect("catalog lock");
            build_target_registry(&catalog)?
        };
        let checkout_dir = registry
            .verify_for_execution(item_id)
            .map_err(|e| IpcError::new(IpcErrorCode::Denied, e.to_string(), false))?;
        let git_bin = resolve_trusted_git(&checkout_dir, None).map_err(|e| e.to_ipc_error())?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(30),
            ..RunConfig::default()
        };

        let head_check = run_process_bounded(
            &git_bin,
            &[
                "rev-parse".to_string(),
                "--verify".to_string(),
                "-q".to_string(),
                "HEAD".to_string(),
            ],
            &checkout_dir,
            &cfg,
            cancel,
        )
        .map_err(|e| e.to_ipc_error())?;
        if head_check.exit_code != Some(0) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Commit at least one file before publishing — publish reuses your already-reviewed first commit, it does not create one.",
                false,
            ));
        }

        let (provider_raw, instance_key): (String, String) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT provider, instance_key FROM account WHERE id = ?1",
                    [account_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected provider account is not connected.",
                        false,
                    )
                })?
        };
        let provider_kind = parse_provider(&provider_raw);
        if matches!(provider_kind, ProviderKind::Other) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Unsupported provider type.",
                false,
            ));
        }

        let token = load_protected_token(account_id)?;
        let instance = validate_https_instance(&format!("https://{instance_key}"))
            .map_err(|e| provider_error_to_ipc(&e))?;
        let creds: Arc<dyn CredentialStore> = Arc::new(InMemoryCredentialStore::default());
        creds
            .store_secret(account_id, &token)
            .map_err(|e| provider_error_to_ipc(&e))?;

        let remote_record = match provider_kind {
            ProviderKind::Github => GitHubAdapter::new(instance, transport, creds)
                .create_private(account_id, owner_id, repo_slug),
            ProviderKind::Gitlab => GitLabAdapter::new(instance, transport, creds)
                .create_private(account_id, owner_id, repo_slug),
            ProviderKind::Other => unreachable!("rejected above"),
        }
        .map_err(|e| provider_error_to_ipc(&e))?;

        if remote_record.visibility != "private" {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Provider did not confirm private visibility for the new repository; aborting rather than risk a public leak. The created remote was left untouched for manual review.",
                false,
            ));
        }

        let remotes_out = run_process_bounded(
            &git_bin,
            &["remote".to_string()],
            &checkout_dir,
            &cfg,
            cancel,
        )
        .map_err(|e| e.to_ipc_error())?;
        let existing: HashSet<String> = String::from_utf8_lossy(&remotes_out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .collect();
        let remote_name = if !existing.contains("origin") {
            "origin".to_string()
        } else {
            (1..1000)
                .map(|n| format!("origin{n}"))
                .find(|name| !existing.contains(name))
                .unwrap_or_else(|| {
                    format!(
                        "spidergit-{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_nanos())
                            .unwrap_or(0)
                    )
                })
        };

        let lock_key = scheduler_lock_key(&registry, item_id);
        let add_out = scheduler
            .run_action(OperationClass::LocalMutation, &lock_key, cancel, |c| {
                run_process_bounded(
                    &git_bin,
                    &[
                        "remote".to_string(),
                        "add".to_string(),
                        remote_name.clone(),
                        remote_record.https_clone_url.clone(),
                    ],
                    &checkout_dir,
                    &cfg,
                    c,
                )
            })
            .map_err(|e| e.to_ipc_error())?;
        if add_out.exit_code != Some(0) {
            return Err(IpcError::new(
                IpcErrorCode::Internal,
                format!(
                    "Created the private remote but could not add it locally as '{remote_name}'. The remote on the provider was left in place; add it manually and push."
                ),
                true,
            ));
        }

        if let Some(hit) = scan_outgoing_history_for_secrets(&git_bin, &checkout_dir, &cfg, cancel)
            .map_err(|e| e.to_ipc_error())?
        {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                format!(
                    "Push blocked by secret review ({} found in outgoing history). The remote was created but nothing was pushed; remove the secret and push manually.",
                    hit.rule
                ),
                false,
            ));
        }

        let push_out = scheduler
            .run_action(OperationClass::Push, &lock_key, cancel, |c| {
                run_process_bounded(
                    &git_bin,
                    &[
                        "push".to_string(),
                        "-u".to_string(),
                        remote_name.clone(),
                        "HEAD".to_string(),
                    ],
                    &checkout_dir,
                    &cfg,
                    c,
                )
            })
            .map_err(|e| e.to_ipc_error())?;

        let generation = self.next_generation();
        let outcome =
            crate::dashboard::compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        crate::dashboard::persist_refresh_outcome(&mut catalog, item_id, generation, outcome);

        if push_out.exit_code != Some(0) {
            return Err(IpcError::new(
                IpcErrorCode::Unavailable,
                "Private repository created and remote added, but the first push failed. Retry the push; the remote was not deleted.",
                true,
            ));
        }

        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }
}

/// Counts the files a first commit would pick up, skipping `.git` and stopping at a cap so a huge
/// folder cannot stall a preview. `bool` is true when the cap was hit.
const INIT_PREVIEW_FILE_CAP: u32 = 5000;

/// Whether `HEAD` resolves in this folder, i.e. whether there is a commit to publish. Read-only:
/// runs `git rev-parse --verify -q HEAD` and treats any failure (no Git, no commit) as "no".
fn head_resolves(dir: &std::path::Path) -> bool {
    let Ok(git_bin) = resolve_trusted_git(dir, None) else {
        return false;
    };
    let cfg = RunConfig {
        timeout: Duration::from_secs(15),
        ..RunConfig::default()
    };
    run_process_bounded(
        &git_bin,
        &[
            "rev-parse".to_string(),
            "--verify".to_string(),
            "-q".to_string(),
            "HEAD".to_string(),
        ],
        dir,
        &cfg,
        &CancelToken::new(),
    )
    .map(|out| out.exit_code == Some(0))
    .unwrap_or(false)
}

fn count_files_for_init(dir: &std::path::Path) -> (u32, bool) {
    fn walk(dir: &std::path::Path, count: &mut u32) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            if *count >= INIT_PREVIEW_FILE_CAP {
                return true;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if entry.file_name() == ".git" {
                    continue;
                }
                if walk(&path, count) {
                    return true;
                }
            } else if meta.is_file() {
                *count += 1;
            }
        }
        false
    }

    let mut count = 0u32;
    let capped = walk(dir, &mut count);
    (count, capped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::{LocalItemKind, TrustState};
    use spidergit_providers::http::{HttpRequest, HttpResponse};
    use std::collections::HashMap;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-publish-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn register_plain_folder(
        service: &LocalInventoryService,
        root: &std::path::Path,
        folder: &std::path::Path,
    ) -> String {
        let catalog = service.catalog.lock().expect("catalog lock");
        let ws_id = service.current_workspace();
        let root_id = catalog
            .register_root(
                &ws_id,
                &root.to_string_lossy(),
                &root.to_string_lossy(),
                "fixture-key",
                3,
            )
            .expect("register root");
        catalog
            .upsert_local_item(
                &root_id,
                None,
                &folder.to_string_lossy(),
                &folder.to_string_lossy(),
                None,
                LocalItemKind::PlainFolder,
                TrustState::Untrusted,
                1,
            )
            .expect("register plain folder")
    }

    #[test]
    fn preview_publish_names_the_target_and_blocks_before_a_first_commit() {
        let root = temp_dir("publish-preview");
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join("main.rs"), "fn main() {}\n").expect("write file");
        std::fs::write(folder.join(".gitignore"), "target/\n").expect("write gitignore");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);
        let account_id = "acc-preview";
        crate::dashboard::store_protected_token(account_id, "fake-token-for-tests")
            .expect("store fixture token");
        {
            let catalog = service.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .execute(
                    "INSERT INTO account (id, provider, instance_key, principal_id, label, credential_ref, last_success_at, created_at, updated_at)
                     VALUES (?1, 'github', 'github.com', 'probe', 'Test Account', ?2, datetime('now'), datetime('now'), datetime('now'))",
                    rusqlite::params![account_id, format!("dpapi:{account_id}")],
                )
                .expect("insert fixture account");
        }

        let absent = || {
            ScriptedTransport::once(Ok(HttpResponse {
                status: 404,
                headers: HashMap::new(),
                body: "{\"message\":\"Not Found\"}".to_string(),
            }))
        };

        let preview = service
            .preview_publish_with_transport(
                &item_id,
                account_id,
                "  acme  ",
                "my-app",
                ManifestKind::Rust,
                absent(),
            )
            .expect("preview");

        assert_eq!(preview.target, "acme/my-app", "owner and name are trimmed");
        assert_eq!(preview.account_label, "Test Account");
        assert_eq!(preview.provider, ProviderKind::Github);
        assert_eq!(preview.visibility, "private");
        assert!(preview.needs_init);
        assert!(!preview.has_commit);
        assert!(preview.gitignore_exists);
        assert_eq!(preview.file_count, 2, "main.rs and .gitignore");
        assert!(!preview.file_count_capped);
        assert!(
            preview.blocking_issue.is_none(),
            "a plain folder is initialized as part of publishing, so nothing blocks it yet"
        );
        assert!(
            !folder.join(".git").exists(),
            "a preview must not initialize anything"
        );

        assert!(
            preview.existing_repository.is_none(),
            "a 404 from the provider means the name is free"
        );

        // An empty name must not be sent to the provider at all: this transport fails if used.
        let no_name = service
            .preview_publish_with_transport(
                &item_id,
                account_id,
                "acme",
                "   ",
                ManifestKind::Rust,
                ScriptedTransport::once(Err(ProviderError::Transient(
                    "no lookup should run for an empty name".to_string(),
                ))),
            )
            .expect("preview");
        assert_eq!(
            no_name.blocking_issue.as_deref(),
            Some("Enter a repository name.")
        );

        // A name the provider already has becomes an explicit choice, not a failed create.
        let taken = service
            .preview_publish_with_transport(
                &item_id,
                account_id,
                "acme",
                "taken",
                ManifestKind::Rust,
                ScriptedTransport::once(Ok(HttpResponse {
                    status: 200,
                    headers: HashMap::new(),
                    body: serde_json::json!({
                        "id": 6001,
                        "full_name": "acme/taken",
                        "name": "taken",
                        "private": true,
                        "archived": false,
                        "fork": false,
                        "default_branch": "main",
                        "html_url": "https://github.com/acme/taken",
                        "clone_url": "https://github.com/acme/taken.git",
                        "ssh_url": "git@github.com:acme/taken.git",
                        "parent": null
                    })
                    .to_string(),
                })),
            )
            .expect("preview");
        assert_eq!(taken.existing_repository.as_deref(), Some("acme/taken"));
        assert!(
            taken
                .blocking_issue
                .as_deref()
                .unwrap_or_default()
                .contains("already exists"),
            "an existing repository must be reported as a choice, got {:?}",
            taken.blocking_issue
        );

        service
            .initialize_plain_folder(&item_id, ManifestKind::Rust)
            .expect("initialize");
        let after_init = service
            .preview_publish_with_transport(
                &item_id,
                account_id,
                "acme",
                "my-app",
                ManifestKind::Rust,
                absent(),
            )
            .expect("preview");
        assert!(!after_init.needs_init);
        assert!(!after_init.has_commit, "git init leaves no commit behind");
        assert_eq!(
            after_init.blocking_issue.as_deref(),
            Some(
                "Commit at least one file first: publishing reuses your reviewed first commit, it does not create one."
            )
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn initialize_plain_folder_inits_git_adds_gitignore_and_reclassifies_in_place() {
        let root = temp_dir("init-happy");
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join(".env"), "SECRET=1\n").expect("write env file");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);

        let snapshot = service
            .initialize_plain_folder(&item_id, ManifestKind::Node)
            .expect("initialize succeeds");

        assert!(folder.join(".git").exists(), "git init must have run");
        let gitignore = std::fs::read_to_string(folder.join(".gitignore")).expect("gitignore");
        assert!(gitignore.contains(".env"), "template must exclude .env");

        let row = snapshot
            .rows
            .iter()
            .find(|r| r.id == item_id)
            .expect("reclassified row present under the same id");
        assert_eq!(row.kind, LocalItemKind::Checkout);
        assert_eq!(row.trust, TrustState::Trusted);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn initialize_plain_folder_preserves_an_existing_gitignore() {
        let root = temp_dir("init-preserve");
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join(".gitignore"), "custom-rule/\n").expect("existing gitignore");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);

        service
            .initialize_plain_folder(&item_id, ManifestKind::Rust)
            .expect("initialize succeeds");

        assert_eq!(
            std::fs::read_to_string(folder.join(".gitignore")).expect("gitignore"),
            "custom-rule/\n",
            "pre-existing .gitignore content must survive untouched"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn initialize_plain_folder_rejects_nesting_inside_an_existing_repo() {
        let root = temp_dir("init-nested");
        let parent = root.join("parent");
        std::fs::create_dir_all(parent.join(".git")).expect("fake parent git");
        let child = parent.join("child");
        std::fs::create_dir_all(&child).expect("create child");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &child);

        let err = service
            .initialize_plain_folder(&item_id, ManifestKind::Node)
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Denied);
        assert!(
            !child.join(".git").exists(),
            "no nested repo must be created"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn publish_repository_rejects_before_touching_the_network_when_there_is_no_commit_yet() {
        let root = temp_dir("publish-no-commit");
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);
        service
            .initialize_plain_folder(&item_id, ManifestKind::Node)
            .expect("initialize succeeds");
        // No commit made: HEAD does not resolve yet.

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let err = service
            .publish_repository(
                &item_id,
                "nonexistent-account",
                "personal",
                "repo",
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::InvalidInput);
        assert!(err.safe_message.contains("Commit at least one file"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn publish_repository_rejects_an_unconnected_provider_account() {
        let root = temp_dir("publish-no-account");
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join("a.txt"), "hi\n").expect("write file");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);
        service
            .initialize_plain_folder(&item_id, ManifestKind::Node)
            .expect("initialize succeeds");

        // Commit directly via git so this test stays independent of the review-gate flow.
        let run_git = |args: &[&str]| {
            let st = std::process::Command::new("git")
                .args(args)
                .current_dir(&folder)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success());
        };
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "first"]);

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let err = service
            .publish_repository(
                &item_id,
                "nonexistent-account",
                "personal",
                "repo",
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Missing);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// A single-use, scripted `HttpTransport` — lets a test drive `publish_repository`'s real
    /// provider-adapter response parsing (status-code mapping, visibility verification) for
    /// network scenarios a live call can't deterministically reproduce: 15.2's named "unavailable
    /// namespace," "name collision," and "timeout after successful creation."
    struct ScriptedTransport(std::sync::Mutex<Option<Result<HttpResponse, ProviderError>>>);

    impl ScriptedTransport {
        fn once(result: Result<HttpResponse, ProviderError>) -> Arc<Self> {
            Arc::new(Self(std::sync::Mutex::new(Some(result))))
        }
    }

    impl HttpTransport for ScriptedTransport {
        fn execute(&self, _request: HttpRequest) -> Result<HttpResponse, ProviderError> {
            self.0
                .lock()
                .expect("scripted transport lock")
                .take()
                .expect("transport called more than once in this test")
        }
    }

    fn committed_github_checkout_with_connected_account(
        label: &str,
    ) -> (PathBuf, LocalInventoryService, String, String) {
        let root = temp_dir(label);
        let folder = root.join("my-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join("a.txt"), "hi\n").expect("write file");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_plain_folder(&service, &root, &folder);
        service
            .initialize_plain_folder(&item_id, ManifestKind::Node)
            .expect("initialize succeeds");

        let run_git = |args: &[&str]| {
            let st = std::process::Command::new("git")
                .args(args)
                .current_dir(&folder)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success());
        };
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "first"]);

        let account_id = format!("acc-{label}");
        crate::dashboard::store_protected_token(&account_id, "fake-token-for-tests")
            .expect("store fixture token");
        {
            let catalog = service.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .execute(
                    "INSERT INTO account (id, provider, instance_key, principal_id, label, credential_ref, last_success_at, created_at, updated_at)
                     VALUES (?1, 'github', 'github.com', 'probe', 'Test Account', ?2, datetime('now'), datetime('now'), datetime('now'))",
                    rusqlite::params![account_id, format!("dpapi:{account_id}")],
                )
                .expect("insert fixture account");
        }

        (root, service, item_id, account_id)
    }

    #[test]
    fn publish_repository_surfaces_an_unavailable_namespace_without_touching_git() {
        let (root, service, item_id, account_id) =
            committed_github_checkout_with_connected_account("publish-404-namespace");
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let transport = ScriptedTransport::once(Ok(HttpResponse {
            status: 404,
            headers: HashMap::new(),
            body: String::new(),
        }));
        let err = service
            .publish_repository_with_transport(
                &item_id,
                &account_id,
                "nonexistent-org",
                "repo",
                &scheduler,
                &cancel,
                transport,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Missing);

        let remotes = std::process::Command::new("git")
            .args(["remote"])
            .current_dir(root.join("my-app"))
            .output()
            .expect("git remote");
        assert!(
            String::from_utf8_lossy(&remotes.stdout).trim().is_empty(),
            "a namespace-not-found response must not add a local remote"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn publish_repository_surfaces_a_name_collision_without_touching_git() {
        let (root, service, item_id, account_id) =
            committed_github_checkout_with_connected_account("publish-collision");
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        // GitHub's real API returns 422 for an already-taken repository name.
        let transport = ScriptedTransport::once(Ok(HttpResponse {
            status: 422,
            headers: HashMap::new(),
            body: "{\"message\":\"name already exists on this account\"}".to_string(),
        }));
        let err = service
            .publish_repository_with_transport(
                &item_id,
                &account_id,
                "personal",
                "already-taken",
                &scheduler,
                &cancel,
                transport,
            )
            .unwrap_err();
        // Not specifically mapped by the adapter (falls through to a generic transient status
        // error) — this test's purpose is proving the collision is surfaced as an error at all,
        // through real response parsing, and that nothing local was touched; it does not assert
        // a specific error code, since that's the adapter's own mapping table, not this plan's.
        assert!(!err.safe_message.is_empty());

        let remotes = std::process::Command::new("git")
            .args(["remote"])
            .current_dir(root.join("my-app"))
            .output()
            .expect("git remote");
        assert!(
            String::from_utf8_lossy(&remotes.stdout).trim().is_empty(),
            "a name-collision response must not add a local remote"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn publish_repository_surfaces_a_timeout_after_the_provider_may_have_already_created_it() {
        let (root, service, item_id, account_id) =
            committed_github_checkout_with_connected_account("publish-timeout");
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        // Models a request that timed out before this process ever saw a response — the
        // provider may have created the repository anyway; this app has no way to know that
        // from here, and must not guess or retry destructively.
        let transport = ScriptedTransport::once(Err(ProviderError::Transient(
            "request timed out".to_string(),
        )));
        let err = service
            .publish_repository_with_transport(
                &item_id,
                &account_id,
                "personal",
                "repo",
                &scheduler,
                &cancel,
                transport,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Unavailable);
        assert!(err.retryable);

        let remotes = std::process::Command::new("git")
            .args(["remote"])
            .current_dir(root.join("my-app"))
            .output()
            .expect("git remote");
        assert!(
            String::from_utf8_lossy(&remotes.stdout).trim().is_empty(),
            "an uncertain (timed-out) creation must not add a local remote automatically"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
