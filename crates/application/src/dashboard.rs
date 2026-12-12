use crate::discovery::{
    DiscoveryServiceError, detach_root, register_root_checked, scan_and_persist_root,
};
use crate::launcher::{
    DEFAULT_EXPLORER_TEMPLATE, DEFAULT_IDE_GOTO_TEMPLATE, DEFAULT_IDE_TEMPLATE,
    DEFAULT_TERMINAL_TEMPLATE, build_launcher_argv, build_launcher_goto_argv,
    resolve_launcher_program, validate_launcher_goto_template, validate_launcher_template,
};
use crate::scheduler::OperationScheduler;
use crate::writes::PushReviewFingerprint;
use crate::writes::{ReviewStore, WriteReviewFingerprint};
use spidergit_domain::{
    ActionJournalItem, AnnotationTargetKind, BranchSummary, CheckoutDetail, CheckoutRefs,
    CheckoutStatus, CommitPreview, DashboardSnapshot, DiffOutput, InventoryRow, IpcError,
    IpcErrorCode, LauncherSettings, LocalItemKind, ProjectSummary, ProviderAccountSummary,
    ProviderKind, ProviderRepoItem, RootSummary, SavedViewSummary, StashSummary, TrustState,
    WeeklyActivityReport, WorkspaceSummary,
};
use spidergit_git::operation::GitOperation;
use spidergit_git::parsers::parse_log_bytes;
use spidergit_git::runner::{
    CancelToken, RunConfig, RunError, resolve_trusted_git, run_git_operation, run_process_bounded,
};
use spidergit_git::secrets::scan_content_for_secrets;
use spidergit_git::{
    OperationClass, RegisteredTarget, ScanOptions, TargetRegistry, inspect_checkout_detail,
    inspect_checkout_status,
};
use spidergit_storage::Catalog;
use spidergit_storage::journal::ActionState;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::time::Duration;

const ACTIVE_WORKSPACE_SETTING_KEY: &str = "workspace.active_id";

fn epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn validate_branch_name(raw: &str) -> Result<&str, IpcError> {
    let trimmed = raw.trim();
    let invalid = trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.contains("..")
        || trimmed.contains('\0')
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.ends_with('/')
        || trimmed.ends_with(".lock");
    if invalid {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Invalid branch name.",
            false,
        ));
    }
    Ok(trimmed)
}

fn validate_relative_file_path(raw: &str) -> Result<&str, IpcError> {
    let trimmed = raw.trim();
    let p = Path::new(trimmed);
    let ok = !trimmed.is_empty()
        && !trimmed.starts_with('-')
        && !trimmed.contains('\0')
        && !p.is_absolute()
        && p.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !ok {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Invalid file path.",
            false,
        ));
    }
    Ok(trimmed)
}

fn parse_workspace_identity(raw: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return (None, None);
    };
    if let (Some(lt), Some(gt)) = (text.find('<'), text.rfind('>'))
        && lt < gt
    {
        let name = text[..lt].trim();
        let email = text[lt + 1..gt].trim();
        return (
            (!name.is_empty()).then(|| name.to_string()),
            (!email.is_empty()).then(|| email.to_string()),
        );
    }
    if text.contains('@') {
        (None, Some(text.to_string()))
    } else {
        (Some(text.to_string()), None)
    }
}

fn map_run_error(label: &str, err: RunError) -> IpcError {
    match err {
        RunError::Cancelled => IpcError::new(
            IpcErrorCode::Cancelled,
            format!("{label} was cancelled."),
            true,
        ),
        RunError::TimedOut => {
            IpcError::new(IpcErrorCode::Timeout, format!("{label} timed out."), true)
        }
        other => IpcError::new(
            IpcErrorCode::Unavailable,
            spidergit_domain::sanitize_safe_message(&format!("{label} failed: {other}")),
            true,
        ),
    }
}

