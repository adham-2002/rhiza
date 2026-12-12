use spidergit_application::writes::ReviewStore;
use spidergit_application::{LocalInventoryService, OperationScheduler, SyncItemProgress};
use spidergit_domain::{
    BatchExecutionReport, BulkMetadataPatch, BulkOperationKind, BulkPreviewRow, CheckoutDetail,
    CommitPreview, DashboardSnapshot, IpcError, IpcErrorCode, LauncherSettings, ManifestKind,
    SearchMatch, SearchResults, WeeklyActivityReport,
};
use std::sync::Arc;
use tauri::{Emitter, State};

/// Runs blocking Git, filesystem, or network work off Tauri's main UI thread so Windows never
/// marks the window "Not Responding" during long sync/refresh/scan operations.
async fn run_blocking<T, F>(label: &'static str, work: F) -> Result<T, IpcError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, IpcError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| {
            IpcError::new(
                IpcErrorCode::Internal,
                format!("{label} stopped unexpectedly: {err}"),
                false,
            )
        })?
}

#[tauri::command]
pub fn get_dashboard_snapshot(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.get_snapshot()
}

#[tauri::command]
pub fn create_workspace(
    inventory: State<'_, Arc<LocalInventoryService>>,
    label: String,
    identity_ref: Option<String>,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.create_workspace(&label, identity_ref.as_deref())
}

#[tauri::command]
pub fn switch_workspace(
    inventory: State<'_, Arc<LocalInventoryService>>,
    workspace_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.switch_workspace(&workspace_id)
}

#[tauri::command]
pub fn update_workspace(
    inventory: State<'_, Arc<LocalInventoryService>>,
    workspace_id: String,
    label: String,
    identity_ref: Option<String>,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.update_workspace(&workspace_id, &label, identity_ref.as_deref())
}

#[tauri::command]
pub fn delete_workspace(
    inventory: State<'_, Arc<LocalInventoryService>>,
    workspace_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.delete_workspace(&workspace_id)
}

#[tauri::command]
pub fn move_root_to_workspace(
    inventory: State<'_, Arc<LocalInventoryService>>,
    root_id: String,
    target_workspace_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.move_root_to_workspace(&root_id, &target_workspace_id)
}

#[tauri::command]
pub fn create_project(
    inventory: State<'_, Arc<LocalInventoryService>>,
    label: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.create_project(&label)
}

#[tauri::command]
pub fn rename_project(
    inventory: State<'_, Arc<LocalInventoryService>>,
    project_id: String,
    new_label: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.rename_project(&project_id, &new_label)
}

#[tauri::command]
pub fn set_project_archived(
    inventory: State<'_, Arc<LocalInventoryService>>,
    project_id: String,
    archived: bool,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.set_project_archived(&project_id, archived)
}

#[tauri::command]
pub fn delete_project(
    inventory: State<'_, Arc<LocalInventoryService>>,
    project_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.delete_project(&project_id)
}

#[tauri::command]
pub fn assign_item_to_project(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    project_id: Option<String>,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.assign_item_to_project(&item_id, project_id.as_deref())
}

#[tauri::command]
pub fn create_tag(
    inventory: State<'_, Arc<LocalInventoryService>>,
    label: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.create_tag(&label)
}

#[tauri::command]
pub fn delete_tag(
    inventory: State<'_, Arc<LocalInventoryService>>,
    tag_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.delete_tag(&tag_id)
}

#[tauri::command]
pub fn toggle_item_tag(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    tag_id: String,
    assigned: bool,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.toggle_item_tag(&item_id, &tag_id, assigned)
}

#[tauri::command]
pub fn list_recent_actions(
    inventory: State<'_, Arc<LocalInventoryService>>,
    limit: Option<u32>,
) -> Result<Vec<spidergit_domain::ActionJournalItem>, IpcError> {
    inventory.list_recent_actions(limit.unwrap_or(50))
}