/// Per-repository live progress emitted during multi-repo refresh/fetch/trust scans so the UI can
/// show which repositories are currently checking, checked, or failed instead of a single opaque
/// loading spinner.
#[derive(Debug, Clone)]
pub struct SyncItemProgress {
    pub item_id: String,
    pub state: &'static str,
    pub checked_at: Option<String>,
    pub completed: u32,
    pub total: u32,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedObservation {
    status: CheckoutStatus,
    #[serde(default)]
    last_commit_author: Option<String>,
    #[serde(default)]
    last_commit_subject: Option<String>,
    #[serde(default)]
    last_commit_epoch: Option<i64>,
}

pub struct LocalInventoryService {
    pub(crate) catalog: Mutex<Catalog>,
    active_workspace_id: Mutex<String>,
    generation: AtomicI64,
    /// Where the running batch has got to, so the UI can show queued/running/terminal counts
    /// while the work is happening instead of only after it finishes.
    pub(crate) batch_progress: Mutex<spidergit_domain::BatchProgress>,
}

impl LocalInventoryService {
    pub fn open(db_path: &Path) -> Result<Self, IpcError> {
        let catalog = Catalog::open(db_path).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to open local catalog database.",
                false,
            )
        })?;
        let _ = catalog.recover_abandoned_actions();
        let ws_id = ensure_default_workspace(&catalog)?;
        Ok(Self {
            catalog: Mutex::new(catalog),
            active_workspace_id: Mutex::new(ws_id),
            generation: AtomicI64::new(1),
            batch_progress: Mutex::new(spidergit_domain::BatchProgress::default()),
        })
    }

    pub fn open_in_memory() -> Result<Self, IpcError> {
        let catalog = Catalog::open_in_memory().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to open in-memory catalog.",
                false,
            )
        })?;
        let ws_id = ensure_default_workspace(&catalog)?;
        Ok(Self {
            catalog: Mutex::new(catalog),
            active_workspace_id: Mutex::new(ws_id),
            generation: AtomicI64::new(1),
            batch_progress: Mutex::new(spidergit_domain::BatchProgress::default()),
        })
    }

    pub(crate) fn next_generation(&self) -> i64 {
        self.generation.fetch_add(1, Ordering::SeqCst)
    }

    pub(crate) fn current_workspace(&self) -> String {
        self.active_workspace_id.lock().expect("ws lock").clone()
    }

    pub fn get_snapshot(&self) -> Result<DashboardSnapshot, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn create_workspace(
        &self,
        label: &str,
        identity_ref: Option<&str>,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Workspace name cannot be empty.",
                false,
            ));
        }
        let catalog = self.catalog.lock().expect("catalog lock");
        let cleaned_identity = identity_ref.map(str::trim).filter(|s| !s.is_empty());
        let new_id = catalog
            .create_workspace(trimmed, cleaned_identity)
            .map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to create workspace.", true)
            })?;
        let _ = catalog.set_setting(ACTIVE_WORKSPACE_SETTING_KEY, &new_id);
        *self.active_workspace_id.lock().expect("ws lock") = new_id.clone();
        build_snapshot(&catalog, &new_id)
    }

    pub fn switch_workspace(&self, workspace_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        let exists: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM workspace WHERE id = ?1",
                [workspace_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected workspace does not exist.",
                false,
            ));
        }
        let _ = catalog.set_setting(ACTIVE_WORKSPACE_SETTING_KEY, workspace_id);
        *self.active_workspace_id.lock().expect("ws lock") = workspace_id.to_string();
        build_snapshot(&catalog, workspace_id)
    }

    pub fn update_workspace(
        &self,
        workspace_id: &str,
        label: &str,
        identity_ref: Option<&str>,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Workspace name cannot be empty.",
                false,
            ));
        }
        let cleaned_identity = identity_ref.map(str::trim).filter(|s| !s.is_empty());
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog
            .update_workspace(workspace_id, trimmed, cleaned_identity)
            .map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to update workspace.", true)
            })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected workspace does not exist.",
                false,
            ));
        }
        let active_ws = self.current_workspace();
        build_snapshot(&catalog, &active_ws)
    }

    /// Deletes a workspace's catalog records without ever touching files on disk.
    /// Refuses to delete the last remaining workspace.
    pub fn delete_workspace(&self, workspace_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let mut catalog = self.catalog.lock().expect("catalog lock");
        let total = catalog.count_workspaces().map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to check workspaces.", true)
        })?;
        if total <= 1 {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Cannot delete the last remaining workspace.",
                false,
            ));
        }
        let affected = catalog.delete_workspace(workspace_id).map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to delete workspace.", true)
        })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected workspace does not exist.",
                false,
            ));
        }
        let mut active_ws = self.current_workspace();
        if active_ws == workspace_id {
            let fallback: String = catalog
                .connection()
                .query_row(
                    "SELECT id FROM workspace ORDER BY created_at ASC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Internal,
                        "Failed to locate fallback workspace.",
                        false,
                    )
                })?;
            let _ = catalog.set_setting(ACTIVE_WORKSPACE_SETTING_KEY, &fallback);
            *self.active_workspace_id.lock().expect("ws lock") = fallback.clone();
            active_ws = fallback;
        }
        build_snapshot(&catalog, &active_ws)
    }

    pub fn move_root_to_workspace(
        &self,
        root_id: &str,
        target_workspace_id: &str,
    ) -> Result<DashboardSnapshot, IpcError> {
        let mut catalog = self.catalog.lock().expect("catalog lock");
        let target_exists: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM workspace WHERE id = ?1",
                [target_workspace_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if target_exists == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Target workspace does not exist.",
                false,
            ));
        }
        let affected = catalog
            .move_root_to_workspace(root_id, target_workspace_id)
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to move root to target workspace.",
                    true,
                )
            })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected root does not exist.",
                false,
            ));
        }
        let active_ws = self.current_workspace();
        build_snapshot(&catalog, &active_ws)
    }

    pub fn create_project(&self, label: &str) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Project name cannot be empty.",
                false,
            ));
        }
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog.create_project(&ws_id, trimmed).map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to create project.", true)
        })?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn rename_project(
        &self,
        project_id: &str,
        new_label: &str,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = new_label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Project name cannot be empty.",
                false,
            ));
        }
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog.rename_project(project_id, trimmed).map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to rename project.", true)
        })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected project does not exist.",
                false,
            ));
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn set_project_archived(
        &self,
        project_id: &str,
        archived: bool,
    ) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog
            .set_project_archived(project_id, archived)
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to update project archive state.",
                    true,
                )
            })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected project does not exist.",
                false,
            ));
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn delete_project(&self, project_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog.delete_project(project_id).map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to delete project.", true)
        })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected project does not exist.",
                false,
            ));
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn assign_item_to_project(
        &self,
        item_id: &str,
        project_id: Option<&str>,
    ) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let mut catalog = self.catalog.lock().expect("catalog lock");
        let item_in_ws: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM local_item li
                 JOIN root r ON r.id = li.root_id
                 WHERE li.id = ?1 AND r.workspace_id = ?2 AND li.detached_at IS NULL",
                rusqlite::params![item_id, &ws_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if item_in_ws == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected item does not belong to the active workspace.",
                false,
            ));
        }
        if let Some(pid) = project_id {
            let proj_in_ws: i64 = catalog
                .connection()
                .query_row(
                    "SELECT COUNT(*) FROM project WHERE id = ?1 AND workspace_id = ?2",
                    rusqlite::params![pid, &ws_id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if proj_in_ws == 0 {
                return Err(IpcError::new(
                    IpcErrorCode::Missing,
                    "Selected project does not belong to the active workspace.",
                    false,
                ));
            }
        }
        catalog
            .assign_local_item_to_project(item_id, project_id)
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to assign item to project.",
                    true,
                )
            })?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn create_tag(&self, label: &str) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Tag name cannot be empty.",
                false,
            ));
        }
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog.create_tag(&ws_id, trimmed).map_err(|_| {
            IpcError::new(
                IpcErrorCode::InvalidInput,
                "Tag already exists or could not be created.",
                false,
            )
        })?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn delete_tag(&self, tag_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog
            .delete_tag(tag_id)
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to delete tag.", true))?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected tag does not exist.",
                false,
            ));
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn toggle_item_tag(
        &self,
        item_id: &str,
        tag_id: &str,
        assigned: bool,
    ) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog
            .set_local_item_tag(tag_id, item_id, assigned)
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to update tag.", true))?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn list_recent_actions(&self, limit: u32) -> Result<Vec<ActionJournalItem>, IpcError> {
        let capped = limit.clamp(1, 200);
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog.list_recent_actions_detailed(capped).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to read operation journal.",
                true,
            )
        })
    }

    pub fn backup_catalog(&self, dest_path: &str) -> Result<String, IpcError> {
        let trimmed = dest_path.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Backup destination path cannot be empty.",
                false,
            ));
        }
        let dest = PathBuf::from(trimmed);
        let catalog = self.catalog.lock().expect("catalog lock");
        spidergit_storage::backup::online_backup(catalog.connection(), &dest).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Failed to write SQLite catalog backup.",
                true,
            )
        })?;
        spidergit_storage::backup::verify_database_file(&dest).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Corrupt,
                "Backup was written but failed integrity verification.",
                false,
            )
        })?;
        Ok(dest.to_string_lossy().into_owned())
    }

    pub fn export_catalog_metadata(&self, dest_path: &str) -> Result<String, IpcError> {
        let trimmed = dest_path.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Export destination path cannot be empty.",
                false,
            ));
        }
        let dest = PathBuf::from(trimmed);
        let export = {
            let catalog = self.catalog.lock().expect("catalog lock");
            spidergit_storage::backup::export_metadata(&catalog).map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to export metadata.", true)
            })?
        };
        let json = serde_json::to_string_pretty(&export).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to serialize metadata export.",
                false,
            )
        })?;
        std::fs::write(&dest, json).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Failed to write metadata export file.",
                true,
            )
        })?;
        Ok(dest.to_string_lossy().into_owned())
    }

    pub fn clear_disposable_caches(&self) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let mut catalog = self.catalog.lock().expect("catalog lock");
        catalog.clear_disposable_caches().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to clear disposable caches.",
                true,
            )
        })?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn list_checkout_refs(&self, item_id: &str) -> Result<CheckoutRefs, IpcError> {
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(10),
            ..RunConfig::default()
        };
        let cancel = CancelToken::new();

        let branch_args = vec![
            "for-each-ref".to_string(),
            "--format=%(HEAD)\t%(refname:short)\t%(upstream:short)".to_string(),
            "refs/heads".to_string(),
        ];
        let branch_out = run_process_bounded(&git, &branch_args, &dir, &cfg, &cancel)
            .map_err(|e| map_run_error("List branches", e))?;
        let mut branches = Vec::new();
        for line in String::from_utf8_lossy(&branch_out.stdout).lines() {
            let mut parts = line.split('\t');
            let head = parts.next().unwrap_or_default().trim();
            let name = parts.next().unwrap_or_default().trim();
            let upstream = parts.next().unwrap_or_default().trim();
            if name.is_empty() {
                continue;
            }
            branches.push(BranchSummary {
                name: name.to_string(),
                is_current: head == "*",
                upstream: if upstream.is_empty() {
                    None
                } else {
                    Some(upstream.to_string())
                },
            });
        }

        let stash_args = vec![
            "stash".to_string(),
            "list".to_string(),
            "--format=%gd\t%gs".to_string(),
        ];
        let stash_out = run_process_bounded(&git, &stash_args, &dir, &cfg, &cancel)
            .map_err(|e| map_run_error("List stashes", e))?;
        let mut stashes = Vec::new();
        for (idx, line) in String::from_utf8_lossy(&stash_out.stdout)
            .lines()
            .enumerate()
        {
            let mut parts = line.splitn(2, '\t');
            let reference = parts.next().unwrap_or_default().trim();
            let message = parts.next().unwrap_or_default().trim();
            if reference.is_empty() {
                continue;
            }
            stashes.push(StashSummary {
                index: idx as u32,
                reference: reference.to_string(),
                message: message.to_string(),
            });
        }

        Ok(CheckoutRefs { branches, stashes })
    }

    pub fn switch_branch(
        &self,
        item_id: &str,
        branch_name: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = validate_branch_name(branch_name)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec!["switch".to_string(), "--".to_string(), trimmed.to_string()];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Switch branch", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to switch branch.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn create_branch(
        &self,
        item_id: &str,
        branch_name: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = validate_branch_name(branch_name)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec!["switch".to_string(), "-c".to_string(), trimmed.to_string()];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Create branch", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to create branch.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn create_stash(
        &self,
        item_id: &str,
        message: Option<&str>,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let mut args = vec![
            "stash".to_string(),
            "push".to_string(),
            "--include-untracked".to_string(),
        ];
        if let Some(msg) = message.map(str::trim).filter(|s| !s.is_empty()) {
            args.push("-m".to_string());
            args.push(msg.to_string());
        }
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Create stash", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to stash changes.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn apply_stash(
        &self,
        item_id: &str,
        stash_ref: &str,
        pop: bool,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = stash_ref.trim();
        let valid_ref = trimmed.starts_with("stash@{")
            && trimmed.ends_with('}')
            && trimmed[7..trimmed.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit())
            && trimmed.len() > 8;
        if !valid_ref {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Invalid stash reference.",
                false,
            ));
        }
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let subcmd = if pop { "pop" } else { "apply" };
        let args = vec!["stash".to_string(), subcmd.to_string(), trimmed.to_string()];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Apply stash", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    format!("Failed to {subcmd} stash.")
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    fn refresh_single_item(
        &self,
        item_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let registry = {
            let catalog = self.catalog.lock().expect("catalog lock");
            build_target_registry(&catalog)?
        };
        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn get_file_diff(
        &self,
        item_id: &str,
        relative_path: &str,
    ) -> Result<DiffOutput, IpcError> {
        let rel = validate_relative_file_path(relative_path)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(10),
            ..RunConfig::default()
        };
        let cancel = CancelToken::new();
        let args = vec![
            "diff".to_string(),
            "HEAD".to_string(),
            "--".to_string(),
            rel.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, &cancel)
            .map_err(|e| map_run_error("File diff", e))?;
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        if text.trim().is_empty() {
            // Try index-less diff (for unborn HEAD) or read untracked file content directly.
            let fallback = run_process_bounded(
                &git,
                &["diff".to_string(), "--".to_string(), rel.to_string()],
                &dir,
                &cfg,
                &cancel,
            )
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
            if !fallback.trim().is_empty() {
                text = fallback;
            } else if let Ok(bytes) = std::fs::read(dir.join(rel)) {
                let preview = String::from_utf8_lossy(&bytes);
                text = format!(
                    "--- /dev/null\n+++ b/{rel}\n{}",
                    preview
                        .lines()
                        .take(400)
                        .map(|l| format!("+{l}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
            }
        }
        const MAX_BYTES: usize = 64 * 1024;
        if text.len() > MAX_BYTES {
            let truncated_text: String = text.chars().take(MAX_BYTES).collect();
            return Ok(DiffOutput {
                text: truncated_text,
                truncated: true,
            });
        }
        Ok(DiffOutput {
            text,
            truncated: false,
        })
    }

    pub fn discard_file_changes(
        &self,
        item_id: &str,
        relative_path: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let rel = validate_relative_file_path(relative_path)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec![
            "restore".to_string(),
            "--staged".to_string(),
            "--worktree".to_string(),
            "--".to_string(),
            rel.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Discard changes", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Could not discard changes (untracked files are never deleted automatically)."
                        .to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn get_commit_diff(&self, item_id: &str, oid: &str) -> Result<DiffOutput, IpcError> {
        let trimmed = oid.trim();
        let valid_oid =
            (7..=64).contains(&trimmed.len()) && trimmed.chars().all(|c| c.is_ascii_hexdigit());
        if !valid_oid {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Invalid commit hash.",
                false,
            ));
        }
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(10),
            ..RunConfig::default()
        };
        let cancel = CancelToken::new();
        let args = vec![
            "show".to_string(),
            "--stat".to_string(),
            "--patch".to_string(),
            trimmed.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, &cancel)
            .map_err(|e| map_run_error("Commit diff", e))?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        const MAX_BYTES: usize = 128 * 1024;
        if text.len() > MAX_BYTES {
            return Ok(DiffOutput {
                text: text.chars().take(MAX_BYTES).collect(),
                truncated: true,
            });
        }
        Ok(DiffOutput {
            text,
            truncated: false,
        })
    }

    pub fn delete_branch(
        &self,
        item_id: &str,
        branch_name: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = validate_branch_name(branch_name)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        // Safe `-d` (merged-only) delete — never force-deletes unmerged work.
        let args = vec![
            "branch".to_string(),
            "-d".to_string(),
            "--".to_string(),
            trimmed.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Delete branch", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to delete branch (it may have unmerged commits).".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn drop_stash(
        &self,
        item_id: &str,
        stash_ref: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = stash_ref.trim();
        let valid_ref = trimmed.starts_with("stash@{")
            && trimmed.ends_with('}')
            && trimmed[7..trimmed.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit())
            && trimmed.len() > 8;
        if !valid_ref {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Invalid stash reference.",
                false,
            ));
        }
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec!["stash".to_string(), "drop".to_string(), trimmed.to_string()];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Drop stash", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to drop stash.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn add_remote(
        &self,
        item_id: &str,
        name: &str,
        url: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let remote_name = validate_branch_name(name)?;
        let remote_url = url.trim();
        let valid_url = remote_url.starts_with("https://")
            || remote_url.starts_with("ssh://")
            || remote_url.starts_with("git@");
        if !valid_url || remote_url.contains('\0') || remote_url.chars().any(char::is_whitespace) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Remote URL must be a valid HTTPS or SSH Git URL.",
                false,
            ));
        }
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec![
            "remote".to_string(),
            "add".to_string(),
            remote_name.to_string(),
            remote_url.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Add remote", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to add remote.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn remove_remote(
        &self,
        item_id: &str,
        name: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let remote_name = validate_branch_name(name)?;
        let dir = self.checkout_dir_for(item_id)?;
        let git = resolve_trusted_git(&dir, None).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "Git executable was not found on PATH.",
                false,
            )
        })?;
        let cfg = RunConfig {
            timeout: OperationClass::LocalMutation.default_timeout(),
            ..RunConfig::default()
        };
        let args = vec![
            "remote".to_string(),
            "remove".to_string(),
            remote_name.to_string(),
        ];
        let out = run_process_bounded(&git, &args, &dir, &cfg, cancel)
            .map_err(|e| map_run_error("Remove remote", e))?;
        if out.exit_code != Some(0) {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                if msg.is_empty() {
                    "Failed to remove remote.".to_string()
                } else {
                    spidergit_domain::sanitize_safe_message(&msg)
                },
                false,
            ));
        }
        self.refresh_single_item(item_id, scheduler, cancel)
    }

    pub fn create_saved_view(
        &self,
        label: &str,
        filter_json: &str,
        sort_json: &str,
    ) -> Result<DashboardSnapshot, IpcError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "View name cannot be empty.",
                false,
            ));
        }
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog
            .save_view(&ws_id, trimmed, filter_json, sort_json)
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to save view.", true))?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn delete_saved_view(&self, view_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let affected = catalog.delete_saved_view(view_id).map_err(|_| {
            IpcError::new(IpcErrorCode::Internal, "Failed to delete saved view.", true)
        })?;
        if affected == 0 {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Selected saved view does not exist.",
                false,
            ));
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn verify_catalog_backup(&self, backup_path: &str) -> Result<String, IpcError> {
        let path = PathBuf::from(backup_path.trim());
        let version = spidergit_storage::backup::verify_database_file(&path).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Corrupt,
                "Selected file is not a valid Rhiza SQLite backup.",
                false,
            )
        })?;
        Ok(format!(
            "Verified backup (schema v{version}): {}",
            path.to_string_lossy()
        ))
    }

    pub fn import_catalog_metadata_preview(&self, export_path: &str) -> Result<String, IpcError> {
        let raw = std::fs::read_to_string(export_path.trim()).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Missing,
                "Could not read metadata export file.",
                false,
            )
        })?;
        let export: spidergit_storage::backup::MetadataExport = serde_json::from_str(&raw)
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::InvalidInput,
                    "File is not a valid Rhiza metadata JSON export.",
                    false,
                )
            })?;
        let catalog = self.catalog.lock().expect("catalog lock");
        let preview = spidergit_storage::backup::preview_metadata_import(&catalog, &export)
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to preview metadata import.",
                    true,
                )
            })?;
        Ok(format!(
            "Preview: {} tag(s) to create, {} annotation(s) to create, {} conflict(s).",
            preview.new_tags,
            preview.new_annotations,
            preview.conflicts.len()
        ))
    }

    pub fn rescan_workspace_roots(&self) -> Result<DashboardSnapshot, IpcError> {
        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        let generation = self.next_generation();
        let roots_to_scan: Vec<(String, String, i64)> = catalog
            .connection()
            .prepare(
                "SELECT id, display_path, depth FROM root WHERE workspace_id = ?1 AND enabled = 1",
            )
            .and_then(|mut stmt| {
                let mapped = stmt.query_map([&ws_id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })?;
                mapped.collect::<Result<Vec<_>, _>>()
            })
            .unwrap_or_default();
        for (root_id, display_path, depth) in roots_to_scan {
            let root_path = PathBuf::from(&display_path);
            if root_path.is_dir() {
                let options = ScanOptions {
                    max_depth: depth.max(0) as u32,
                    ..ScanOptions::default()
                };
                let _ = scan_and_persist_root(&catalog, &root_id, &root_path, &options, generation);
            }
        }
        build_snapshot(&catalog, &ws_id)
    }

    pub fn list_provider_account_repos(
        &self,
        account_id: &str,
    ) -> Result<Vec<ProviderRepoItem>, IpcError> {
        let (provider, instance_key, local_origins) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let conn = catalog.connection();
            let (provider, instance_key): (String, String) = conn
                .query_row(
                    "SELECT provider, instance_key FROM account WHERE id = ?1",
                    [account_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "This provider account is not connected.",
                        false,
                    )
                })?;
            let ws_id = self.current_workspace();
            let mut stmt = conn
                .prepare(
                    "SELECT li.display_path FROM local_item li
                     JOIN root r ON r.id = li.root_id
                     WHERE r.workspace_id = ?1 AND r.enabled = 1 AND li.detached_at IS NULL AND li.kind = 'checkout'",
                )
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to query local checkouts.", true)
                })?;
            let origins: Vec<String> = stmt
                .query_map([&ws_id], |row| row.get::<_, String>(0))
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Internal,
                        "Failed to read local checkouts.",
                        true,
                    )
                })?
                .flatten()
                .filter_map(|p| crate::clone::origin_url(Path::new(&p)))
                .collect();
            (provider, instance_key, origins)
        };
        let token = load_protected_token(account_id)?;
        let records = crate::provider_identity::list_account_repositories(
            parse_provider(&provider),
            &instance_key,
            &token,
        )?;
        Ok(records
            .into_iter()
            .map(|r| {
                let clone_url = if !r.https_clone_url.is_empty() {
                    r.https_clone_url.clone()
                } else {
                    r.ssh_clone_url.clone()
                };
                let web_url = (!r.web_url.is_empty()).then_some(r.web_url);
                let name = if !r.display_name.is_empty() {
                    r.display_name
                } else {
                    r.full_path
                        .rsplit('/')
                        .next()
                        .unwrap_or(&r.full_path)
                        .to_string()
                };
                let cloned_locally = !clone_url.is_empty()
                    && local_origins
                        .iter()
                        .any(|o| crate::clone::same_remote(o, &clone_url));
                ProviderRepoItem {
                    external_id: r.external_id,
                    full_name: r.full_path,
                    name,
                    clone_url,
                    web_url,
                    visibility: r.visibility,
                    archived: r.archived,
                    default_branch: r.default_branch,
                    cloned_locally,
                }
            })
            .collect())
    }

    pub fn connect_provider_account(
        &self,
        provider: &str,
        instance_url: &str,
        label: &str,
        token: &str,
    ) -> Result<DashboardSnapshot, IpcError> {
        let kind = match provider.to_ascii_lowercase().as_str() {
            "github" => ProviderKind::Github,
            "gitlab" => ProviderKind::Gitlab,
            _ => {
                return Err(IpcError::new(
                    IpcErrorCode::InvalidInput,
                    "Provider must be 'github' or 'gitlab'.",
                    false,
                ));
            }
        };
        let url_trimmed = instance_url.trim().trim_end_matches('/');
        if !url_trimmed.starts_with("https://") || url_trimmed.contains('@') {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Provider URL must use HTTPS without embedded credentials.",
                false,
            ));
        }
        let token_trimmed = token.trim();
        if token_trimmed.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Personal Access Token is required to authenticate your account.",
                false,
            ));
        }
        if token_trimmed.contains('\n') || token_trimmed.contains('\r') {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Token contains invalid newline characters.",
                false,
            ));
        }

        // Verify token live against the provider API over the real HTTPS transport.
        let verified = verify_provider_token(kind, url_trimmed, token_trimmed)?;

        let instance_key = url_trimmed
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .to_ascii_lowercase();
        let display_label = if label.trim().is_empty() {
            format!("@{}", verified.display_name)
        } else {
            format!("{} (@{})", label.trim(), verified.display_name)
        };

        let id = format!(
            "acc-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );

        // Persist token encrypted per-user (never written to SQLite)
        store_protected_token(&id, token_trimmed)?;

        let catalog = self.catalog.lock().expect("catalog lock");
        catalog
            .connection()
            .execute(
                "INSERT INTO account (id, provider, instance_key, principal_id, label, credential_ref, last_success_at, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), datetime('now'), datetime('now'))",
                rusqlite::params![
                    id,
                    kind.as_str(),
                    instance_key,
                    verified.principal_id,
                    display_label,
                    format!("dpapi:{id}")
                ],
            )
            .map_err(|_| {
                let _ = delete_protected_token(&id);
                IpcError::new(
                    IpcErrorCode::InvalidInput,
                    "This provider account is already connected.",
                    false,
                )
            })?;
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn disconnect_provider_account(
        &self,
        account_id: &str,
    ) -> Result<DashboardSnapshot, IpcError> {
        let _ = delete_protected_token(account_id);
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog
            .connection()
            .execute("DELETE FROM account WHERE id = ?1", [account_id])
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to disconnect account.",
                    true,
                )
            })?;
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    /// The identity a connected account row shows: handle, display name and avatar. The token is
    /// read from the protected store and never leaves this call.
    pub fn provider_account_identity(
        &self,
        account_id: &str,
    ) -> Result<spidergit_domain::ProviderAccountIdentity, IpcError> {
        let (provider, instance_key) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let conn = catalog.connection();
            let mut stmt = conn
                .prepare("SELECT provider, instance_key FROM account WHERE id = ?1")
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to read the account.", true)
                })?;
            stmt.query_row([account_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Missing,
                    "This account is not connected.",
                    false,
                )
            })?
        };
        let token = load_protected_token(account_id)?;
        crate::provider_identity::account_identity(parse_provider(&provider), &instance_key, &token)
    }

    pub fn save_item_annotation(
        &self,
        item_id: &str,
        note: &str,
        pinned: bool,
    ) -> Result<DashboardSnapshot, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        catalog
            .set_annotation(AnnotationTargetKind::LocalItem, item_id, note, pinned)
            .map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to save note or pin.", true)
            })?;
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn register_and_scan_root(
        &self,
        path_str: &str,
        depth: u32,
    ) -> Result<DashboardSnapshot, IpcError> {
        let path = PathBuf::from(path_str.trim());
        if !path.is_dir() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Selected folder does not exist or is not a directory.",
                false,
            ));
        }

        let catalog = self.catalog.lock().expect("catalog lock");
        let ws_id = self.current_workspace();
        let root_id = register_root_checked(&catalog, &ws_id, &path, i64::from(depth)).map_err(
            |e| match e {
                DiscoveryServiceError::OverlappingRoot(owner_ws) => IpcError::new(
                    IpcErrorCode::InvalidInput,
                    format!(
                        "This folder overlaps a root already registered in workspace \"{owner_ws}\". Switch to that workspace or move the root in Workspaces."
                    ),
                    false,
                ),
                DiscoveryServiceError::ScanFailed(msg) => {
                    IpcError::new(IpcErrorCode::Unavailable, msg, true)
                }
                DiscoveryServiceError::Storage(_) => IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to persist root registration.",
                    true,
                ),
            },
        )?;

        let generation = self.next_generation();
        let options = ScanOptions {
            max_depth: depth,
            ..ScanOptions::default()
        };
        scan_and_persist_root(&catalog, &root_id, &path, &options, generation).map_err(
            |e| match e {
                DiscoveryServiceError::ScanFailed(msg) => {
                    IpcError::new(IpcErrorCode::Unavailable, msg, true)
                }
                _ => IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to scan the registered root folder.",
                    true,
                ),
            },
        )?;
        build_snapshot(&catalog, &ws_id)
    }

    pub fn detach_root(&self, root_id: &str) -> Result<DashboardSnapshot, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        detach_root(&catalog, root_id).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Failed to detach root from catalog.",
                true,
            )
        })?;
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn trust_item_and_scan(
        &self,
        item_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let registry = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .execute(
                    "UPDATE local_item SET trust = 'trusted', updated_at = datetime('now') WHERE id = ?1",
                    [item_id],
                )
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to trust checkout.", true)
                })?;
            build_target_registry(&catalog)?
        };

        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn trust_root_and_scan(
        &self,
        root_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        self.trust_root_and_scan_observed(root_id, scheduler, cancel, |_| {})
    }

    pub fn trust_root_and_scan_observed<F>(
        &self,
        root_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<DashboardSnapshot, IpcError>
    where
        F: Fn(SyncItemProgress) + Sync,
    {
        let (registry, item_ids, generation) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let generation = self.next_generation();
            if let Ok((display_path, depth)) =
                catalog.connection().query_row::<(String, i64), _, _>(
                    "SELECT display_path, depth FROM root WHERE id = ?1 AND enabled = 1",
                    [root_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
            {
                let root_path = PathBuf::from(&display_path);
                if root_path.is_dir() {
                    let options = ScanOptions {
                        max_depth: depth.max(0) as u32,
                        ..ScanOptions::default()
                    };
                    let _ =
                        scan_and_persist_root(&catalog, root_id, &root_path, &options, generation);
                }
            }
            catalog
                .connection()
                .execute(
                    "UPDATE local_item SET trust = 'trusted', updated_at = datetime('now')
                     WHERE root_id = ?1 AND kind = 'checkout' AND detached_at IS NULL",
                    [root_id],
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Internal,
                        "Failed to trust checkouts in root.",
                        true,
                    )
                })?;
            let registry = build_target_registry(&catalog)?;
            let item_ids = list_trusted_checkout_ids(&catalog, Some(root_id), None)?;
            (registry, item_ids, generation)
        };

        let total = item_ids.len() as u32;
        let done = AtomicU32::new(0);
        let on_progress_ref = &on_progress;
        let done_ref = &done;

        std::thread::scope(|scope| {
            for id in item_ids {
                let registry_ref = &registry;
                scope.spawn(move || {
                    on_progress_ref(SyncItemProgress {
                        item_id: id.clone(),
                        state: "checking",
                        checked_at: None,
                        completed: done_ref.load(Ordering::Relaxed),
                        total,
                    });
                    let outcome = compute_refresh_outcome(scheduler, registry_ref, &id, cancel);
                    let state = match &outcome {
                        Some(RefreshOutcome::Success { .. }) => "done",
                        Some(RefreshOutcome::Error { .. }) => "error",
                        None => "done",
                    };
                    let mut catalog = self.catalog.lock().expect("catalog lock");
                    persist_refresh_outcome(&mut catalog, &id, generation, outcome);
                    drop(catalog);
                    let completed = done_ref.fetch_add(1, Ordering::SeqCst) + 1;
                    on_progress_ref(SyncItemProgress {
                        item_id: id,
                        state,
                        checked_at: Some(format!("epoch:{}", epoch_secs())),
                        completed,
                        total,
                    });
                });
            }
        });

        let catalog = self.catalog.lock().expect("catalog lock");
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn refresh_all(
        &self,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        self.refresh_all_observed(scheduler, cancel, |_| {})
    }

    pub fn refresh_all_observed<F>(
        &self,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<DashboardSnapshot, IpcError>
    where
        F: Fn(SyncItemProgress) + Sync,
    {
        let ws_id = self.current_workspace();
        let (registry, item_ids, generation) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let registry = build_target_registry(&catalog)?;
            let item_ids = list_trusted_checkout_ids(&catalog, None, Some(&ws_id))?;
            (registry, item_ids, self.next_generation())
        };

        let total = item_ids.len() as u32;
        let done = AtomicU32::new(0);
        let on_progress_ref = &on_progress;
        let done_ref = &done;

        std::thread::scope(|scope| {
            for id in item_ids {
                let registry_ref = &registry;
                scope.spawn(move || {
                    on_progress_ref(SyncItemProgress {
                        item_id: id.clone(),
                        state: "checking",
                        checked_at: None,
                        completed: done_ref.load(Ordering::Relaxed),
                        total,
                    });
                    let outcome = compute_refresh_outcome(scheduler, registry_ref, &id, cancel);
                    let state = match &outcome {
                        Some(RefreshOutcome::Success { .. }) => "done",
                        Some(RefreshOutcome::Error { .. }) => "error",
                        None => "done",
                    };
                    let mut catalog = self.catalog.lock().expect("catalog lock");
                    persist_refresh_outcome(&mut catalog, &id, generation, outcome);
                    drop(catalog);
                    let completed = done_ref.fetch_add(1, Ordering::SeqCst) + 1;
                    on_progress_ref(SyncItemProgress {
                        item_id: id,
                        state,
                        checked_at: Some(format!("epoch:{}", epoch_secs())),
                        completed,
                        total,
                    });
                });
            }
        });

        let catalog = self.catalog.lock().expect("catalog lock");
        build_snapshot(&catalog, &ws_id)
    }

    pub fn fetch_item(
        &self,
        item_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let (registry, action_id) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let registry = build_target_registry(&catalog)?;
            let action_id = catalog
                .journal_queue_action(None, "user", "fetch", item_id, "direct", r#"["origin"]"#)
                .ok();
            (registry, action_id)
        };
        let cfg = RunConfig {
            timeout: OperationClass::Fetch.default_timeout(),
            ..RunConfig::default()
        };
        let lock_key = scheduler_lock_key(&registry, item_id);
        let res = scheduler.run_action(OperationClass::Fetch, &lock_key, cancel, |c| {
            run_git_operation(
                &registry,
                item_id,
                &GitOperation::FetchRemote {
                    remote: "origin".to_string(),
                },
                &cfg,
                c,
            )
        });

        if let Some(ref aid) = action_id {
            let catalog = self.catalog.lock().expect("catalog lock");
            match &res {
                Ok(out) if out.exit_code == Some(0) => {
                    let _ = catalog.journal_transition(
                        aid,
                        ActionState::Succeeded,
                        None,
                        Some(0),
                        None,
                    );
                }
                Ok(out) => {
                    let _ = catalog.journal_transition(
                        aid,
                        ActionState::Failed,
                        Some("fetch_failed"),
                        out.exit_code,
                        Some(&String::from_utf8_lossy(&out.stderr)),
                    );
                }
                Err(e) => {
                    let _ = catalog.journal_transition(
                        aid,
                        ActionState::Failed,
                        Some("fetch_error"),
                        None,
                        Some(&e.to_string()),
                    );
                }
            }
        }
        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        res.map_err(|e| e.to_ipc_error())?;
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn fetch_all(
        &self,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        self.fetch_all_observed(scheduler, cancel, |_| {})
    }

    pub fn fetch_all_observed<F>(
        &self,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
        on_progress: F,
    ) -> Result<DashboardSnapshot, IpcError>
    where
        F: Fn(SyncItemProgress) + Sync,
    {
        let ws_id = self.current_workspace();
        let (registry, item_ids, generation) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let registry = build_target_registry(&catalog)?;
            let item_ids = list_trusted_checkout_ids(&catalog, None, Some(&ws_id))?;
            (registry, item_ids, self.next_generation())
        };
        let cfg = RunConfig {
            timeout: OperationClass::Fetch.default_timeout(),
            ..RunConfig::default()
        };

        let total = item_ids.len() as u32;
        let done = AtomicU32::new(0);
        let on_progress_ref = &on_progress;
        let done_ref = &done;

        std::thread::scope(|scope| {
            for id in item_ids {
                let registry_ref = &registry;
                let cfg_ref = &cfg;
                scope.spawn(move || {
                    on_progress_ref(SyncItemProgress {
                        item_id: id.clone(),
                        state: "checking",
                        checked_at: None,
                        completed: done_ref.load(Ordering::Relaxed),
                        total,
                    });
                    let lock_key = scheduler_lock_key(registry_ref, &id);
                    let _ = scheduler.run_action(OperationClass::Fetch, &lock_key, cancel, |c| {
                        run_git_operation(
                            registry_ref,
                            &id,
                            &GitOperation::FetchRemote {
                                remote: "origin".to_string(),
                            },
                            cfg_ref,
                            c,
                        )
                    });
                    let outcome = compute_refresh_outcome(scheduler, registry_ref, &id, cancel);
                    let state = match &outcome {
                        Some(RefreshOutcome::Success { .. }) => "done",
                        Some(RefreshOutcome::Error { .. }) => "error",
                        None => "done",
                    };
                    let mut catalog = self.catalog.lock().expect("catalog lock");
                    persist_refresh_outcome(&mut catalog, &id, generation, outcome);
                    drop(catalog);
                    let completed = done_ref.fetch_add(1, Ordering::SeqCst) + 1;
                    on_progress_ref(SyncItemProgress {
                        item_id: id,
                        state,
                        checked_at: Some(format!("epoch:{}", epoch_secs())),
                        completed,
                        total,
                    });
                });
            }
        });

        let catalog = self.catalog.lock().expect("catalog lock");
        build_snapshot(&catalog, &ws_id)
    }

    /// Stages explicit literal paths, runs secret review, and commits with the provided message.
    /// Reviews a proposed commit before any mutation: rejects already-staged content outside
    /// the selection and selected files with both staged and unstaged changes (whole-file
    /// staging would silently clobber the unstaged part), then issues a short-lived,
    /// single-use review bound to the current HEAD, index tree, and message. `confirm_commit`
    /// must be called with the returned `review_id` before anything actually changes on disk.
    pub fn preview_commit(
        &self,
        item_id: &str,
        paths: &[String],
        message: &str,
        review_store: &ReviewStore,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<CommitPreview, IpcError> {
        let msg = message.trim();
        if msg.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Commit message cannot be empty.",
                false,
            ));
        }
        if paths.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Select at least one changed file to commit.",
                false,
            ));
        }

        let registry = {
            let catalog = self.catalog.lock().expect("catalog lock");
            build_target_registry(&catalog)?
        };
        let checkout_dir = registry
            .verify_for_execution(item_id)
            .map_err(|e| IpcError::new(IpcErrorCode::Denied, e.to_string(), false))?;

        let status = scheduler
            .run_read(item_id, "status", cancel, |c| {
                inspect_checkout_status(&registry, item_id, c)
            })
            .map_err(|e| e.to_ipc_error())?
            .ok_or_else(|| {
                IpcError::new(
                    IpcErrorCode::Unavailable,
                    "An equivalent status read was already in flight; try again.",
                    true,
                )
            })?;

        let selected: HashSet<&str> = paths.iter().map(String::as_str).collect();
        let unrelated_staged: Vec<&str> = status
            .entries
            .iter()
            .filter(|e| e.staged.is_some() && !selected.contains(e.path.as_str()))
            .map(|e| e.path.as_str())
            .collect();
        if !unrelated_staged.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                format!(
                    "{} already-staged file(s) are outside this selection ({}); review or unstage them before committing.",
                    unrelated_staged.len(),
                    unrelated_staged.join(", ")
                ),
                false,
            ));
        }
        let partially_staged: Vec<&str> = status
            .entries
            .iter()
            .filter(|e| {
                selected.contains(e.path.as_str()) && e.staged.is_some() && e.unstaged.is_some()
            })
            .map(|e| e.path.as_str())
            .collect();
        if !partially_staged.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                format!(
                    "{} selected file(s) have both staged and unstaged changes ({}); whole-file staging would silently drop the unstaged part. Stage the whole file yourself first, or split the selection.",
                    partially_staged.len(),
                    partially_staged.join(", ")
                ),
                false,
            ));
        }

        let git_bin = resolve_trusted_git(&checkout_dir, None).map_err(|e| e.to_ipc_error())?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(30),
            ..RunConfig::default()
        };
        let fingerprint = compute_write_fingerprint(
            &git_bin,
            &checkout_dir,
            "commit",
            item_id,
            msg,
            paths,
            &cfg,
            cancel,
        )?;

        let review_id = format!(
            "review-{item_id}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        // Computed from the same working tree and index the fingerprint just bound, before the
        // review is issued: a review that can be confirmed can never be showing a different diff.
        let (diff, diff_truncated) = build_commit_preview_diff(
            &git_bin,
            &checkout_dir,
            paths,
            &status.entries,
            &cfg,
            cancel,
        )?;

        review_store.issue(review_id.clone(), fingerprint, Duration::from_secs(300));

        let ws_identity_ref: Option<String> = {
            let ws_id = self.current_workspace();
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT identity_ref FROM workspace WHERE id = ?1",
                    [&ws_id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .ok()
                .flatten()
        };
        let (ws_name, ws_email) = parse_workspace_identity(ws_identity_ref.as_deref());
        let (author_label, identity_warning) = match (ws_name, ws_email) {
            (Some(n), Some(e)) => (Some(format!("{n} <{e}>")), None),
            (None, Some(e)) => (Some(e), None),
            (Some(n), None) => (Some(n), None),
            (None, None) => (
                None,
                Some("No workspace author identity set — falling back to Git config.".to_string()),
            ),
        };

        Ok(CommitPreview {
            review_id,
            staged_paths: paths.to_vec(),
            diff,
            diff_truncated,
            author_label,
            identity_warning,
        })
    }

    /// Stages and commits exactly the files reviewed by a prior `preview_commit`, consuming its
    /// single-use review: any change to HEAD, the index, or the message since the preview fails
    /// with `StaleReview` rather than silently committing something different from what was
    /// reviewed.
    #[allow(clippy::too_many_arguments)]
    pub fn confirm_commit(
        &self,
        item_id: &str,
        review_id: &str,
        paths: &[String],
        message: &str,
        review_store: &ReviewStore,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        let msg = message.trim();
        if msg.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Commit message cannot be empty.",
                false,
            ));
        }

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

        let current_fingerprint = compute_write_fingerprint(
            &git_bin,
            &checkout_dir,
            "commit",
            item_id,
            msg,
            paths,
            &cfg,
            cancel,
        )?;
        review_store.consume_and_verify(review_id, &current_fingerprint)?;

        // Secret review on selected files before staging/committing. A path that cannot be read
        // as a regular file (deleted, a directory, permission-denied, too large) is denied rather
        // than silently treated as empty content: an unreadable path is not a verified-safe path.
        for rel in paths {
            let full = checkout_dir.join(rel);
            let bytes = read_capped_text_bytes(&full, SECRET_SCAN_MAX_BYTES).map_err(|_| {
                IpcError::new(
                    IpcErrorCode::Denied,
                    format!(
                        "Commit blocked: '{rel}' could not be verified by secret review (unreadable, not a regular file, or too large)."
                    ),
                    false,
                )
            })?;
            let findings = scan_content_for_secrets(rel, &bytes);
            if let Some(hit) = findings.first() {
                return Err(IpcError::new(
                    IpcErrorCode::Denied,
                    format!(
                        "Commit blocked by secret review ({} in {}). Remove secret or add to .gitignore.",
                        hit.rule, hit.path
                    ),
                    false,
                ));
            }
        }

        let lock_key = scheduler_lock_key(&registry, item_id);
        let expected_parent = current_fingerprint.head_oid.clone();

        let outcome = scheduler
            .run_action(
                OperationClass::LocalMutation,
                &lock_key,
                cancel,
                |c| -> Result<StageCommitResult, RunError> {
                    if !paths.is_empty() {
                        let mut add_args = vec!["add".to_string(), "--".to_string()];
                        add_args.extend(paths.iter().cloned());
                        let add_out =
                            run_process_bounded(&git_bin, &add_args, &checkout_dir, &cfg, c)?;
                        if add_out.exit_code != Some(0) {
                            return Ok(StageCommitResult::AddFailed);
                        }
                    }

                    // Scan the blobs that actually got staged, not just the working-tree bytes
                    // read moments earlier in `confirm_commit` — closes a TOCTOU window where a
                    // file changes on disk between that read and this `git add`.
                    for rel in paths {
                        let show_out = run_process_bounded(
                            &git_bin,
                            &["show".to_string(), format!(":{rel}")],
                            &checkout_dir,
                            &cfg,
                            c,
                        )?;
                        if show_out.exit_code == Some(0)
                            && let Some(hit) =
                                scan_content_for_secrets(rel, &show_out.stdout).into_iter().next()
                        {
                            return Ok(StageCommitResult::SecretInStagedBlob(
                                rel.clone(),
                                hit.rule.to_string(),
                            ));
                        }
                    }

                    let staged_tree_out =
                        run_process_bounded(&git_bin, &["write-tree".to_string()], &checkout_dir, &cfg, c)?;
                    let staged_tree = String::from_utf8_lossy(&staged_tree_out.stdout)
                        .trim()
                        .to_string();

                    let ws_identity_ref: Option<String> = {
                        let ws_id = self.current_workspace();
                        let catalog = self.catalog.lock().expect("catalog lock");
                        catalog
                            .connection()
                            .query_row(
                                "SELECT identity_ref FROM workspace WHERE id = ?1",
                                [&ws_id],
                                |row| row.get::<_, Option<String>>(0),
                            )
                            .ok()
                            .flatten()
                    };
                    let (ws_name, ws_email) = parse_workspace_identity(ws_identity_ref.as_deref());
                    let mut commit_args = Vec::new();
                    if let Some(name) = ws_name {
                        commit_args.push("-c".to_string());
                        commit_args.push(format!("user.name={name}"));
                    }
                    if let Some(email) = ws_email {
                        commit_args.push("-c".to_string());
                        commit_args.push(format!("user.email={email}"));
                    }
                    commit_args.push("commit".to_string());
                    commit_args.push("-m".to_string());
                    commit_args.push(msg.to_string());
                    let commit_out =
                        run_process_bounded(&git_bin, &commit_args, &checkout_dir, &cfg, c)?;
                    if commit_out.exit_code != Some(0) {
                        return Ok(StageCommitResult::CommitFailed);
                    }

                    // Verify the resulting tree and parent match what was actually staged and
                    // what HEAD was right before this commit — catches a hook or a concurrent
                    // process (e.g. a terminal the user also has open) mutating the index or
                    // advancing HEAD out from under this commit, neither of which this app's own
                    // scheduler lock can prevent on its own.
                    let new_tree_out = run_process_bounded(
                        &git_bin,
                        &["rev-parse".to_string(), "HEAD^{tree}".to_string()],
                        &checkout_dir,
                        &cfg,
                        c,
                    )?;
                    let new_tree = String::from_utf8_lossy(&new_tree_out.stdout)
                        .trim()
                        .to_string();
                    if new_tree != staged_tree {
                        return Ok(StageCommitResult::VerificationFailed(format!(
                            "resulting tree {new_tree} did not match the staged tree {staged_tree}"
                        )));
                    }
                    let parent_out = run_process_bounded(
                        &git_bin,
                        &[
                            "rev-parse".to_string(),
                            "--verify".to_string(),
                            "-q".to_string(),
                            "HEAD^".to_string(),
                        ],
                        &checkout_dir,
                        &cfg,
                        c,
                    )?;
                    let parent_ok = if expected_parent == "unborn" {
                        parent_out.exit_code != Some(0)
                    } else {
                        parent_out.exit_code == Some(0)
                            && String::from_utf8_lossy(&parent_out.stdout).trim() == expected_parent
                    };
                    if !parent_ok {
                        return Ok(StageCommitResult::VerificationFailed(format!(
                            "resulting commit's parent did not match the HEAD ({expected_parent}) recorded just before this commit"
                        )));
                    }

                    Ok(StageCommitResult::Succeeded)
                },
            )
            .map_err(|e| e.to_ipc_error())?;

        match outcome {
            StageCommitResult::AddFailed => {
                return Err(IpcError::new(
                    IpcErrorCode::Internal,
                    "Failed to stage selected files.",
                    false,
                ));
            }
            StageCommitResult::SecretInStagedBlob(path, rule) => {
                return Err(IpcError::new(
                    IpcErrorCode::Denied,
                    format!(
                        "Commit blocked by secret review ({rule} in {path}). Remove secret or add to .gitignore."
                    ),
                    false,
                ));
            }
            StageCommitResult::CommitFailed => {
                return Err(IpcError::new(
                    IpcErrorCode::InvalidInput,
                    "Git commit did not succeed (ensure staged changes exist and Git user.name/email are set).",
                    false,
                ));
            }
            StageCommitResult::VerificationFailed(reason) => {
                return Err(IpcError::new(
                    IpcErrorCode::Internal,
                    format!(
                        "Commit succeeded on disk but post-commit verification failed ({reason}). Nothing was reset automatically — inspect the checkout before continuing."
                    ),
                    true,
                ));
            }
            StageCommitResult::Succeeded => {}
        }

        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    pub fn pull_fast_forward(
        &self,
        item_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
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
            timeout: Duration::from_secs(60),
            ..RunConfig::default()
        };
        let lock_key = scheduler_lock_key(&registry, item_id);
        let out = scheduler
            .run_action(OperationClass::Fetch, &lock_key, cancel, |c| {
                run_process_bounded(
                    &git_bin,
                    &["pull".to_string(), "--ff-only".to_string()],
                    &checkout_dir,
                    &cfg,
                    c,
                )
            })
            .map_err(|e| e.to_ipc_error())?;
        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        if out.exit_code != Some(0) {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Fast-forward pull blocked (diverged history, dirty worktree, or missing upstream).",
                false,
            ));
        }
        let ws_id = self.current_workspace();
        build_snapshot(&catalog, &ws_id)
    }

    /// Plan 14.3: the reviewed half of a push. Everything the push would send is resolved and
    /// shown first, including a scan of each outgoing commit's own patch, and the review id is
    /// bound to the exact HEAD, remote and remote branch it was computed from. Nothing leaves the
    /// machine here.
    pub fn preview_push(
        &self,
        item_id: &str,
        review_store: &ReviewStore,
        cancel: &CancelToken,
    ) -> Result<spidergit_domain::PushPreview, IpcError> {
        const COMMIT_CAP: usize = 50;

        let registry = {
            let catalog = self.catalog.lock().expect("catalog lock");
            build_target_registry(&catalog)?
        };
        let checkout_dir = registry
            .verify_for_execution(item_id)
            .map_err(|e| IpcError::new(IpcErrorCode::Denied, e.to_string(), false))?;
        let git_bin = resolve_trusted_git(&checkout_dir, None).map_err(|e| e.to_ipc_error())?;
        let cfg = RunConfig {
            timeout: Duration::from_secs(60),
            ..RunConfig::default()
        };

        // The same pre-flight the push itself runs, so a blocked push is blocked at preview time
        // rather than after the user has already approved it.
        if let Some(hit) = scan_outgoing_history_for_secrets(&git_bin, &checkout_dir, &cfg, cancel)
            .map_err(|e| e.to_ipc_error())?
        {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                format!(
                    "Push blocked by secret review ({} found in outgoing history). Rewrite history to remove it before pushing.",
                    hit.rule
                ),
                false,
            ));
        }

        let target = resolve_push_target(&git_bin, &checkout_dir, &cfg, cancel)?;

        // What would actually be sent: everything reachable from the local HEAD that the remote
        // branch's current tip (resolved with `ls-remote` a moment ago) does not already have.
        let range = match &target.old_remote_oid {
            Some(old) => format!("{old}..{}", target.source_oid),
            None => target.source_oid.clone(),
        };
        let log_out = run_process_bounded(
            &git_bin,
            &[
                "log".to_string(),
                format!("--max-count={}", COMMIT_CAP + 1),
                "--format=%h %s".to_string(),
                range,
                "--".to_string(),
            ],
            &checkout_dir,
            &cfg,
            cancel,
        )
        .map_err(|e| e.to_ipc_error())?;
        if log_out.exit_code != Some(0) {
            return Err(IpcError::new(
                IpcErrorCode::Unavailable,
                "Could not list the commits this push would send.",
                true,
            ));
        }
        let mut commits: Vec<String> = String::from_utf8_lossy(&log_out.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        let commits_truncated = commits.len() > COMMIT_CAP;
        commits.truncate(COMMIT_CAP);

        let review_id = format!(
            "push-{item_id}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        review_store.issue_push(
            review_id.clone(),
            PushReviewFingerprint {
                target_id: item_id.to_string(),
                source_oid: target.source_oid.clone(),
                remote: target.remote.clone(),
                remote_branch: target.remote_branch.clone(),
            },
            Duration::from_secs(300),
        );

        Ok(spidergit_domain::PushPreview {
            review_id,
            remote: target.remote,
            remote_branch: target.remote_branch,
            local_branch: target.local_branch,
            source_oid: target.source_oid,
            old_remote_oid: target.old_remote_oid,
            commits,
            commits_truncated,
            sets_upstream: !target.had_upstream,
        })
    }

    /// Plan 14.3: resolves an explicit source OID, destination ref, and remote (from the
    /// configured upstream, or the single configured remote if there's no upstream yet) instead
    /// of relying on a bare `git push` to figure all of that out implicitly. Never forces.
    /// Verifies the remote ref actually moved to the pushed OID before trusting success, and
    /// only sets upstream tracking (when there wasn't one already) after that verification.
    /// The reviewed half of push: verifies the single-use approval a prior `preview_push` issued
    /// against the current HEAD, remote and remote branch, then pushes exactly that. A push whose
    /// preview is missing, expired, already used, or was made from different state fails with
    /// `StaleReview` instead of sending commits nobody was shown.
    pub fn push_current_branch_reviewed(
        &self,
        item_id: &str,
        review_id: &str,
        review_store: &ReviewStore,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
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
            timeout: Duration::from_secs(60),
            ..RunConfig::default()
        };
        let target = resolve_push_target(&git_bin, &checkout_dir, &cfg, cancel)?;
        review_store.consume_push_and_verify(
            review_id,
            &PushReviewFingerprint {
                target_id: item_id.to_string(),
                source_oid: target.source_oid.clone(),
                remote: target.remote.clone(),
                remote_branch: target.remote_branch.clone(),
            },
        )?;
        self.push_current_branch(item_id, scheduler, cancel)
    }

    pub fn push_current_branch(
        &self,
        item_id: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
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
            timeout: Duration::from_secs(60),
            ..RunConfig::default()
        };

        // Inspect every outgoing commit's own patch (not just the net diff — a secret added in
        // one outgoing commit and removed in the next would be invisible to a plain diff but
        // still ends up published) before anything leaves this machine.
        if let Some(hit) = scan_outgoing_history_for_secrets(&git_bin, &checkout_dir, &cfg, cancel)
            .map_err(|e| e.to_ipc_error())?
        {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                format!(
                    "Push blocked by secret review ({} found in outgoing history). Rewrite history to remove it before pushing.",
                    hit.rule
                ),
                false,
            ));
        }

        let target = resolve_push_target(&git_bin, &checkout_dir, &cfg, cancel)?;
        let dest_ref = format!("refs/heads/{}", target.remote_branch);
        let refspec = format!("{}:{dest_ref}", target.source_oid);

        let lock_key = scheduler_lock_key(&registry, item_id);
        let remote_for_push = target.remote.clone();
        let out = scheduler
            .run_action(OperationClass::Push, &lock_key, cancel, |c| {
                run_process_bounded(
                    &git_bin,
                    &["push".to_string(), remote_for_push.clone(), refspec.clone()],
                    &checkout_dir,
                    &cfg,
                    c,
                )
            })
            .map_err(|e| e.to_ipc_error())?;
        let generation = self.next_generation();
        let outcome = compute_refresh_outcome(scheduler, &registry, item_id, cancel);
        let mut catalog = self.catalog.lock().expect("catalog lock");
        persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
        drop(catalog);

        if out.exit_code != Some(0) {
            let old = target.old_remote_oid.as_deref().unwrap_or("none (new ref)");
            return Err(IpcError::new(
                IpcErrorCode::Unavailable,
                format!(
                    "Push to {} ({dest_ref}, old OID {old}) failed (non-fast-forward, missing upstream, or authentication required).",
                    target.remote_url
                ),
                true,
            ));
        }

        // Verify the remote ref actually moved to what we pushed before trusting success or
        // setting tracking — a reported-successful push is not itself proof the remote agrees.
        let verify_out = run_process_bounded(
            &git_bin,
            &[
                "ls-remote".to_string(),
                target.remote.clone(),
                dest_ref.clone(),
            ],
            &checkout_dir,
            &cfg,
            cancel,
        )
        .map_err(|e| e.to_ipc_error())?;
        let verified_oid = String::from_utf8_lossy(&verify_out.stdout)
            .split_whitespace()
            .next()
            .map(str::to_string);
        if verify_out.exit_code != Some(0)
            || verified_oid.as_deref() != Some(target.source_oid.as_str())
        {
            return Err(IpcError::new(
                IpcErrorCode::Unavailable,
                "Push reported success locally, but the remote ref could not be verified afterward.",
                true,
            ));
        }

        if !target.had_upstream {
            let _ = run_process_bounded(
                &git_bin,
                &[
                    "branch".to_string(),
                    format!(
                        "--set-upstream-to={}/{}",
                        target.remote, target.remote_branch
                    ),
                    target.local_branch.clone(),
                ],
                &checkout_dir,
                &cfg,
                cancel,
            );
        }

        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        build_snapshot(&catalog, &ws_id)
    }

    pub fn get_checkout_detail(&self, item_id: &str) -> Result<CheckoutDetail, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        let registry = build_target_registry(&catalog)?;
        drop(catalog);
        inspect_checkout_detail(&registry, item_id, 20, &CancelToken::new())
            .map_err(|e| e.to_ipc_error())
    }

    /// Builds a rolling 7-day weekly activity report (plan 18.2) from each trusted checkout's
    /// real commit log, via `crate::report::build_weekly_report` — the tested implementation of
    /// distinct-commit-OID dedup across clones and the 30-day-inactive flag, not a reimplemented
    /// approximation. A per-item log read failure is skipped (that repository is simply absent
    /// from the report) and marks the report `incomplete` rather than failing the whole request.
    /// A shallow checkout is different again: its log is real but stops at the fetch boundary, so
    /// it keeps its roster entry and is named in `truncated_checkouts`.
    pub fn get_weekly_activity_report(
        &self,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<WeeklyActivityReport, IpcError> {
        let ws_id = self.current_workspace();
        let (registry, item_ids) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let registry = build_target_registry(&catalog)?;
            let item_ids = list_trusted_checkout_ids(&catalog, None, Some(&ws_id))?;
            (registry, item_ids)
        };

        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let cfg = RunConfig {
            timeout: OperationClass::Status.default_timeout(),
            ..RunConfig::default()
        };

        let mut commits = Vec::new();
        let mut roster = Vec::new();
        let mut unavailable_checkouts = Vec::new();
        let mut truncated_checkouts = Vec::new();
        let mut incomplete = false;
        for item_id in &item_ids {
            let repo_label = registry
                .get(item_id)
                .and_then(|t| t.checkout_path.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| item_id.clone());

            // Reuse the catalog's last persisted observation for ahead/upstream/unborn state —
            // the same per-checkout status every other dashboard view already relies on, not a
            // fresh Git call (plan 18.2: "separate no upstream from ahead").
            let status_json: Option<String> = {
                let catalog = self.catalog.lock().expect("catalog lock");
                catalog
                    .connection()
                    .query_row(
                        "SELECT o.status_json FROM local_item li
                         LEFT JOIN observation o ON o.local_item_id = li.id
                         WHERE li.id = ?1",
                        [item_id],
                        |r| r.get(0),
                    )
                    .ok()
            };
            let (status, ..) = parse_observation_json(status_json.as_deref());
            let has_upstream = status.as_ref().is_some_and(|s| s.upstream.is_some());
            let ahead_count = status.as_ref().and_then(|s| s.ahead).unwrap_or(0);
            let is_unborn = status.as_ref().is_some_and(|s| s.unborn);

            let log_result = scheduler.run_read(item_id, "weekly-report-log", cancel, |c| {
                run_git_operation(
                    &registry,
                    item_id,
                    &GitOperation::LogRecent { max_count: 200 },
                    &cfg,
                    c,
                )
            });

            // A genuinely unreadable checkout is excluded from the roster entirely (listed in
            // `unavailable_checkouts` instead) — it never gets a fabricated zero-commit entry.
            // An unborn branch (no commits yet) is a known, legitimate zero-activity state, not
            // an unreadable one, so it still gets a normal roster entry with zero commits.
            let unreadable = match &log_result {
                Ok(Some(out)) if out.exit_code == Some(0) => false,
                Ok(Some(_)) => !is_unborn,
                Ok(None) => false,
                Err(_) => true,
            };

            if unreadable {
                incomplete = true;
                unavailable_checkouts.push(item_id.clone());
                continue;
            }

            roster.push(crate::report::RepoRosterEntry {
                repo_id: item_id.clone(),
                repo_label: repo_label.clone(),
                has_upstream,
                ahead_count,
            });

            if let Ok(Some(out)) = log_result
                && out.exit_code == Some(0)
            {
                for commit in parse_log_bytes(&out.stdout) {
                    commits.push(crate::report::RepoCommitInput {
                        repo_id: item_id.clone(),
                        repo_label: repo_label.clone(),
                        commit_oid: commit.oid,
                        committer_epoch: commit.committer_epoch,
                    });
                }
            }

            // A shallow clone's log stops at the fetch boundary. Record that instead of letting
            // the truncated history pass as a complete one (18.2's shallow-history case).
            let shallow = match scheduler.run_read(item_id, "weekly-report-shallow", cancel, |c| {
                run_git_operation(
                    &registry,
                    item_id,
                    &GitOperation::IsShallowRepository,
                    &cfg,
                    c,
                )
            }) {
                Ok(Some(out)) => {
                    out.exit_code == Some(0)
                        && String::from_utf8_lossy(&out.stdout).trim() == "true"
                }
                _ => false,
            };
            if shallow {
                incomplete = true;
                truncated_checkouts.push(item_id.clone());
            }
        }

        // The window is the current local week: Monday at local midnight up to this moment, with
        // `now_epoch + 1` as the half-open end so a commit made in the very same second as this
        // call still counts.
        let (window_start_epoch, window_end_epoch, timezone_label) =
            crate::report::local_week_window(now_epoch);
        Ok(crate::report::build_weekly_report(
            &roster,
            &commits,
            unavailable_checkouts,
            truncated_checkouts,
            window_start_epoch,
            window_end_epoch,
            now_epoch,
            &timezone_label,
            incomplete,
        ))
    }

    /// Launches an approved local tool (`explorer`, `terminal`, or `vscode`) on a registered item
    /// using direct executable arguments with zero shell interpolation.
    pub fn open_in_launcher(&self, item_id: &str, launcher: &str) -> Result<(), IpcError> {
        let dir = self.checkout_dir_for(item_id)?;

        if launcher == "remote" {
            let Some(url) = extract_origin_web_url(&dir) else {
                return Err(IpcError::new(
                    IpcErrorCode::Missing,
                    "No HTTPS remote URL found for this repository.",
                    false,
                ));
            };
            std::process::Command::new("explorer.exe")
                .arg(&url)
                .spawn()
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Unavailable,
                        "Launcher 'explorer.exe' was not found on PATH.",
                        false,
                    )
                })?;
            return Ok(());
        }

        let setting_key = match launcher {
            "explorer" => "launcher.explorer",
            "terminal" => "launcher.terminal",
            "vscode" => "launcher.ide",
            _ => {
                return Err(IpcError::new(
                    IpcErrorCode::InvalidInput,
                    "Unsupported launcher requested.",
                    false,
                ));
            }
        };
        let template = self.launcher_template(setting_key)?;

        let argv = build_launcher_argv(&template, &dir)
            .map_err(|msg| IpcError::new(IpcErrorCode::InvalidInput, msg.to_string(), false))?;
        let program = resolve_launcher_program(&argv[0]);
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&argv[1..]);
        cmd.spawn().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                format!("Launcher '{launcher}' was not found on PATH."),
                false,
            )
        })?;
        Ok(())
    }

    /// Resolves one registered, trusted checkout's on-disk folder, or a typed error. Shared by
    /// every launcher path so the "is this really a registered directory" check exists once.
    pub(crate) fn checkout_dir_for(&self, item_id: &str) -> Result<PathBuf, IpcError> {
        let path_str: String = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT li.display_path FROM local_item li
                     JOIN root r ON r.id = li.root_id
                     WHERE li.id = ?1 AND r.enabled = 1 AND li.detached_at IS NULL",
                    [item_id],
                    |row| row.get(0),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected project is not registered.",
                        false,
                    )
                })?
        };

        let dir = PathBuf::from(&path_str);
        if !dir.is_dir() {
            return Err(IpcError::new(
                IpcErrorCode::Missing,
                "Project directory does not exist on disk.",
                false,
            ));
        }
        Ok(dir)
    }

    /// Opens one search result at its file and line with the user's open-at-line template. The
    /// relative path comes from ripgrep output, so it is checked to stay inside the checkout
    /// before anything launches: no absolute path, no `..`, no NUL, and the resolved file must
    /// really exist under the checkout.
    pub fn open_search_result(
        &self,
        item_id: &str,
        relative_path: &str,
        line_number: u32,
    ) -> Result<(), IpcError> {
        let dir = self.checkout_dir_for(item_id)?;

        if line_number == 0 {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Line number must be 1 or greater.",
                false,
            ));
        }

        let relative = Path::new(relative_path);
        let stays_inside = !relative_path.trim().is_empty()
            && !relative_path.contains('\0')
            && !relative.is_absolute()
            && relative
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !stays_inside {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Search result path must be relative to its checkout.",
                false,
            ));
        }

        let checkout_root = dir.canonicalize().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Missing,
                "Project directory does not exist on disk.",
                false,
            )
        })?;
        let file = dir.join(relative).canonicalize().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Missing,
                "That file no longer exists in this checkout.",
                false,
            )
        })?;
        if !file.starts_with(&checkout_root) || !file.is_file() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "Search result path must stay inside its checkout.",
                false,
            ));
        }

        let template = self.launcher_template("launcher.ide.goto")?;
        let argv = build_launcher_goto_argv(&template, &dir, &file, line_number)
            .map_err(|msg| IpcError::new(IpcErrorCode::InvalidInput, msg.to_string(), false))?;
        let program = resolve_launcher_program(&argv[0]);
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&argv[1..]);
        cmd.spawn().map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "The open-at-line launcher was not found on PATH.",
                false,
            )
        })?;
        Ok(())
    }

    fn launcher_template(&self, setting_key: &str) -> Result<String, IpcError> {
        let default = match setting_key {
            "launcher.ide" => DEFAULT_IDE_TEMPLATE,
            "launcher.ide.goto" => DEFAULT_IDE_GOTO_TEMPLATE,
            "launcher.terminal" => DEFAULT_TERMINAL_TEMPLATE,
            "launcher.explorer" => DEFAULT_EXPLORER_TEMPLATE,
            _ => unreachable!("internal setting key"),
        };
        let catalog = self.catalog.lock().expect("catalog lock");
        Ok(catalog
            .get_setting(setting_key)
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to read settings.", true))?
            .unwrap_or_else(|| default.to_string()))
    }

    /// Reads the currently configured (or default, if never set) launcher command templates.
    pub fn get_launcher_settings(&self) -> Result<LauncherSettings, IpcError> {
        Ok(LauncherSettings {
            ide_template: self.launcher_template("launcher.ide")?,
            terminal_template: self.launcher_template("launcher.terminal")?,
            explorer_template: self.launcher_template("launcher.explorer")?,
            ide_goto_template: self.launcher_template("launcher.ide.goto")?,
        })
    }

    /// Validates and persists all four launcher command templates. Rejects the whole update if
    /// any one template is empty, unparsable, missing the required `{path}` placeholder, or — for
    /// the open-at-line template — missing `{file}` or `{line}`. Nothing is partially saved.
    pub fn save_launcher_settings(
        &self,
        ide_template: &str,
        terminal_template: &str,
        explorer_template: &str,
        ide_goto_template: &str,
    ) -> Result<LauncherSettings, IpcError> {
        for template in [ide_template, terminal_template, explorer_template] {
            validate_launcher_template(template)
                .map_err(|msg| IpcError::new(IpcErrorCode::InvalidInput, msg.to_string(), false))?;
        }
        validate_launcher_goto_template(ide_goto_template)
            .map_err(|msg| IpcError::new(IpcErrorCode::InvalidInput, msg.to_string(), false))?;

        let catalog = self.catalog.lock().expect("catalog lock");
        let persist = |key: &str, value: &str| {
            catalog.set_setting(key, value).map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to save settings.", true)
            })
        };
        persist("launcher.ide", ide_template)?;
        persist("launcher.terminal", terminal_template)?;
        persist("launcher.explorer", explorer_template)?;
        persist("launcher.ide.goto", ide_goto_template)?;
        drop(catalog);

        self.get_launcher_settings()
    }
}