#[tauri::command]
pub async fn backup_catalog(
    inventory: State<'_, Arc<LocalInventoryService>>,
    dest_path: String,
) -> Result<String, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Catalog backup", move || {
        inventory.backup_catalog(&dest_path)
    })
    .await
}

#[tauri::command]
pub async fn export_catalog_metadata(
    inventory: State<'_, Arc<LocalInventoryService>>,
    dest_path: String,
) -> Result<String, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Metadata export", move || {
        inventory.export_catalog_metadata(&dest_path)
    })
    .await
}

#[tauri::command]
pub fn clear_disposable_caches(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.clear_disposable_caches()
}

#[tauri::command]
pub async fn list_checkout_refs(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
) -> Result<spidergit_domain::CheckoutRefs, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("List branches & stashes", move || {
        inventory.list_checkout_refs(&item_id)
    })
    .await
}

#[tauri::command]
pub async fn switch_branch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    branch_name: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Switch branch", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.switch_branch(&item_id, &branch_name, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn create_branch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    branch_name: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Create branch", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.create_branch(&item_id, &branch_name, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn create_stash(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    message: Option<String>,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Create stash", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.create_stash(&item_id, message.as_deref(), &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn apply_stash(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    stash_ref: String,
    pop: bool,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Apply stash", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.apply_stash(&item_id, &stash_ref, pop, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn get_file_diff(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    path: String,
) -> Result<spidergit_domain::DiffOutput, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("File diff", move || {
        inventory.get_file_diff(&item_id, &path)
    })
    .await
}

#[tauri::command]
pub async fn discard_file_changes(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    path: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Discard changes", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.discard_file_changes(&item_id, &path, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn get_commit_diff(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    oid: String,
) -> Result<spidergit_domain::DiffOutput, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Commit diff", move || {
        inventory.get_commit_diff(&item_id, &oid)
    })
    .await
}

#[tauri::command]
pub async fn delete_branch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    branch_name: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Delete branch", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.delete_branch(&item_id, &branch_name, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn drop_stash(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    stash_ref: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Drop stash", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.drop_stash(&item_id, &stash_ref, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn add_remote(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    name: String,
    url: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Add remote", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.add_remote(&item_id, &name, &url, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn remove_remote(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    name: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Remove remote", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.remove_remote(&item_id, &name, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub fn create_saved_view(
    inventory: State<'_, Arc<LocalInventoryService>>,
    label: String,
    filter_json: String,
    sort_json: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.create_saved_view(&label, &filter_json, &sort_json)
}

#[tauri::command]
pub fn delete_saved_view(
    inventory: State<'_, Arc<LocalInventoryService>>,
    view_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.delete_saved_view(&view_id)
}

#[tauri::command]
pub async fn verify_catalog_backup(
    inventory: State<'_, Arc<LocalInventoryService>>,
    backup_path: String,
) -> Result<String, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Verify backup", move || {
        inventory.verify_catalog_backup(&backup_path)
    })
    .await
}

#[tauri::command]
pub async fn import_catalog_metadata_preview(
    inventory: State<'_, Arc<LocalInventoryService>>,
    export_path: String,
) -> Result<String, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Preview metadata import", move || {
        inventory.import_catalog_metadata_preview(&export_path)
    })
    .await
}

#[tauri::command]
pub async fn rescan_workspace_roots(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Discover repositories", move || {
        inventory.rescan_workspace_roots()
    })
    .await
}

#[tauri::command]
pub async fn list_provider_account_repos(
    inventory: State<'_, Arc<LocalInventoryService>>,
    account_id: String,
) -> Result<Vec<spidergit_domain::ProviderRepoItem>, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("List provider repositories", move || {
        inventory.list_provider_account_repos(&account_id)
    })
    .await
}

#[tauri::command]
pub async fn connect_provider_account(
    inventory: State<'_, Arc<LocalInventoryService>>,
    provider: String,
    instance_url: String,
    label: String,
    token: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Provider connection", move || {
        inventory.connect_provider_account(&provider, &instance_url, &label, &token)
    })
    .await
}

/// The handle, display name and avatar for a connected account, read live from the provider with
/// the stored token. The token itself never crosses the IPC boundary.
#[tauri::command]
pub async fn get_provider_account_identity(
    inventory: State<'_, Arc<LocalInventoryService>>,
    account_id: String,
) -> Result<spidergit_domain::ProviderAccountIdentity, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Provider identity lookup", move || {
        inventory.provider_account_identity(&account_id)
    })
    .await
}

#[tauri::command]
pub fn disconnect_provider_account(
    inventory: State<'_, Arc<LocalInventoryService>>,
    account_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.disconnect_provider_account(&account_id)
}

#[tauri::command]
pub fn save_item_annotation(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    note: String,
    pinned: bool,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.save_item_annotation(&item_id, &note, pinned)
}

#[tauri::command]
pub async fn register_and_scan_root(
    inventory: State<'_, Arc<LocalInventoryService>>,
    path: String,
    depth: u32,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Root scan", move || {
        inventory.register_and_scan_root(&path, depth)
    })
    .await
}

#[tauri::command]
pub fn detach_root(
    inventory: State<'_, Arc<LocalInventoryService>>,
    root_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.detach_root(&root_id)
}

#[tauri::command]
pub async fn trust_item_and_scan(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Checkout scan", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.trust_item_and_scan(&item_id, &scheduler, &cancel)
    })
    .await
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncProgressEvent {
    item_id: String,
    state: String,
    checked_at: Option<String>,
    completed: u32,
    total: u32,
}

fn emit_sync_progress(app: &tauri::AppHandle, progress: SyncItemProgress) {
    let _ = app.emit(
        "sync://progress",
        SyncProgressEvent {
            item_id: progress.item_id,
            state: progress.state.to_string(),
            checked_at: progress.checked_at,
            completed: progress.completed,
            total: progress.total,
        },
    );
}

#[tauri::command]
pub async fn trust_root_and_scan(
    app: tauri::AppHandle,
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    root_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Root trust & scan", move || {
        let job_id = format!("root:{root_id}");
        let cancel = scheduler.register_job_token(&job_id);
        inventory.trust_root_and_scan_observed(&root_id, &scheduler, &cancel, |p| {
            emit_sync_progress(&app, p);
        })
    })
    .await
}

#[tauri::command]
pub async fn refresh_all_checkouts(
    app: tauri::AppHandle,
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Refresh all", move || {
        let cancel = scheduler.register_job_token("refresh_all");
        inventory.refresh_all_observed(&scheduler, &cancel, |p| {
            emit_sync_progress(&app, p);
        })
    })
    .await
}

#[tauri::command]
pub async fn fetch_item(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Fetch", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.fetch_item(&item_id, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn fetch_all_checkouts(
    app: tauri::AppHandle,
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Fetch all", move || {
        let cancel = scheduler.register_job_token("fetch_all");
        inventory.fetch_all_observed(&scheduler, &cancel, |p| {
            emit_sync_progress(&app, p);
        })
    })
    .await
}

/// The review a person sees before a clone writes anything: destination root, where each
/// repository would land, what is already there, and what the default choice does with it.
#[tauri::command]
pub async fn preview_repo_clone(
    inventory: State<'_, Arc<LocalInventoryService>>,
    root_id: String,
    candidates: Vec<spidergit_domain::CloneCandidate>,
) -> Result<spidergit_domain::ClonePreview, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Clone preview", move || {
        inventory.preview_clone_batch(&root_id, &candidates)
    })
    .await
}