fn ensure_default_workspace(catalog: &Catalog) -> Result<String, IpcError> {
    if let Ok(Some(saved_id)) = catalog.get_setting(ACTIVE_WORKSPACE_SETTING_KEY) {
        let exists: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM workspace WHERE id = ?1",
                [&saved_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if exists > 0 {
            return Ok(saved_id);
        }
    }
    if let Ok(id) = catalog.connection().query_row::<String, _, _>(
        "SELECT id FROM workspace ORDER BY created_at ASC LIMIT 1",
        [],
        |row| row.get(0),
    ) {
        let _ = catalog.set_setting(ACTIVE_WORKSPACE_SETTING_KEY, &id);
        return Ok(id);
    }
    let id = catalog
        .create_workspace("Local Workspace", None)
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to create workspace.", false))?;
    let _ = catalog.set_setting(ACTIVE_WORKSPACE_SETTING_KEY, &id);
    Ok(id)
}

pub(crate) fn list_trusted_checkout_ids(
    catalog: &Catalog,
    root_filter: Option<&str>,
    workspace_filter: Option<&str>,
) -> Result<Vec<String>, IpcError> {
    let conn = catalog.connection();
    let mut ids = Vec::new();
    if let Some(root_id) = root_filter {
        let mut stmt = conn
            .prepare(
                "SELECT id FROM local_item
                 WHERE root_id = ?1 AND kind = 'checkout' AND trust = 'trusted' AND detached_at IS NULL",
            )
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query checkouts.", true))?;
        let rows = stmt
            .query_map([root_id], |row| row.get::<_, String>(0))
            .map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to query checkouts.", true)
            })?;
        for r in rows.flatten() {
            ids.push(r);
        }
    } else if let Some(ws_id) = workspace_filter {
        let mut stmt = conn
            .prepare(
                "SELECT li.id FROM local_item li
                 JOIN root r ON r.id = li.root_id
                 WHERE r.workspace_id = ?1 AND r.enabled = 1 AND li.kind = 'checkout' AND li.trust = 'trusted' AND li.detached_at IS NULL",
            )
            .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query checkouts.", true))?;
        let rows = stmt
            .query_map([ws_id], |row| row.get::<_, String>(0))
            .map_err(|_| {
                IpcError::new(IpcErrorCode::Internal, "Failed to query checkouts.", true)
            })?;
        for r in rows.flatten() {
            ids.push(r);
        }
    }
    Ok(ids)
}

pub(crate) fn build_target_registry(catalog: &Catalog) -> Result<TargetRegistry, IpcError> {
    let mut registry = TargetRegistry::default();
    let mut stmt = catalog
        .connection()
        .prepare(
            "SELECT li.id, r.display_path, li.display_path, li.trust, li.common_git_dir_key
             FROM local_item li
             JOIN root r ON r.id = li.root_id
             WHERE r.enabled = 1 AND li.detached_at IS NULL",
        )
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to load targets.", true))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to load targets.", true))?;

    for row in rows.flatten() {
        let trust = parse_trust(&row.3);
        registry.register(RegisteredTarget {
            id: row.0,
            root_canonical: PathBuf::from(row.1),
            checkout_path: PathBuf::from(row.2),
            trust,
            common_git_dir_key: row.4,
        });
    }
    Ok(registry)
}

/// Returns the scheduler lock key for one registered target: its persisted
/// `common_git_dir_key` when known, otherwise its checkout path, so every mutation on the same
/// underlying repository is still mutually exclusive even before discovery has populated the key.
pub(crate) fn scheduler_lock_key(registry: &TargetRegistry, item_id: &str) -> String {
    registry
        .get(item_id)
        .and_then(|t| {
            t.common_git_dir_key
                .clone()
                .or_else(|| Some(t.checkout_path.to_string_lossy().into_owned()))
        })
        .unwrap_or_else(|| item_id.to_string())
}