#[tauri::command]
pub async fn clone_repository(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    root_id: String,
    folder_name: String,
    source_url: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Clone", move || {
        let job_id = format!("clone:{root_id}:{folder_name}");
        let cancel = scheduler.register_job_token(&job_id);
        inventory.clone_repository(&root_id, &folder_name, &source_url, &scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub async fn initialize_plain_folder(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    manifest: ManifestKind,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Folder init", move || {
        inventory.initialize_plain_folder(&item_id, manifest)
    })
    .await
}

#[tauri::command]
pub fn preview_initialize_plain_folder(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    manifest: ManifestKind,
) -> Result<spidergit_domain::onboard::InitPreview, IpcError> {
    inventory.preview_initialize_plain_folder(&item_id, manifest)
}

#[tauri::command]
pub fn preview_publish(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    account_id: String,
    owner_id: String,
    repo_slug: String,
    manifest: ManifestKind,
) -> Result<spidergit_domain::onboard::PublishPreview, IpcError> {
    inventory.preview_publish(&item_id, &account_id, &owner_id, &repo_slug, manifest)
}

#[tauri::command]
pub async fn publish_repository(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    account_id: String,
    owner_id: String,
    repo_slug: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Publish", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.publish_repository(
            &item_id,
            &account_id,
            &owner_id,
            &repo_slug,
            &scheduler,
            &cancel,
        )
    })
    .await
}

#[tauri::command]
pub async fn preview_commit(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    paths: Vec<String>,
    message: String,
) -> Result<CommitPreview, IpcError> {
    let inventory = Arc::clone(&inventory);
    let review_store = Arc::clone(&review_store);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Commit preview", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.preview_commit(
            &item_id,
            &paths,
            &message,
            &review_store,
            &scheduler,
            &cancel,
        )
    })
    .await
}

#[tauri::command]
pub async fn confirm_commit(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    review_id: String,
    paths: Vec<String>,
    message: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let review_store = Arc::clone(&review_store);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Commit", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.confirm_commit(
            &item_id,
            &review_id,
            &paths,
            &message,
            &review_store,
            &scheduler,
            &cancel,
        )
    })
    .await
}

#[tauri::command]
pub async fn pull_fast_forward(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Pull", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.pull_fast_forward(&item_id, &scheduler, &cancel)
    })
    .await
}

/// Plan 14.3: what a push would send, reviewed before anything leaves the machine.
#[tauri::command]
pub async fn preview_push(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<spidergit_domain::PushPreview, IpcError> {
    let inventory = Arc::clone(&inventory);
    let review_store = Arc::clone(&review_store);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Push preview", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.preview_push(&item_id, &review_store, &cancel)
    })
    .await
}

/// Pushes exactly what a prior `preview_push` showed, consuming that single-use review.
#[tauri::command]
pub async fn push_current_branch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    review_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let inventory = Arc::clone(&inventory);
    let review_store = Arc::clone(&review_store);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Push", move || {
        let cancel = scheduler.register_job_token(&item_id);
        inventory.push_current_branch_reviewed(
            &item_id,
            &review_id,
            &review_store,
            &scheduler,
            &cancel,
        )
    })
    .await
}

#[tauri::command]
pub async fn get_checkout_detail(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
) -> Result<CheckoutDetail, IpcError> {
    let inventory = Arc::clone(&inventory);
    run_blocking("Checkout detail", move || {
        inventory.get_checkout_detail(&item_id)
    })
    .await
}

#[tauri::command]
pub async fn get_weekly_activity_report(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<WeeklyActivityReport, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Weekly report", move || {
        let cancel = scheduler.register_job_token("weekly_report");
        inventory.get_weekly_activity_report(&scheduler, &cancel)
    })
    .await
}

#[tauri::command]
pub fn open_in_launcher(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    launcher: String,
) -> Result<(), IpcError> {
    inventory.open_in_launcher(&item_id, &launcher)
}

#[tauri::command]
pub fn open_search_result(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    path: String,
    line_number: u32,
) -> Result<(), IpcError> {
    inventory.open_search_result(&item_id, &path, line_number)
}