/// Outcome of a `status` + `log` refresh pass for one item, computed with no catalog lock held so
/// the (potentially slow) Git subprocess calls never block unrelated commands sharing the catalog.
pub(crate) enum RefreshOutcome {
    Success { elapsed_ms: i64, json: String },
    Error { code: String, message: String },
}

/// A deterministic, non-cryptographic digest used only to detect whether a commit message
/// changed between `preview_commit` and `confirm_commit` — not a security boundary, so a fast
/// standard-library hash is sufficient (the `ReviewStore` fingerprint it feeds already rejects
/// any change to HEAD or the index tree on its own).
fn message_digest(message: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    message.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Snapshots the current HEAD commit (or `"unborn"` if the branch has no commits yet), the
/// current index's tree object (via `git write-tree`, which never mutates anything), the
/// configured Git identity, the current branch, and the selected paths' current working-tree
/// content into a `WriteReviewFingerprint` so a later `confirm_commit` can detect any change
/// since review — including a selected-but-not-yet-staged file being edited again, which
/// `index_tree` alone cannot see (it reflects only what's already staged).
#[allow(clippy::too_many_arguments)]
fn compute_write_fingerprint(
    git_bin: &Path,
    checkout_dir: &Path,
    operation: &str,
    target_id: &str,
    message: &str,
    paths: &[String],
    cfg: &RunConfig,
    cancel: &CancelToken,
) -> Result<WriteReviewFingerprint, IpcError> {
    let head_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--verify".to_string(),
            "-q".to_string(),
            "HEAD".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let head_oid = if head_out.exit_code == Some(0) {
        String::from_utf8_lossy(&head_out.stdout).trim().to_string()
    } else {
        "unborn".to_string()
    };

    let tree_out = run_process_bounded(
        git_bin,
        &["write-tree".to_string()],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    if tree_out.exit_code != Some(0) {
        return Err(IpcError::new(
            IpcErrorCode::Internal,
            "Failed to snapshot the current index state.",
            false,
        ));
    }
    let index_tree = String::from_utf8_lossy(&tree_out.stdout).trim().to_string();

    let branch_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--abbrev-ref".to_string(),
            "HEAD".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let branch = String::from_utf8_lossy(&branch_out.stdout)
        .trim()
        .to_string();

    let name_out = run_process_bounded(
        git_bin,
        &[
            "config".to_string(),
            "--get".to_string(),
            "user.name".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let email_out = run_process_bounded(
        git_bin,
        &[
            "config".to_string(),
            "--get".to_string(),
            "user.email".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let author_identity = format!(
        "{} <{}>",
        String::from_utf8_lossy(&name_out.stdout).trim(),
        String::from_utf8_lossy(&email_out.stdout).trim()
    );

    let selected_files_digest = selected_files_digest(checkout_dir, paths);

    Ok(WriteReviewFingerprint {
        operation: operation.to_string(),
        target_id: target_id.to_string(),
        head_oid,
        index_tree,
        message_digest: message_digest(message),
        author_identity,
        branch,
        selected_files_digest,
    })
}

/// A deterministic, non-cryptographic digest of each selected path's *current* working-tree
/// bytes, sorted by path so input order never affects the result. An unreadable path (deleted,
/// a directory, permission-denied) hashes as empty content rather than failing the whole
/// preview/confirm call — `confirm_commit`'s own secret-review read is what actually blocks an
/// unreadable path from being committed; this digest only needs to detect *change*, not validate
/// readability.
fn selected_files_digest(checkout_dir: &Path, paths: &[String]) -> String {
    use std::hash::{Hash, Hasher};
    let mut sorted: Vec<&String> = paths.iter().collect();
    sorted.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for rel in sorted {
        rel.hash(&mut hasher);
        let bytes = std::fs::read(checkout_dir.join(rel)).unwrap_or_default();
        bytes.hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Scans every outgoing commit's own patch for secrets before a push leaves this machine.
/// Uses `git log -p <upstream>..HEAD` — each commit's *own* patch, not `git diff`'s net result —
/// so a secret introduced in one outgoing commit and removed in a later one is still caught even
/// though the net diff between upstream and HEAD would show no change for that content. Falls
/// back to the last 50 commits' patches when no upstream is configured (first publication of a
/// branch), since there is nothing to diff against yet.
pub(crate) fn scan_outgoing_history_for_secrets(
    git_bin: &Path,
    checkout_dir: &Path,
    cfg: &RunConfig,
    cancel: &CancelToken,
) -> Result<Option<spidergit_git::secrets::SecretFinding>, RunError> {
    let upstream_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--abbrev-ref".to_string(),
            "--symbolic-full-name".to_string(),
            "@{u}".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )?;

    let log_args = if upstream_out.exit_code == Some(0) {
        let upstream = String::from_utf8_lossy(&upstream_out.stdout)
            .trim()
            .to_string();
        vec![
            "log".to_string(),
            "-p".to_string(),
            format!("{upstream}..HEAD"),
        ]
    } else {
        vec![
            "log".to_string(),
            "-p".to_string(),
            "-50".to_string(),
            "HEAD".to_string(),
        ]
    };

    let log_out = run_process_bounded(git_bin, &log_args, checkout_dir, cfg, cancel)?;
    let findings = scan_content_for_secrets("outgoing-history", &log_out.stdout);
    Ok(findings.into_iter().next())
}

/// Everything `push_current_branch` needs resolved explicitly before it pushes — plan 14.3's
/// "resolve exact push URL, old remote OID, source OID and destination ref" — instead of
/// deferring all of that to a bare `git push`.
struct PushTarget {
    remote: String,
    remote_url: String,
    remote_branch: String,
    local_branch: String,
    source_oid: String,
    old_remote_oid: Option<String>,
    had_upstream: bool,
}

/// Resolves the remote, branch, and OIDs a push is actually about to move, without relying on
/// `git push`'s own implicit resolution. If there's a configured upstream (`@{u}`), its remote
/// and remote-tracking branch name are used. Otherwise, falls back to the single configured
/// remote (mirrors `publish_repository`'s own first-push handling) — if there isn't exactly one,
/// this fails with a clear message rather than guessing. The old remote OID is resolved via a
/// real `ls-remote` (not a possibly-stale local tracking ref), which doubles as an early
/// connectivity/auth check before anything is actually pushed.
fn resolve_push_target(
    git_bin: &Path,
    checkout_dir: &Path,
    cfg: &RunConfig,
    cancel: &CancelToken,
) -> Result<PushTarget, IpcError> {
    let head_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--verify".to_string(),
            "-q".to_string(),
            "HEAD".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    if head_out.exit_code != Some(0) {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Nothing to push — HEAD has no commits yet.",
            false,
        ));
    }
    let source_oid = String::from_utf8_lossy(&head_out.stdout).trim().to_string();

    let branch_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--abbrev-ref".to_string(),
            "HEAD".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let local_branch = String::from_utf8_lossy(&branch_out.stdout)
        .trim()
        .to_string();
    if local_branch == "HEAD" {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Cannot push a detached HEAD; check out a branch first.",
            false,
        ));
    }

    let upstream_out = run_process_bounded(
        git_bin,
        &[
            "rev-parse".to_string(),
            "--abbrev-ref".to_string(),
            "--symbolic-full-name".to_string(),
            "@{u}".to_string(),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let (remote, remote_branch, had_upstream) = if upstream_out.exit_code == Some(0) {
        let upstream = String::from_utf8_lossy(&upstream_out.stdout)
            .trim()
            .to_string();
        match upstream.split_once('/') {
            Some((r, b)) => (r.to_string(), b.to_string(), true),
            None => (upstream, local_branch.clone(), true),
        }
    } else {
        let remotes_out =
            run_process_bounded(git_bin, &["remote".to_string()], checkout_dir, cfg, cancel)
                .map_err(|e| e.to_ipc_error())?;
        let remotes: Vec<String> = String::from_utf8_lossy(&remotes_out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if remotes.len() != 1 {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "No upstream is configured and there isn't exactly one remote to infer it from; set an upstream manually first.",
                false,
            ));
        }
        (remotes[0].clone(), local_branch.clone(), false)
    };

    let url_out = run_process_bounded(
        git_bin,
        &["remote".to_string(), "get-url".to_string(), remote.clone()],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    let remote_url = String::from_utf8_lossy(&url_out.stdout).trim().to_string();

    let ls_out = run_process_bounded(
        git_bin,
        &[
            "ls-remote".to_string(),
            remote.clone(),
            format!("refs/heads/{remote_branch}"),
        ],
        checkout_dir,
        cfg,
        cancel,
    )
    .map_err(|e| e.to_ipc_error())?;
    if ls_out.exit_code != Some(0) {
        return Err(IpcError::new(
            IpcErrorCode::Unavailable,
            "Could not reach the remote to resolve its current state before pushing.",
            true,
        ));
    }
    let old_remote_oid = String::from_utf8_lossy(&ls_out.stdout)
        .split_whitespace()
        .next()
        .map(str::to_string);

    Ok(PushTarget {
        remote,
        remote_url,
        remote_branch,
        local_branch,
        source_oid,
        old_remote_oid,
        had_upstream,
    })
}

/// Result of a `git add` + `git commit` attempt, reported outside the scheduler closure so the
/// exact `IpcError` (distinct messages for a staging failure vs. a commit failure) can be chosen
/// by the caller rather than encoded into `RunError`.
enum StageCommitResult {
    AddFailed,
    /// A secret found in the actually-staged blob content for (path, rule) — distinct from the
    /// pre-stage working-tree scan in `confirm_commit` itself, which reads moments earlier and
    /// so cannot see a change that happens between that read and `git add`.
    SecretInStagedBlob(String, String),
    CommitFailed,
    /// The commit succeeded, but its resulting tree or parent didn't match what was actually
    /// staged / what HEAD was recorded as just before committing.
    VerificationFailed(String),
    Succeeded,
}

/// Computes a fresh `status` + (if not unborn) `log` observation for `item_id` through the
/// scheduler's bounded read slots. Returns `None` when an equivalent read was already in-flight
/// (coalesced) and nothing new to persist, matching `OperationScheduler::run_read`.
pub(crate) fn compute_refresh_outcome(
    scheduler: &OperationScheduler,
    registry: &TargetRegistry,
    item_id: &str,
    cancel: &CancelToken,
) -> Option<RefreshOutcome> {
    let start = std::time::Instant::now();
    let status = match scheduler.run_read(item_id, "status", cancel, |c| {
        inspect_checkout_status(registry, item_id, c)
    }) {
        Ok(Some(status)) => status,
        Ok(None) => return None,
        Err(err) => {
            let ipc = err.to_ipc_error();
            return Some(RefreshOutcome::Error {
                code: format!("{:?}", ipc.code).to_lowercase(),
                message: ipc.safe_message,
            });
        }
    };

    let (last_commit_author, last_commit_subject, last_commit_epoch) = if !status.unborn {
        let cfg = RunConfig {
            timeout: OperationClass::Status.default_timeout(),
            ..RunConfig::default()
        };
        match scheduler.run_read(item_id, "log", cancel, |c| {
            run_git_operation(
                registry,
                item_id,
                &GitOperation::LogRecent { max_count: 1 },
                &cfg,
                c,
            )
        }) {
            Ok(Some(out)) if out.exit_code == Some(0) => parse_log_bytes(&out.stdout)
                .into_iter()
                .next()
                .map(|c| (Some(c.author), Some(c.subject), Some(c.committer_epoch)))
                .unwrap_or((None, None, None)),
            _ => (None, None, None),
        }
    } else {
        (None, None, None)
    };

    let envelope = PersistedObservation {
        status,
        last_commit_author,
        last_commit_subject,
        last_commit_epoch,
    };
    let elapsed_ms = start.elapsed().as_millis() as i64;
    serde_json::to_string(&envelope)
        .ok()
        .map(|json| RefreshOutcome::Success { elapsed_ms, json })
}

/// Persists a previously computed refresh outcome. The only catalog-lock-holding step in the
/// refresh path — everything slow (the Git subprocess calls in `compute_refresh_outcome`) has
/// already finished by the time this runs.
pub(crate) fn persist_refresh_outcome(
    catalog: &mut Catalog,
    item_id: &str,
    generation: i64,
    outcome: Option<RefreshOutcome>,
) {
    let Some(outcome) = outcome else {
        // Coalesced with an equivalent in-flight read; that call will persist the result.
        return;
    };
    let now = format!(
        "epoch:{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    match outcome {
        RefreshOutcome::Success { elapsed_ms, json } => {
            let _ =
                catalog.upsert_observation_success(item_id, 2, generation, &now, elapsed_ms, &json);
        }
        RefreshOutcome::Error { code, message } => {
            let _ = catalog.record_observation_error(item_id, &now, &code, &message);
        }
    }
}

fn parse_kind(raw: &str) -> LocalItemKind {
    match raw {
        "checkout" => LocalItemKind::Checkout,
        "bare_repo" => LocalItemKind::BareRepo,
        _ => LocalItemKind::PlainFolder,
    }
}

fn parse_trust(raw: &str) -> TrustState {
    match raw {
        "trusted" => TrustState::Trusted,
        "quarantined" => TrustState::Quarantined,
        _ => TrustState::Untrusted,
    }
}

pub(crate) fn parse_provider(raw: &str) -> ProviderKind {
    match raw {
        "github" => ProviderKind::Github,
        "gitlab" => ProviderKind::Gitlab,
        _ => ProviderKind::Other,
    }
}

fn is_needs_attention(status: Option<&CheckoutStatus>, last_error: Option<&str>) -> bool {
    if last_error.is_some() {
        return true;
    }
    let Some(s) = status else {
        return false;
    };
    s.conflicts > 0
        || s.staged > 0
        || s.unstaged > 0
        || s.untracked_entries > 0
        || s.ahead.unwrap_or(0) > 0
        || s.behind.unwrap_or(0) > 0
        || !s.complete
}

pub(crate) fn parse_observation_json(
    raw: Option<&str>,
) -> (
    Option<CheckoutStatus>,
    Option<String>,
    Option<String>,
    Option<i64>,
) {
    let Some(json) = raw else {
        return (None, None, None, None);
    };
    if let Ok(env) = serde_json::from_str::<PersistedObservation>(json) {
        return (
            Some(env.status),
            env.last_commit_author,
            env.last_commit_subject,
            env.last_commit_epoch,
        );
    }
    if let Ok(legacy) = serde_json::from_str::<CheckoutStatus>(json) {
        return (Some(legacy), None, None, None);
    }
    (None, None, None, None)
}

pub(crate) fn build_snapshot(
    catalog: &Catalog,
    active_ws_id: &str,
) -> Result<DashboardSnapshot, IpcError> {
    let conn = catalog.connection();

    let mut ws_stmt = conn
        .prepare(
            "SELECT w.id, w.label, w.identity_ref,
                    (SELECT COUNT(*) FROM root r WHERE r.workspace_id = w.id AND r.enabled = 1),
                    (SELECT COUNT(*) FROM local_item li
                     JOIN root r ON r.id = li.root_id
                     WHERE r.workspace_id = w.id AND r.enabled = 1 AND li.detached_at IS NULL),
                    (SELECT COUNT(*) FROM project p WHERE p.workspace_id = w.id)
             FROM workspace w
             ORDER BY w.created_at ASC",
        )
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query workspaces.", true))?;
    let workspaces = ws_stmt
        .query_map([], |row| {
            Ok(WorkspaceSummary {
                id: row.get(0)?,
                label: row.get(1)?,
                identity_ref: row.get(2)?,
                root_count: row.get::<_, i64>(3)?.max(0) as u32,
                item_count: row.get::<_, i64>(4)?.max(0) as u32,
                project_count: row.get::<_, i64>(5)?.max(0) as u32,
            })
        })
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query workspaces.", true))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to read workspaces.", true))?;

    let projects = catalog
        .list_projects(active_ws_id)
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query projects.", true))?
        .into_iter()
        .map(|(record, item_count)| ProjectSummary {
            id: record.id,
            workspace_id: record.workspace_id,
            label: record.label,
            archived: record.archived_at.is_some(),
            item_count,
        })
        .collect::<Vec<_>>();

    let tags = catalog
        .list_tags(active_ws_id)
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query tags.", true))?;
    let saved_views = catalog
        .list_saved_views(active_ws_id)
        .unwrap_or_default()
        .into_iter()
        .map(|v| SavedViewSummary {
            id: v.id,
            workspace_id: v.workspace_id,
            label: v.label,
            filter_json: v.filter_json,
            sort_json: v.sort_json,
        })
        .collect::<Vec<_>>();
    let mut item_tags_map = catalog
        .list_workspace_item_tags(active_ws_id)
        .unwrap_or_default();

    let mut acc_stmt = conn
        .prepare(
            "SELECT id, provider, instance_key, label, last_success_at FROM account ORDER BY label ASC",
        )
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query accounts.", true))?;
    let accounts = acc_stmt
        .query_map([], |row| {
            Ok(ProviderAccountSummary {
                id: row.get(0)?,
                provider: parse_provider(&row.get::<_, String>(1)?),
                instance_key: row.get(2)?,
                label: row.get(3)?,
                last_success_at: row.get(4)?,
            })
        })
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query accounts.", true))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to read accounts.", true))?;

    let mut root_stmt = conn
        .prepare(
            "SELECT r.id, r.workspace_id, r.display_path, r.depth,
                    (SELECT COUNT(*) FROM local_item li WHERE li.root_id = r.id AND li.detached_at IS NULL)
             FROM root r
             WHERE r.workspace_id = ?1 AND r.enabled = 1
             ORDER BY r.display_path ASC",
        )
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query roots.", true))?;
    let roots = root_stmt
        .query_map([active_ws_id], |row| {
            Ok(RootSummary {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                display_path: row.get(2)?,
                depth: row.get::<_, i64>(3)?.max(0) as u32,
                item_count: row.get::<_, i64>(4)?.max(0) as u32,
            })
        })
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query roots.", true))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to read roots.", true))?;

    let mut row_stmt = conn
        .prepare(
            "SELECT li.id, li.root_id, li.project_id, li.display_path, li.kind, li.trust,
                    o.status_json, o.scanned_at, o.last_error_message,
                    a.note, COALESCE(a.pinned, 0)
             FROM local_item li
             JOIN root r ON r.id = li.root_id
             LEFT JOIN observation o ON o.local_item_id = li.id
             LEFT JOIN annotation a ON a.target_kind = 'local_item' AND a.target_id = li.id
             WHERE r.workspace_id = ?1 AND r.enabled = 1 AND li.detached_at IS NULL
             ORDER BY li.display_path ASC",
        )
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query inventory.", true))?;

    let mut rows = Vec::new();
    let mut total_checkouts = 0u32;
    let mut needs_attention_count = 0u32;
    let mut plain_folders_count = 0u32;

    let mapped = row_stmt
        .query_map([active_ws_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, i64>(10)? != 0,
            ))
        })
        .map_err(|_| IpcError::new(IpcErrorCode::Internal, "Failed to query inventory.", true))?;

    for item in mapped.flatten() {
        let kind = parse_kind(&item.4);
        let trust = parse_trust(&item.5);
        let (status, last_commit_author, last_commit_subject, last_commit_epoch) =
            parse_observation_json(item.6.as_deref());
        let name = Path::new(&item.3)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| item.3.clone());
        let needs_attention = is_needs_attention(status.as_ref(), item.8.as_deref());

        if kind == LocalItemKind::Checkout {
            total_checkouts += 1;
        } else if kind == LocalItemKind::PlainFolder {
            plain_folders_count += 1;
        }
        if needs_attention {
            needs_attention_count += 1;
        }

        let dir_path = Path::new(&item.3);
        let meta = inspect_project_metadata(dir_path, last_commit_epoch);
        let remote_web_url = extract_origin_web_url(dir_path);

        let tag_ids = item_tags_map.remove(&item.0).unwrap_or_default();
        rows.push(InventoryRow {
            id: item.0,
            root_id: item.1,
            project_id: item.2,
            tag_ids,
            name,
            display_path: item.3,
            kind,
            trust,
            status,
            last_commit_author,
            last_commit_subject,
            last_commit_epoch,
            remote_web_url,
            scanned_at: item.7,
            last_error: item.8,
            needs_attention,
            note: item.9,
            pinned: item.10,
            version: meta.version,
            description: meta.description,
            category: meta.category,
            project_type: meta.project_type,
            lifecycle: meta.lifecycle,
            cadence: meta.cadence,
        });
    }

    Ok(DashboardSnapshot {
        active_workspace_id: active_ws_id.to_string(),
        workspaces,
        projects,
        tags,
        saved_views,
        accounts,
        roots,
        rows,
        total_checkouts,
        needs_attention_count,
        plain_folders_count,
    })
}