#[tauri::command]
pub fn preview_batch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    op: BulkOperationKind,
    item_ids: Vec<String>,
    metadata: Option<BulkMetadataPatch>,
) -> Result<Vec<BulkPreviewRow>, IpcError> {
    inventory.preview_batch(op, &item_ids, metadata.as_ref())
}

#[tauri::command]
pub async fn execute_batch_operation(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    op: BulkOperationKind,
    item_ids: Vec<String>,
    metadata: Option<BulkMetadataPatch>,
) -> Result<BatchExecutionReport, IpcError> {
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    run_blocking("Batch operation", move || {
        let job_id = format!("batch:{op:?}:{}", item_ids.len());
        let cancel = scheduler.register_job_token(&job_id);
        inventory.execute_batch_operation(op, &item_ids, metadata.as_ref(), &scheduler, &cancel)
    })
    .await
}

/// Live counts for the batch that is running, polled by the batch bar while `execute_batch_operation`
/// is still in flight. Cheap: it clones a small struct under a mutex.
#[tauri::command]
pub fn get_batch_progress(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<spidergit_domain::BatchProgress, IpcError> {
    Ok(inventory.batch_progress())
}

#[tauri::command]
pub fn get_launcher_settings(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<LauncherSettings, IpcError> {
    inventory.get_launcher_settings()
}

#[tauri::command]
pub fn save_launcher_settings(
    inventory: State<'_, Arc<LocalInventoryService>>,
    ide_template: String,
    terminal_template: String,
    explorer_template: String,
    ide_goto_template: String,
) -> Result<LauncherSettings, IpcError> {
    inventory.save_launcher_settings(
        &ide_template,
        &terminal_template,
        &explorer_template,
        &ide_goto_template,
    )
}

#[tauri::command]
pub async fn search_code(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    query: String,
    regex_mode: bool,
) -> Result<SearchResults, IpcError> {
    // A synchronous Tauri command runs on the main thread, so the whole window stopped
    // repainting and taking input while ripgrep walked every checkout. The sweep now runs on a
    // blocking worker and the command awaits it, leaving the UI thread free.
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = scheduler.register_job_token("search");
        inventory.search_code(&query, regex_mode, &scheduler, &cancel)
    })
    .await
    .map_err(|err| {
        IpcError::new(
            IpcErrorCode::Internal,
            format!("Search stopped unexpectedly: {err}"),
            false,
        )
    })?
}

/// One checkout's worth of matches, pushed to the window while a search is still running.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchCheckoutEvent {
    query: String,
    checkout_label: String,
    matches: Vec<SearchMatch>,
    searched_checkouts: u32,
}

#[tauri::command]
pub async fn search_stream(
    app: tauri::AppHandle,
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    query: String,
    regex_mode: bool,
) -> Result<SearchResults, IpcError> {
    // The same sweep as `search_code`, except each checkout's matches are emitted to the window as
    // soon as that checkout finishes. A wide workspace therefore fills in progressively instead of
    // showing nothing until the last checkout is done. The final return value is still the complete,
    // authoritative result, so a dropped event costs display time, never correctness.
    let inventory = Arc::clone(&inventory);
    let scheduler = Arc::clone(&scheduler);
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = scheduler.register_job_token("search");
        let event_query = query.clone();
        inventory.search_code_observed(
            &query,
            regex_mode,
            &scheduler,
            &cancel,
            &mut |label, matches, searched| {
                let payload = SearchCheckoutEvent {
                    query: event_query.clone(),
                    checkout_label: label.to_string(),
                    matches: matches.to_vec(),
                    searched_checkouts: searched,
                };
                // A window that went away is not a search failure; the sweep still finishes.
                let _ = app.emit("search://checkout", payload);
            },
        )
    })
    .await
    .map_err(|err| {
        IpcError::new(
            IpcErrorCode::Internal,
            format!("Search stopped unexpectedly: {err}"),
            false,
        )
    })?
}