/// A provider account's stable identity (for the `account.principal_id` uniqueness constraint)
/// and a human-readable name (for the connection's display label).
struct VerifiedPrincipal {
    principal_id: String,
    display_name: String,
}

/// Verifies a token live against the provider's `/user` endpoint through the real
/// `spidergit-providers` adapters and HTTPS transport — never shells out to `curl.exe`, so the
/// token never crosses a shell command line or an external process's argv/environment.
fn verify_provider_token(
    kind: ProviderKind,
    base_url: &str,
    token: &str,
) -> Result<VerifiedPrincipal, IpcError> {
    use spidergit_providers::ProviderAdapter;
    use spidergit_providers::auth::{CredentialStore, InMemoryCredentialStore};
    use spidergit_providers::github::GitHubAdapter;
    use spidergit_providers::gitlab::GitLabAdapter;
    use spidergit_providers::http::{HttpTransport, validate_https_instance};
    use spidergit_providers::transport::ReqwestTransport;
    use std::sync::Arc;

    if matches!(kind, ProviderKind::Other) {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Unsupported provider type.",
            false,
        ));
    }

    let instance = validate_https_instance(base_url).map_err(|e| provider_error_to_ipc(&e))?;
    let transport: Arc<dyn HttpTransport> =
        Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
    let creds: Arc<dyn CredentialStore> = Arc::new(InMemoryCredentialStore::default());
    const PROBE_ACCOUNT: &str = "probe";
    creds
        .store_secret(PROBE_ACCOUNT, token)
        .map_err(|e| provider_error_to_ipc(&e))?;

    let principal = match kind {
        ProviderKind::Github => GitHubAdapter::new(instance, transport, creds).probe(PROBE_ACCOUNT),
        ProviderKind::Gitlab => GitLabAdapter::new(instance, transport, creds).probe(PROBE_ACCOUNT),
        ProviderKind::Other => unreachable!("rejected above"),
    }
    .map_err(|e| provider_error_to_ipc(&e))?;

    Ok(VerifiedPrincipal {
        principal_id: principal.principal_id,
        display_name: principal.display_name,
    })
}

pub(crate) fn provider_error_to_ipc(err: &spidergit_providers::ProviderError) -> IpcError {
    use spidergit_providers::ProviderError;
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

fn credentials_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("SpiderGit")
            .join("credentials");
    }
    std::env::temp_dir().join("SpiderGit").join("credentials")
}

/// In-memory stand-in for Windows DPAPI inside unit tests, so fixtures never depend on a
/// PowerShell helper that some CI runners refuse to load. The DPAPI round-trip test calls the
/// `_dpapi` functions below directly, so the real helper is still exercised on any machine that
/// has one.
#[cfg(test)]
mod test_credentials {
    use spidergit_providers::auth::InMemoryCredentialStore;
    use std::sync::OnceLock;

    static ACTIVE: OnceLock<InMemoryCredentialStore> = OnceLock::new();

    pub(super) fn activate() -> &'static InMemoryCredentialStore {
        ACTIVE.get_or_init(InMemoryCredentialStore::default)
    }

    pub(super) fn active() -> Option<&'static InMemoryCredentialStore> {
        ACTIVE.get()
    }
}

/// Puts a fixture token where `load_protected_token` will find it without touching DPAPI.
#[cfg(test)]
pub(crate) fn store_test_token(account_id: &str, token: &str) {
    use spidergit_providers::auth::CredentialStore;
    test_credentials::activate()
        .store_secret(account_id, token)
        .expect("store fixture token in memory");
}

pub(crate) fn store_protected_token(account_id: &str, token: &str) -> Result<(), IpcError> {
    #[cfg(test)]
    if test_credentials::active().is_some() {
        use spidergit_providers::auth::CredentialStore;
        return test_credentials::activate()
            .store_secret(account_id, token)
            .map_err(|e| provider_error_to_ipc(&e));
    }
    store_protected_token_dpapi(account_id, token)
}

/// The real Windows DPAPI path: encrypts with the current user's key through PowerShell and
/// writes the ciphertext beside the app's credentials.
fn store_protected_token_dpapi(account_id: &str, token: &str) -> Result<(), IpcError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let dir = credentials_dir();
    std::fs::create_dir_all(&dir).map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Could not initialize local credential storage.",
            true,
        )
    })?;
    let target = dir.join(format!("{account_id}.cred"));

    // Encrypt via Windows DPAPI (current user scope) with token passed on stdin
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "$t = [Console]::In.ReadToEnd().Trim(); if (-not $t) { exit 1 }; $s = ConvertTo-SecureString $t -AsPlainText -Force; ConvertFrom-SecureString $s",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Could not protect token using Windows DPAPI.",
            true,
        )
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(token.as_bytes());
    }
    let output = child.wait_with_output().map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Failed while encrypting provider token.",
            true,
        )
    })?;
    if !output.status.success() || output.stdout.is_empty() {
        // Carry the helper's own exit code and first stderr line: without them a failure here is
        // indistinguishable from a missing profile, a blocked helper or an empty write.
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .trim()
            .lines()
            .next()
            .unwrap_or("no stderr")
            .to_string();
        return Err(IpcError::new(
            IpcErrorCode::Internal,
            format!(
                "Failed to encrypt provider token with Windows DPAPI (helper exit {:?}, {} bytes on stdout, {reason}).",
                output.status.code(),
                output.stdout.len()
            ),
            true,
        ));
    }

    std::fs::write(&target, &output.stdout).map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Could not write encrypted provider credential.",
            true,
        )
    })
}

fn delete_protected_token(account_id: &str) -> Result<(), std::io::Error> {
    let target = credentials_dir().join(format!("{account_id}.cred"));
    if target.exists() {
        std::fs::remove_file(target)?;
    }
    Ok(())
}

/// Decrypts a token previously written by `store_protected_token`, symmetric with it (DPAPI
/// current-user scope via `ConvertTo-SecureString`/`SecureStringToBSTR`). Used by
/// `crate::publish::publish_repository` to authenticate against the provider when creating a
/// private remote.
pub(crate) fn load_protected_token(account_id: &str) -> Result<String, IpcError> {
    #[cfg(test)]
    if let Some(store) = test_credentials::active() {
        use spidergit_providers::auth::CredentialStore;
        return match store
            .load_secret(account_id)
            .map_err(|e| provider_error_to_ipc(&e))?
        {
            Some(token) => Ok(token),
            None => Err(IpcError::new(
                IpcErrorCode::Missing,
                "No stored credential found for this account.",
                false,
            )),
        };
    }
    load_protected_token_dpapi(account_id)
}

fn load_protected_token_dpapi(account_id: &str) -> Result<String, IpcError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let target = credentials_dir().join(format!("{account_id}.cred"));
    let protected = std::fs::read_to_string(&target).map_err(|_| {
        IpcError::new(
            IpcErrorCode::Missing,
            "No stored credential found for this account.",
            false,
        )
    })?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "$p = [Console]::In.ReadToEnd().Trim(); if (-not $p) { exit 1 }; $s = ConvertTo-SecureString $p; $ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($s); try { [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr) } finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr) }",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Could not launch Windows DPAPI decryption helper.",
            true,
        )
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(protected.as_bytes());
    }
    let output = child.wait_with_output().map_err(|_| {
        IpcError::new(
            IpcErrorCode::Internal,
            "Failed while decrypting provider token.",
            true,
        )
    })?;
    if !output.status.success() {
        return Err(IpcError::new(
            IpcErrorCode::Internal,
            "Failed to decrypt provider token with Windows DPAPI (it may belong to a different Windows user profile).",
            true,
        ));
    }

    let token = String::from_utf8(output.stdout)
        .map_err(|_| {
            IpcError::new(
                IpcErrorCode::Corrupt,
                "Decrypted token was not valid UTF-8.",
                false,
            )
        })?
        .trim()
        .to_string();
    if token.is_empty() {
        return Err(IpcError::new(
            IpcErrorCode::Corrupt,
            "Decrypted token was empty.",
            false,
        ));
    }
    Ok(token)
}

#[derive(Default)]
struct ProjectMeta {
    version: Option<String>,
    description: Option<String>,
    category: Option<String>,
    project_type: Option<String>,
    lifecycle: Option<String>,
    cadence: Option<String>,
}

fn read_capped_text(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut buf = String::new();
    file.take(max_bytes as u64).read_to_string(&mut buf).ok()?;
    Some(buf)
}

/// Upper bound in bytes for any single file read for secret review before a commit.
const SECRET_SCAN_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Reads a path's full byte content for secret review, denying by default rather than silently
/// treating the path as empty: refuses non-regular-file paths (directories, symlinks, special
/// files), unreadable paths, and files above `max_bytes` (a truncated read could hide a secret
/// past the cutoff and falsely report a clean scan).
fn read_capped_text_bytes(path: &Path, max_bytes: u64) -> std::io::Result<Vec<u8>> {
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    if metadata.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "file exceeds secret-review size limit",
        ));
    }
    std::fs::read(path)
}

fn extract_origin_web_url(dir: &Path) -> Option<String> {
    let config = read_capped_text(&dir.join(".git").join("config"), 16_384)?;
    let mut in_origin = false;
    for line in config.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_origin = trimmed.eq_ignore_ascii_case("[remote \"origin\"]");
            continue;
        }
        if in_origin
            && let Some(rest) = trimmed.strip_prefix("url")
            && let Some(raw) = rest.trim_start().strip_prefix('=')
        {
            return normalize_remote_to_https(raw.trim());
        }
    }
    None
}

/// Normalizes a `.git/config` remote URL (either the `git@host:path` SCP shorthand or a full
/// `https://` URL, optionally with embedded credentials) into a bare `https://host/path` web
/// link, using `url::Url` for structured parsing instead of manual string surgery — the SCP
/// shorthand isn't a valid URI on its own, so it's rewritten to `ssh://host/path` first and
/// parsed from there.
fn normalize_remote_to_https(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return None;
    }

    let parsed = if let Some(after_at) = trimmed.strip_prefix("git@") {
        let (host, path) = after_at.split_once(':')?;
        if host.is_empty() || path.is_empty() {
            return None;
        }
        url::Url::parse(&format!("ssh://{host}/{}", path.trim_start_matches('/'))).ok()?
    } else {
        url::Url::parse(trimmed).ok()?
    };

    if parsed.scheme() != "https" && parsed.scheme() != "ssh" {
        return None;
    }
    let host = parsed.host_str()?;
    let port_suffix = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
    // Trailing slash must be stripped before the `.git` suffix check, not after: a config value
    // ending in `.git/` otherwise never matches the suffix and keeps the `.git` in the output.
    let path = parsed.path().trim_end_matches('/').trim_end_matches(".git");
    if path.is_empty() {
        return None;
    }
    Some(format!("https://{host}{port_suffix}{path}"))
}

fn clean_desc(raw: &str) -> Option<String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut out = String::new();
    for ch in trimmed.chars().take(130) {
        out.push(ch);
    }
    if trimmed.chars().count() > 130 {
        out.push('…');
    }
    Some(out)
}

fn parse_toml_field(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val = after_eq.trim().trim_matches('"').trim_matches('\'').trim();
                if !val.is_empty() && !val.starts_with('{') {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn parse_readme_summary(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('!')
            || trimmed.starts_with('[')
            || trimmed.starts_with('<')
            || trimmed.starts_with("```")
            || trimmed.starts_with("---")
        {
            continue;
        }
        return clean_desc(trimmed);
    }
    None
}

fn inspect_project_metadata(dir: &Path, last_commit_epoch: Option<i64>) -> ProjectMeta {
    let mut meta = ProjectMeta::default();
    if !dir.is_dir() {
        return meta;
    }

    // 1. package.json (Web / JS / TS)
    if let Some(raw) = read_capped_text(&dir.join("package.json"), 16_384)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        meta.version = val
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        meta.description = val
            .get("description")
            .and_then(|v| v.as_str())
            .and_then(clean_desc);
        meta.category = Some("Web".to_string());
        let deps = val.get("dependencies").and_then(|d| d.as_object());
        let dev_deps = val.get("devDependencies").and_then(|d| d.as_object());
        let has_dep = |k: &str| {
            deps.is_some_and(|m| m.contains_key(k)) || dev_deps.is_some_and(|m| m.contains_key(k))
        };
        meta.project_type = Some(
            if has_dep("next") {
                "next-app"
            } else if has_dep("@tauri-apps/api") || has_dep("@tauri-apps/cli") {
                "desktop-app"
            } else if has_dep("react") || has_dep("vue") || has_dep("svelte") || has_dep("vite") {
                "web-app"
            } else if val.get("bin").is_some() {
                "cli"
            } else if has_dep("express") || has_dep("fastify") || has_dep("hono") {
                "api"
            } else {
                "library"
            }
            .to_string(),
        );
    }

    // 2. Cargo.toml (Rust)
    if meta.category.is_none()
        && let Some(raw) = read_capped_text(&dir.join("Cargo.toml"), 16_384)
    {
        meta.version = parse_toml_field(&raw, "version");
        meta.description = parse_toml_field(&raw, "description").and_then(|s| clean_desc(&s));
        meta.category = Some("Rust".to_string());
        meta.project_type = Some(
            if raw.contains("[workspace]") {
                "workspace"
            } else if dir.join("src").join("main.rs").exists() {
                "cli"
            } else {
                "library"
            }
            .to_string(),
        );
    }

    // 3. pyproject.toml / requirements.txt (Python)
    if meta.category.is_none() {
        if let Some(raw) = read_capped_text(&dir.join("pyproject.toml"), 16_384) {
            meta.version = parse_toml_field(&raw, "version");
            meta.description = parse_toml_field(&raw, "description").and_then(|s| clean_desc(&s));
            meta.category = Some("Python".to_string());
            meta.project_type = Some("python-app".to_string());
        } else if dir.join("requirements.txt").exists() {
            meta.category = Some("Python".to_string());
            meta.project_type = Some("python-app".to_string());
        }
    }

    // 4. pubspec.yaml (Flutter / Dart)
    if meta.category.is_none()
        && let Some(raw) = read_capped_text(&dir.join("pubspec.yaml"), 8_192)
    {
        for line in raw.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("version:") {
                let cleaned = v.trim().split('+').next().unwrap_or("").trim();
                if !cleaned.is_empty() {
                    meta.version = Some(cleaned.to_string());
                }
            } else if let Some(d) = t.strip_prefix("description:") {
                meta.description = clean_desc(d.trim().trim_matches('"').trim_matches('\''));
            }
        }
        meta.category = Some("Mobile".to_string());
        meta.project_type = Some("flutter-app".to_string());
    }

    // 5. go.mod (Go)
    if meta.category.is_none() && dir.join("go.mod").exists() {
        meta.category = Some("Go".to_string());
        meta.project_type = Some("go-service".to_string());
    }

    // 6. Infrastructure / Docker / Terraform / Docs fallback
    if meta.category.is_none() {
        if dir.join("Dockerfile").exists() || dir.join("docker-compose.yml").exists() {
            meta.category = Some("Infrastructure".to_string());
            meta.project_type = Some("docker".to_string());
        } else if dir.join("index.html").exists() {
            meta.category = Some("Web".to_string());
            meta.project_type = Some("static-site".to_string());
        } else if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten().take(24) {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with(".csproj") || name.ends_with(".sln") {
                    meta.category = Some(".NET".to_string());
                    meta.project_type = Some("dotnet-app".to_string());
                    break;
                } else if name.ends_with(".ps1") {
                    meta.category = Some("Utilities".to_string());
                    meta.project_type = Some("powershell-script".to_string());
                    break;
                } else if name.ends_with(".tf") {
                    meta.category = Some("Infrastructure".to_string());
                    meta.project_type = Some("terraform".to_string());
                    break;
                }
            }
        }
    }

    // 7. README.md description fallback
    if meta.description.is_none() {
        for readme in ["README.md", "readme.md", "Readme.md"] {
            if let Some(raw) = read_capped_text(&dir.join(readme), 4_096)
                && let Some(summary) = parse_readme_summary(&raw)
            {
                meta.description = Some(summary);
                break;
            }
        }
    }

    // 8. Lifecycle & Update Cadence derived from version + last commit recency
    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if let Some(commit_ts) = last_commit_epoch
        && commit_ts > 0
        && now_epoch >= commit_ts
    {
        let age_days = (now_epoch - commit_ts) / 86_400;
        meta.cadence = Some(
            if age_days <= 2 {
                "daily"
            } else if age_days <= 14 {
                "weekly"
            } else {
                "monthly"
            }
            .to_string(),
        );
        let is_pre_one = meta.version.as_deref().is_some_and(|v| v.starts_with("0."));
        meta.lifecycle = Some(
            if is_pre_one {
                "experimental"
            } else if age_days <= 30 {
                "active"
            } else {
                "maintenance"
            }
            .to_string(),
        );
    } else if meta.version.as_deref().is_some_and(|v| v.starts_with("0.")) {
        meta.lifecycle = Some("experimental".to_string());
    }

    meta
}

/// How much unified-diff text a commit preview carries. A selection can be enormous; the review
/// only has to be enough to recognise what is about to be committed, so it is bounded and says so.
const COMMIT_PREVIEW_DIFF_CAP: usize = 200_000;

/// Renders one file Git has never seen as a new-file hunk. `git diff HEAD` cannot show a path that
/// is not in HEAD at all, so without this a first commit would preview as empty.
fn append_new_file_diff(text: &mut String, dir: &std::path::Path, path: &str) {
    let bytes = std::fs::read(dir.join(path)).unwrap_or_default();
    if bytes.iter().take(8_000).any(|b| *b == 0) {
        text.push_str(&format!(
            "diff --git a/{path} b/{path}\nnew file mode 100644\nBinary files /dev/null and b/{path} differ\n"
        ));
        return;
    }
    let content = String::from_utf8_lossy(&bytes);
    text.push_str(&format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n"
    ));
    if content.is_empty() {
        return;
    }
    let line_count = content.lines().count();
    text.push_str(&format!("@@ -0,0 +1,{line_count} @@\n"));
    for line in content.lines() {
        text.push('+');
        text.push_str(line);
        text.push('\n');
    }
}

/// The diff a commit of `paths` would record: `git diff HEAD --` for everything Git already
/// tracks, plus a synthesized new-file hunk for each untracked path in the selection. Read-only;
/// it changes neither the index nor the working tree.
fn build_commit_preview_diff(
    git_bin: &std::path::Path,
    dir: &std::path::Path,
    paths: &[String],
    entries: &[spidergit_domain::StatusFileEntry],
    cfg: &RunConfig,
    cancel: &CancelToken,
) -> Result<(String, bool), IpcError> {
    let mut args: Vec<String> = vec![
        "-c".to_string(),
        "core.quotepath=false".to_string(),
        "diff".to_string(),
        "HEAD".to_string(),
        "--".to_string(),
    ];
    args.extend(paths.iter().cloned());
    let out =
        run_process_bounded(git_bin, &args, dir, cfg, cancel).map_err(|e| e.to_ipc_error())?;
    if out.exit_code != Some(0) {
        return Err(IpcError::new(
            IpcErrorCode::Internal,
            "Could not read the diff for this selection; nothing was committed.",
            true,
        ));
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut truncated = out.stdout_truncated;

    for entry in entries.iter().filter(|e| e.untracked) {
        if paths.iter().any(|p| p == &entry.path) {
            append_new_file_diff(&mut text, dir, &entry.path);
        }
    }

    if text.len() > COMMIT_PREVIEW_DIFF_CAP {
        let mut cut = COMMIT_PREVIEW_DIFF_CAP;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        truncated = true;
    }
    Ok((text, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-dashboard-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn init_repo_with_one_commit(repo: &Path) {
        std::fs::create_dir_all(repo).expect("create repo dir");
        let run_git = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success(), "git {args:?} failed");
        };
        run_git(&["init", "-b", "main"]);
        std::fs::write(repo.join("hello.txt"), "hi\n").expect("write fixture file");
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "first"]);
    }

    /// Regression test for the scheduler-routed, lock-released rewrite of `refresh_all` and
    /// `fetch_all`: registers 3 real on-disk checkouts directly in the catalog (bypassing
    /// discovery, which is out of scope here), then drives both batch paths through
    /// `std::thread::scope` + `OperationScheduler` exactly as the Tauri commands do, and checks
    /// every item is observed with no panic, deadlock, or lost update.
    #[test]
    fn refresh_all_and_fetch_all_persist_every_item_with_no_deadlock() {
        let root = temp_dir("batch-root");
        let service = LocalInventoryService::open_in_memory().expect("open service");

        let item_ids: Vec<String> = {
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
            (0..3)
                .map(|i| {
                    let repo = root.join(format!("repo-{i}"));
                    init_repo_with_one_commit(&repo);
                    catalog
                        .upsert_local_item(
                            &root_id,
                            None,
                            &repo.to_string_lossy(),
                            &repo.to_string_lossy(),
                            None,
                            LocalItemKind::Checkout,
                            TrustState::Trusted,
                            1,
                        )
                        .expect("register local item")
                })
                .collect()
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let snapshot = service
            .refresh_all(&scheduler, &cancel)
            .expect("refresh_all succeeds");
        assert_eq!(snapshot.rows.len(), 3, "all 3 items must appear");
        for id in &item_ids {
            assert!(
                snapshot.rows.iter().any(|r| &r.id == id),
                "missing refreshed item {id}"
            );
        }

        let snapshot = service
            .fetch_all(&scheduler, &cancel)
            .expect("fetch_all succeeds");
        assert_eq!(snapshot.rows.len(), 3, "all 3 items must still appear");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Regression test for plan 18.2's actual deliverable: `get_weekly_activity_report` gathers
    /// real commit logs from trusted checkouts and feeds them through the tested
    /// `report::build_weekly_report`, rather than the shipped `ActivityView.tsx` reimplementing
    /// the concept in TypeScript against a different, coarser data shape.
    #[test]
    fn get_weekly_activity_report_counts_real_commits_from_trusted_checkouts() {
        let root = temp_dir("weekly-report-root");
        let service = LocalInventoryService::open_in_memory().expect("open service");

        {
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
            for i in 0..2 {
                let repo = root.join(format!("repo-{i}"));
                init_repo_with_one_commit(&repo);
                catalog
                    .upsert_local_item(
                        &root_id,
                        None,
                        &repo.to_string_lossy(),
                        &repo.to_string_lossy(),
                        None,
                        LocalItemKind::Checkout,
                        TrustState::Trusted,
                        1,
                    )
                    .expect("register local item");
            }
        }

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let report = service
            .get_weekly_activity_report(&scheduler, &cancel)
            .expect("weekly report succeeds");

        assert!(!report.incomplete);
        assert_eq!(
            report.repos.len(),
            2,
            "both repos' single commit falls in the 7-day window"
        );
        for repo in &report.repos {
            assert_eq!(repo.commits_in_window, 1);
            assert!(!repo.inactive_over_30_days);
            assert!(repo.last_commit_epoch.is_some());
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn get_weekly_activity_report_separates_unborn_zero_activity_from_ahead_and_upstream() {
        // 18.2's "separate no upstream from ahead" and "no activity and unknown history differ":
        // an unborn repo (genuinely zero commits, a known state) must still appear in `repos`
        // with zero commits, and a repo that's ahead of a real upstream must report that
        // distinctly from one with no upstream at all.
        let root = temp_dir("weekly-report-separations");
        let service = LocalInventoryService::open_in_memory().expect("open service");

        let normal_repo = root.join("repo-normal");
        init_repo_with_one_commit(&normal_repo);

        let unborn_repo = root.join("repo-unborn");
        std::fs::create_dir_all(&unborn_repo).expect("create unborn repo dir");
        let st = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(&unborn_repo)
            .status()
            .expect("git init");
        assert!(st.success());

        let ahead_repo = root.join("repo-ahead");
        init_repo_with_one_commit(&ahead_repo);
        let bare_remote = root.join("remote.git");
        let st = Command::new("git")
            .args(["init", "--bare", "-b", "main"])
            .arg(&bare_remote)
            .status()
            .expect("git init --bare");
        assert!(st.success());
        let run_git_ahead = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(&ahead_repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success());
        };
        run_git_ahead(&["remote", "add", "origin", &bare_remote.to_string_lossy()]);
        run_git_ahead(&["push", "-u", "origin", "main"]);
        std::fs::write(ahead_repo.join("second.txt"), "more\n").expect("write second file");
        run_git_ahead(&["add", "second.txt"]);
        run_git_ahead(&["commit", "-m", "ahead by one"]);

        {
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
            for repo in [&normal_repo, &unborn_repo, &ahead_repo] {
                catalog
                    .upsert_local_item(
                        &root_id,
                        None,
                        &repo.to_string_lossy(),
                        &repo.to_string_lossy(),
                        None,
                        LocalItemKind::Checkout,
                        TrustState::Trusted,
                        1,
                    )
                    .expect("register local item");
            }
        }

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        // Populate the observation table (ahead/upstream/unborn) the report reads from.
        service
            .refresh_all(&scheduler, &cancel)
            .expect("refresh succeeds");

        let report = service
            .get_weekly_activity_report(&scheduler, &cancel)
            .expect("weekly report succeeds");

        assert_eq!(
            report.repos.len(),
            3,
            "the unborn repo must appear, not be silently dropped"
        );
        assert!(report.unavailable_checkouts.is_empty());

        let normal = report
            .repos
            .iter()
            .find(|r| r.repo_label == "repo-normal")
            .expect("normal repo present");
        assert_eq!(normal.commits_in_window, 1);
        assert!(!normal.has_upstream);
        assert_eq!(normal.ahead_count, 0);

        let unborn = report
            .repos
            .iter()
            .find(|r| r.repo_label == "repo-unborn")
            .expect("unborn repo present, not dropped");
        assert_eq!(unborn.commits_in_window, 0);
        assert_eq!(unborn.last_commit_epoch, None);
        assert!(unborn.inactive_over_30_days);
        assert!(!unborn.has_upstream);

        let ahead = report
            .repos
            .iter()
            .find(|r| r.repo_label == "repo-ahead")
            .expect("ahead repo present");
        assert!(ahead.has_upstream);
        assert_eq!(ahead.ahead_count, 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 18.2's "Reproduce" item, shallow-history case: a real `git clone --depth 1` leaves a real
    /// `.git/shallow`, and its `git log` is genuine but stops at the fetch boundary. The report
    /// must name that checkout in `truncated_checkouts` and mark itself `incomplete` instead of
    /// presenting the truncated log as a complete history, while still keeping its roster entry
    /// (unlike a checkout whose history could not be read at all).
    #[test]
    fn get_weekly_activity_report_names_a_shallow_checkout_as_truncated() {
        let root = temp_dir("weekly-report-shallow-root");
        let staging = temp_dir("weekly-report-shallow-src");
        let service = LocalInventoryService::open_in_memory().expect("open service");

        // Two commits in a source repo, published to a bare repo, so a depth-1 clone is possible.
        let source_repo = staging.join("source");
        init_repo_with_one_commit(&source_repo);
        let run_git_source = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(&source_repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success(), "git {args:?} failed");
        };
        std::fs::write(source_repo.join("second.txt"), "more\n").expect("write second file");
        run_git_source(&["add", "second.txt"]);
        run_git_source(&["commit", "-m", "second commit"]);

        let bare_remote = staging.join("remote.git");
        let st = Command::new("git")
            .args(["init", "--bare", "-b", "main"])
            .arg(&bare_remote)
            .status()
            .expect("git init --bare");
        assert!(st.success());
        run_git_source(&["remote", "add", "origin", &bare_remote.to_string_lossy()]);
        run_git_source(&["push", "origin", "main"]);

        // The shallow checkout itself: one commit of history, a real `.git/shallow` file.
        let shallow_repo = root.join("repo-shallow");
        let remote_url = format!(
            "file://{}",
            bare_remote.to_string_lossy().replace('\\', "/")
        );
        let st = Command::new("git")
            .args([
                "clone",
                "--depth",
                "1",
                &remote_url,
                &shallow_repo.to_string_lossy(),
            ])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .expect("git clone --depth 1");
        assert!(st.success(), "shallow clone must succeed");
        assert!(
            shallow_repo.join(".git").join("shallow").exists(),
            "the fixture must really be shallow"
        );

        {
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
                    &shallow_repo.to_string_lossy(),
                    &shallow_repo.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register local item");
        }

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        service
            .refresh_all(&scheduler, &cancel)
            .expect("refresh succeeds");

        let report = service
            .get_weekly_activity_report(&scheduler, &cancel)
            .expect("weekly report succeeds");

        assert_eq!(
            report.truncated_checkouts.len(),
            1,
            "the shallow checkout must be named as truncated, not silently complete"
        );
        assert!(
            report.incomplete,
            "truncated history must mark the report incomplete"
        );
        assert_eq!(
            report.repos.len(),
            1,
            "a shallow checkout keeps its roster entry, unlike an unreadable one"
        );
        assert!(report.unavailable_checkouts.is_empty());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&staging);
    }

    fn register_checkout(service: &LocalInventoryService, root: &Path, repo: &Path) -> String {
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
                &repo.to_string_lossy(),
                &repo.to_string_lossy(),
                None,
                LocalItemKind::Checkout,
                TrustState::Trusted,
                1,
            )
            .expect("register local item")
    }

    /// The open-at-line path is fed by ripgrep output, so it must refuse anything that would
    /// leave the checkout before any launcher is spawned.
    #[test]
    fn open_search_result_rejects_paths_that_escape_the_checkout() {
        let root = temp_dir("open-search-result-paths");
        let repo = root.join("repo");
        init_repo_with_one_commit(&repo);
        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_checkout(&service, &root, &repo);

        for bad in [
            "../escape.txt",
            "..\\escape.txt",
            "C:\\Windows\\win.ini",
            "",
            "sub/../../escape.txt",
        ] {
            let err = service
                .open_search_result(&item_id, bad, 1)
                .expect_err("an escaping path must be rejected");
            assert_eq!(err.code, IpcErrorCode::InvalidInput, "path {bad:?}");
        }

        let err = service
            .open_search_result(&item_id, "hello.txt", 0)
            .expect_err("line 0 must be rejected");
        assert_eq!(err.code, IpcErrorCode::InvalidInput);

        let err = service
            .open_search_result(&item_id, "missing.txt", 1)
            .expect_err("a file that is not there must be rejected");
        assert_eq!(err.code, IpcErrorCode::Missing);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Proves the happy path gets all the way to spawning the configured template: a template
    /// naming an executable that does not exist can only fail at the spawn, which is exactly the
    /// `unavailable` error, while a template missing `{line}` is refused before it is ever saved.
    #[test]
    fn open_search_result_uses_the_configured_goto_template() {
        let root = temp_dir("open-search-result-launch");
        let repo = root.join("repo");
        init_repo_with_one_commit(&repo);
        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = register_checkout(&service, &root, &repo);

        service
            .save_launcher_settings(
                DEFAULT_IDE_TEMPLATE,
                DEFAULT_TERMINAL_TEMPLATE,
                DEFAULT_EXPLORER_TEMPLATE,
                "spidergit-no-such-editor-xyz {file}:{line}",
            )
            .expect("save launcher settings");

        let err = service
            .open_search_result(&item_id, "hello.txt", 1)
            .expect_err("the fixture editor does not exist");
        assert_eq!(err.code, IpcErrorCode::Unavailable);

        let err = service
            .save_launcher_settings(
                DEFAULT_IDE_TEMPLATE,
                DEFAULT_TERMINAL_TEMPLATE,
                DEFAULT_EXPLORER_TEMPLATE,
                "spidergit-no-such-editor-xyz {file}",
            )
            .expect_err("a goto template without {line} must be rejected");
        assert_eq!(err.code, IpcErrorCode::InvalidInput);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Plan 15.1's preview step: reports the branch, the ignore-template gap against an existing
    /// `.gitignore`, and the file count, and initializes nothing.
    #[test]
    fn preview_initialize_plain_folder_reports_branch_gitignore_and_file_count() {
        let root = temp_dir("init-preview");
        let folder = root.join("plain-app");
        std::fs::create_dir_all(&folder).expect("create folder");
        std::fs::write(folder.join("index.js"), "console.log(1)\n").expect("write file");
        std::fs::write(folder.join(".gitignore"), "custom-rule/\n.env\n").expect("write gitignore");
        let service = LocalInventoryService::open_in_memory().expect("open service");

        let item_id = {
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
                    TrustState::Trusted,
                    1,
                )
                .expect("register local item")
        };

        let preview = service
            .preview_initialize_plain_folder(&item_id, spidergit_domain::ManifestKind::Node)
            .expect("preview");

        assert_eq!(preview.branch, "main");
        assert!(!preview.already_initialized);
        assert!(preview.gitignore_exists);
        assert_eq!(
            preview.gitignore_missing_lines,
            vec![
                "node_modules/".to_string(),
                "dist/".to_string(),
                ".env.local".to_string(),
                "*.log".to_string()
            ]
        );
        assert_eq!(preview.file_count, 2, "index.js and .gitignore");
        assert!(!preview.file_count_capped);
        assert!(
            !folder.join(".git").exists(),
            "a preview must not initialize anything"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// `load_protected_token` is the half of the DPAPI credential path that was previously
    /// missing entirely (a token could be encrypted and stored but never read back). This proves
    /// the full round trip: store, load back the exact plaintext, delete, then confirm load fails
    /// cleanly rather than returning stale or corrupted data.
    #[test]
    fn protected_token_store_load_delete_round_trip() {
        let account_id = format!(
            "test-roundtrip-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let token = "ghp_example_test_token_1234567890";

        if let Err(err) = store_protected_token_dpapi(&account_id, token) {
            println!(
                "SKIP protected_token_store_load_delete_round_trip: this machine's PowerShell cannot run the DPAPI helper ({}).",
                err.safe_message
            );
            return;
        }
        let loaded = load_protected_token_dpapi(&account_id).expect("load token");
        assert_eq!(loaded, token);

        delete_protected_token(&account_id).expect("delete token");
        let err = load_protected_token_dpapi(&account_id).unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Missing);
    }

    #[test]
    fn normalize_remote_to_https_handles_scp_shorthand_https_and_ports_and_rejects_insecure() {
        assert_eq!(
            normalize_remote_to_https("git@github.com:owner/repo.git"),
            Some("https://github.com/owner/repo".to_string())
        );
        assert_eq!(
            normalize_remote_to_https("https://user:token@gitlab.example.com/group/repo.git"),
            Some("https://gitlab.example.com/group/repo".to_string())
        );
        assert_eq!(
            normalize_remote_to_https("https://git.internal:8443/team/project.git/"),
            Some("https://git.internal:8443/team/project".to_string())
        );
        assert_eq!(
            normalize_remote_to_https("http://insecure.example.com/x.git"),
            None
        );
        assert_eq!(normalize_remote_to_https(""), None);
        assert_eq!(normalize_remote_to_https("not a url at all"), None);
        assert_eq!(normalize_remote_to_https("git@host:"), None);
    }

    fn run_git_in(repo: &Path, args: &[&str]) {
        let st = Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .status()
            .expect("git cmd");
        assert!(st.success(), "git {args:?} failed");
    }

    fn setup_single_checkout_service(root: &Path) -> (LocalInventoryService, String) {
        init_repo_with_one_commit(root);
        // A CI runner has no global git identity. Give the fixture repository its own so the
        // commits the application makes are attributable to the fixture, not to the host.
        run_git_in(root, &["config", "user.name", "Rhiza Fixture"]);
        run_git_in(root, &["config", "user.email", "fixture@example.invalid"]);
        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = {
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
                    &root.to_string_lossy(),
                    &root.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register local item")
        };
        (service, item_id)
    }

    /// Full round trip of the review gate added to close the gap recorded in
    /// `docs/evidence/14.md`: a preview must be reviewed and confirmed, and the commit it
    /// produces is real (verified via `git log`), not a no-op.
    #[test]
    fn preview_then_confirm_commit_round_trip_actually_commits() {
        let root = temp_dir("review-happy-path");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("new.txt"), "content\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let preview = service
            .preview_commit(
                &item_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview succeeds");

        service
            .confirm_commit(
                &item_id,
                &preview.review_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("confirm succeeds");

        let log = Command::new("git")
            .args(["log", "--oneline", "-1"])
            .current_dir(&root)
            .output()
            .expect("git log");
        assert!(String::from_utf8_lossy(&log.stdout).contains("add new file"));

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Plan 14's diff-preview UI needs the change set itself, not just the file list: the review
    /// must show what would be committed, including a file Git has never seen.
    #[test]
    fn preview_commit_carries_the_diff_it_would_commit() {
        let root = temp_dir("commit-diff");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("hello.txt"), "hi\nthere\n").expect("edit tracked file");
        std::fs::write(root.join("fresh.txt"), "brand new\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let preview = service
            .preview_commit(
                &item_id,
                &["hello.txt".to_string(), "fresh.txt".to_string()],
                "add fresh",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview");

        assert!(
            !preview.diff_truncated,
            "a two-file diff is well under the cap"
        );
        assert!(
            preview.diff.contains("+there"),
            "the tracked edit must appear as an added line: {}",
            preview.diff
        );
        assert!(
            preview.diff.contains("new file mode"),
            "a never-committed file must preview as a new file: {}",
            preview.diff
        );
        assert!(
            preview.diff.contains("+brand new"),
            "the new file's content must be in the preview"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_commit_rejects_unrelated_staged_and_partially_staged_files() {
        let root = temp_dir("review-conflicts");
        let (service, item_id) = setup_single_checkout_service(&root);

        // Unrelated staged content: staged but not part of this selection.
        std::fs::write(root.join("unrelated.txt"), "x\n").expect("write");
        run_git_in(&root, &["add", "unrelated.txt"]);

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let err = service
            .preview_commit(
                &item_id,
                &["selected.txt".to_string()],
                "msg",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Denied);
        assert!(err.safe_message.contains("outside this selection"));

        run_git_in(&root, &["reset"]);

        // Partially staged: same file has both staged and unstaged changes.
        std::fs::write(root.join("hello.txt"), "staged change\n").expect("write");
        run_git_in(&root, &["add", "hello.txt"]);
        std::fs::write(root.join("hello.txt"), "staged change\nplus unstaged\n")
            .expect("write more");

        let err = service
            .preview_commit(
                &item_id,
                &["hello.txt".to_string()],
                "msg",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Denied);
        assert!(err.safe_message.contains("both staged and unstaged"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn confirm_commit_rejects_a_stale_review_after_head_changes() {
        let root = temp_dir("review-stale");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("new.txt"), "content\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let preview = service
            .preview_commit(
                &item_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview succeeds");

        // HEAD moves out from under the review (e.g. another process committed in the meantime).
        std::fs::write(root.join("sneaky.txt"), "x\n").expect("write");
        run_git_in(&root, &["add", "sneaky.txt"]);
        run_git_in(&root, &["commit", "-m", "unrelated external commit"]);

        let err = service
            .confirm_commit(
                &item_id,
                &preview.review_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::StaleReview);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn confirm_commit_rejects_a_stale_review_when_a_selected_unstaged_file_is_edited_again() {
        // 14.2's "bind ... selected file fingerprints": `index_tree` alone can't see this, since
        // `new.txt` isn't staged yet at preview time — only `selected_files_digest` can.
        let root = temp_dir("review-edited-selection");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("new.txt"), "content\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let preview = service
            .preview_commit(
                &item_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview succeeds");

        // Edited again after preview, before confirm — HEAD and the index are both untouched, so
        // only the per-file digest can catch this.
        std::fs::write(root.join("new.txt"), "edited content\n").expect("edit after preview");

        let err = service
            .confirm_commit(
                &item_id,
                &preview.review_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::StaleReview);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn confirm_commit_rejects_a_stale_review_when_git_identity_changes() {
        // 14.2's "bind author ...": a change of configured Git identity between preview and
        // confirm would otherwise silently change who the resulting commit is authored as.
        let root = temp_dir("review-identity-change");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("new.txt"), "content\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let preview = service
            .preview_commit(
                &item_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview succeeds");

        run_git_in(
            &root,
            &["config", "user.email", "someone-else@example.invalid"],
        );

        let err = service
            .confirm_commit(
                &item_id,
                &preview.review_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::StaleReview);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn confirm_commit_rejects_a_stale_review_when_the_branch_is_renamed() {
        // 14.2's "bind ... branch": `git branch -m` renames the current branch without moving
        // HEAD at all, so `head_oid` alone would miss it.
        let root = temp_dir("review-branch-rename");
        let (service, item_id) = setup_single_checkout_service(&root);
        std::fs::write(root.join("new.txt"), "content\n").expect("write new file");

        let review_store = ReviewStore::default();
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        let preview = service
            .preview_commit(
                &item_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .expect("preview succeeds");

        run_git_in(&root, &["branch", "-m", "renamed-branch"]);

        let err = service
            .confirm_commit(
                &item_id,
                &preview.review_id,
                &["new.txt".to_string()],
                "add new file",
                &review_store,
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::StaleReview);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn push_history_scan_catches_a_secret_introduced_then_removed_in_a_later_commit() {
        // Matches plan 14.3's named scenario exactly: a secret in an early outgoing commit,
        // removed in the next. A plain `git diff` of the net range would show no change for
        // that content; `git log -p` (per-commit patches) still catches it.
        let root = temp_dir("push-history-scan");
        init_repo_with_one_commit(&root);
        std::fs::write(
            root.join("config.txt"),
            "token=ghp_abcdefghijklmnopqrstuvwxyz0123456789\n",
        )
        .expect("write secret");
        run_git_in(&root, &["add", "config.txt"]);
        run_git_in(&root, &["commit", "-m", "add config with secret"]);
        std::fs::write(root.join("config.txt"), "token=REDACTED\n").expect("remove secret");
        run_git_in(&root, &["add", "config.txt"]);
        run_git_in(&root, &["commit", "-m", "redact secret"]);

        let git_bin = resolve_trusted_git(&root, None).expect("resolve git");
        let cfg = RunConfig::default();
        let cancel = CancelToken::new();
        let finding = scan_outgoing_history_for_secrets(&git_bin, &root, &cfg, &cancel)
            .expect("scan succeeds")
            .expect("secret is found in history even though the net diff has none");
        assert_eq!(finding.rule, "github_pat");

        let _ = std::fs::remove_dir_all(&root);
    }

    fn init_bare_remote(path: &Path) {
        let st = Command::new("git")
            .args(["init", "--bare", "-b", "main"])
            .arg(path)
            .status()
            .expect("git init --bare");
        assert!(st.success(), "git init --bare failed");
    }

    fn bare_ref_oid(bare: &Path, branch: &str) -> Option<String> {
        let out = Command::new("git")
            .args([
                "--git-dir".to_string(),
                bare.to_string_lossy().into_owned(),
                "rev-parse".to_string(),
                "--verify".to_string(),
                "-q".to_string(),
                format!("refs/heads/{branch}"),
            ])
            .output()
            .expect("git rev-parse on bare remote");
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    #[test]
    fn push_current_branch_resolves_explicit_target_and_verifies_remote_after_success() {
        // 14.3's "resolve exact push URL, old remote OID, source OID and destination ref" and
        // "verify remote ... on success" — the common case where an upstream is already set.
        let base = temp_dir("push-explicit-target");
        let root = base.join("work");
        init_repo_with_one_commit(&root);
        let bare = base.join("remote.git");
        init_bare_remote(&bare);
        run_git_in(&root, &["remote", "add", "origin", &bare.to_string_lossy()]);
        run_git_in(&root, &["push", "-u", "origin", "main"]);

        std::fs::write(root.join("second.txt"), "more\n").expect("write second file");
        run_git_in(&root, &["add", "second.txt"]);
        run_git_in(&root, &["commit", "-m", "second commit"]);

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = {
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
                    &root.to_string_lossy(),
                    &root.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register item")
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        service
            .push_current_branch(&item_id, &scheduler, &cancel)
            .expect("push succeeds");

        let local_head = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&root)
            .output()
            .expect("rev-parse HEAD");
        let local_head_oid = String::from_utf8_lossy(&local_head.stdout)
            .trim()
            .to_string();
        assert_eq!(
            bare_ref_oid(&bare, "main"),
            Some(local_head_oid),
            "the remote's main ref must actually have moved to the pushed commit"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn push_current_branch_sets_tracking_after_a_successful_first_publication() {
        // 14.3's "set tracking only on success" for the no-upstream-yet case: a remote was added
        // manually (not via `publish_repository`'s own `-u` push), so there's no upstream
        // configured — the single-remote fallback must still find it, push, and only then set
        // tracking.
        let base = temp_dir("push-first-publish");
        let root = base.join("work");
        init_repo_with_one_commit(&root);
        let bare = base.join("remote.git");
        init_bare_remote(&bare);
        run_git_in(&root, &["remote", "add", "origin", &bare.to_string_lossy()]);

        let upstream_before = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
            .current_dir(&root)
            .output()
            .expect("check upstream before");
        assert!(
            !upstream_before.status.success(),
            "no upstream should be configured yet"
        );

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let item_id = {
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
                    &root.to_string_lossy(),
                    &root.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register item")
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        service
            .push_current_branch(&item_id, &scheduler, &cancel)
            .expect("first-publication push succeeds");

        let upstream_after = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
            .current_dir(&root)
            .output()
            .expect("check upstream after");
        assert!(
            upstream_after.status.success(),
            "tracking must be set after a successful first-publication push"
        );
        assert_eq!(
            String::from_utf8_lossy(&upstream_after.stdout).trim(),
            "origin/main"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn workspace_crud_persistence_root_move_and_project_grouping() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let base =
            std::env::temp_dir().join(format!("spidergit-ws-mgmt-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&base).expect("create temp dir");
        let db_path = base.join("catalog.sqlite");

        let (default_ws_id, work_ws_id) = {
            let service = LocalInventoryService::open(&db_path).expect("open db");
            let initial = service.get_snapshot().expect("initial snapshot");
            assert_eq!(initial.workspaces.len(), 1);
            let default_ws = initial.active_workspace_id.clone();

            // Cannot delete the last remaining workspace
            let err = service
                .delete_workspace(&default_ws)
                .expect_err("last workspace cannot be deleted");
            assert_eq!(err.code, IpcErrorCode::InvalidInput);

            // Create a second workspace (auto-switches & persists)
            let after_create = service
                .create_workspace("Work", Some("Dev <dev@work.example>"))
                .expect("create work");
            assert_eq!(after_create.workspaces.len(), 2);
            let work_ws = after_create.active_workspace_id.clone();
            assert_ne!(work_ws, default_ws);

            // Update workspace name and identity
            let after_update = service
                .update_workspace(&work_ws, "Client Work", Some("Client <me@client.example>"))
                .expect("update work");
            let updated_ws = after_update
                .workspaces
                .iter()
                .find(|w| w.id == work_ws)
                .expect("work ws present");
            assert_eq!(updated_ws.label, "Client Work");
            assert_eq!(
                updated_ws.identity_ref.as_deref(),
                Some("Client <me@client.example>")
            );

            (default_ws, work_ws)
        };

        // Reopen service from disk: active workspace must persist across restart!
        let service = LocalInventoryService::open(&db_path).expect("reopen db");
        let reopened = service.get_snapshot().expect("reopened snapshot");
        assert_eq!(reopened.active_workspace_id, work_ws_id);

        // Register a root and item in Work workspace, then assign to a project
        let (root_id, item_id) = {
            let catalog = service.catalog.lock().expect("lock");
            let root_id = catalog
                .register_root(&work_ws_id, "c:/work", "C:\\Work", "vol-1", 2)
                .expect("register root");
            let item_id = catalog
                .upsert_local_item(
                    &root_id,
                    None,
                    "C:\\Work\\app",
                    "c:/work/app",
                    Some("c:/work/app/.git"),
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("insert item");
            (root_id, item_id)
        };

        // Project CRUD & assignment
        let snap = service
            .create_project("Core Platform")
            .expect("create proj");
        assert_eq!(snap.projects.len(), 1);
        let proj_id = snap.projects[0].id.clone();

        let snap = service
            .assign_item_to_project(&item_id, Some(&proj_id))
            .expect("assign item");
        assert_eq!(snap.projects[0].item_count, 1);
        assert_eq!(snap.rows[0].project_id.as_deref(), Some(proj_id.as_str()));

        let snap = service
            .rename_project(&proj_id, "Flagship Platform")
            .expect("rename proj");
        assert_eq!(snap.projects[0].label, "Flagship Platform");

        let snap = service
            .set_project_archived(&proj_id, true)
            .expect("archive proj");
        assert!(snap.projects[0].archived);

        let snap = service
            .set_project_archived(&proj_id, false)
            .expect("restore proj");
        assert!(!snap.projects[0].archived);

        // Move root to default workspace
        let snap = service
            .move_root_to_workspace(&root_id, &default_ws_id)
            .expect("move root");
        assert!(snap.roots.is_empty());
        assert!(snap.rows.is_empty());

        let snap = service
            .switch_workspace(&default_ws_id)
            .expect("switch to default");
        assert_eq!(snap.roots.len(), 1);
        assert_eq!(snap.roots[0].workspace_id, default_ws_id);
        assert_eq!(snap.rows.len(), 1);
        assert_eq!(snap.rows[0].project_id, None);

        // Switch back to work_ws and delete it: should fall back to default_ws
        service.switch_workspace(&work_ws_id).expect("switch back");
        let after_delete = service
            .delete_workspace(&work_ws_id)
            .expect("delete work_ws");
        assert_eq!(after_delete.workspaces.len(), 1);
        assert_eq!(after_delete.active_workspace_id, default_ws_id);

        drop(service);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reregistering_detached_root_in_another_workspace_reattaches_all_items() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "spidergit-reregister-root-{}-{unique}",
            std::process::id()
        ));
        let repo_a = base.join("projects").join("repo-a");
        let repo_b = base.join("projects").join("repo-b");
        std::fs::create_dir_all(repo_a.join(".git")).expect("repo-a");
        std::fs::create_dir_all(repo_b.join(".git")).expect("repo-b");
        let projects_dir = base.join("projects");

        let service = LocalInventoryService::open_in_memory().expect("open");
        let snap1 = service
            .register_and_scan_root(&projects_dir.to_string_lossy(), 3)
            .expect("register in ws1");
        assert_eq!(snap1.rows.len(), 2);
        let root_id = snap1.roots[0].id.clone();

        // Detach from workspace 1, create workspace 2, and register the same folder there.
        service.detach_root(&root_id).expect("detach");
        service
            .create_workspace("FairDirection", None)
            .expect("create ws2");
        let snap2 = service
            .register_and_scan_root(&projects_dir.to_string_lossy(), 3)
            .expect("re-register in ws2");
        assert_eq!(
            snap2.rows.len(),
            2,
            "re-registering a previously detached root in a new workspace must re-attach its items"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
