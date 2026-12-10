use spidergit_application::writes::ReviewStore;
use spidergit_application::{LocalInventoryService, OperationScheduler};
use spidergit_domain::{
    BatchExecutionReport, BulkMetadataPatch, BulkOperationKind, BulkPreviewRow, CheckoutDetail,
    CommitPreview, DashboardSnapshot, IpcError, IpcErrorCode, LauncherSettings, ManifestKind,
    SearchMatch, SearchResults, WeeklyActivityReport,
};
use std::sync::Arc;
use tauri::{Emitter, State};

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
pub fn connect_provider_account(
    inventory: State<'_, Arc<LocalInventoryService>>,
    provider: String,
    instance_url: String,
    label: String,
    token: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.connect_provider_account(&provider, &instance_url, &label, &token)
}

/// The handle, display name and avatar for a connected account, read live from the provider with
/// the stored token. The token itself never crosses the IPC boundary.
#[tauri::command]
pub fn get_provider_account_identity(
    inventory: State<'_, Arc<LocalInventoryService>>,
    account_id: String,
) -> Result<spidergit_domain::ProviderAccountIdentity, IpcError> {
    inventory.provider_account_identity(&account_id)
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
pub fn register_and_scan_root(
    inventory: State<'_, Arc<LocalInventoryService>>,
    path: String,
    depth: u32,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.register_and_scan_root(&path, depth)
}

#[tauri::command]
pub fn detach_root(
    inventory: State<'_, Arc<LocalInventoryService>>,
    root_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.detach_root(&root_id)
}

#[tauri::command]
pub fn trust_item_and_scan(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.trust_item_and_scan(&item_id, &scheduler, &cancel)
}

#[tauri::command]
pub fn trust_root_and_scan(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    root_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let job_id = format!("root:{root_id}");
    let cancel = scheduler.register_job_token(&job_id);
    inventory.trust_root_and_scan(&root_id, &scheduler, &cancel)
}

#[tauri::command]
pub fn refresh_all_checkouts(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token("refresh_all");
    inventory.refresh_all(&scheduler, &cancel)
}

#[tauri::command]
pub fn fetch_item(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.fetch_item(&item_id, &scheduler, &cancel)
}

#[tauri::command]
pub fn fetch_all_checkouts(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token("fetch_all");
    inventory.fetch_all(&scheduler, &cancel)
}

/// The review a person sees before a clone writes anything: destination root, where each
/// repository would land, what is already there, and what the default choice does with it.
#[tauri::command]
pub fn preview_repo_clone(
    inventory: State<'_, Arc<LocalInventoryService>>,
    root_id: String,
    candidates: Vec<spidergit_domain::CloneCandidate>,
) -> Result<spidergit_domain::ClonePreview, IpcError> {
    inventory.preview_clone_batch(&root_id, &candidates)
}

#[tauri::command]
pub fn clone_repository(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    root_id: String,
    folder_name: String,
    source_url: String,
) -> Result<DashboardSnapshot, IpcError> {
    let job_id = format!("clone:{root_id}:{folder_name}");
    let cancel = scheduler.register_job_token(&job_id);
    inventory.clone_repository(&root_id, &folder_name, &source_url, &scheduler, &cancel)
}

#[tauri::command]
pub fn initialize_plain_folder(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
    manifest: ManifestKind,
) -> Result<DashboardSnapshot, IpcError> {
    inventory.initialize_plain_folder(&item_id, manifest)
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
pub fn publish_repository(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    account_id: String,
    owner_id: String,
    repo_slug: String,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.publish_repository(
        &item_id,
        &account_id,
        &owner_id,
        &repo_slug,
        &scheduler,
        &cancel,
    )
}

#[tauri::command]
pub fn preview_commit(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    paths: Vec<String>,
    message: String,
) -> Result<CommitPreview, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.preview_commit(
        &item_id,
        &paths,
        &message,
        &review_store,
        &scheduler,
        &cancel,
    )
}

#[tauri::command]
pub fn confirm_commit(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    review_id: String,
    paths: Vec<String>,
    message: String,
) -> Result<DashboardSnapshot, IpcError> {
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
}

#[tauri::command]
pub fn pull_fast_forward(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.pull_fast_forward(&item_id, &scheduler, &cancel)
}

/// Plan 14.3: what a push would send, reviewed before anything leaves the machine.
#[tauri::command]
pub fn preview_push(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
) -> Result<spidergit_domain::PushPreview, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.preview_push(&item_id, &review_store, &cancel)
}

/// Pushes exactly what a prior `preview_push` showed, consuming that single-use review.
#[tauri::command]
pub fn push_current_branch(
    inventory: State<'_, Arc<LocalInventoryService>>,
    review_store: State<'_, Arc<ReviewStore>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    item_id: String,
    review_id: String,
) -> Result<DashboardSnapshot, IpcError> {
    let cancel = scheduler.register_job_token(&item_id);
    inventory.push_current_branch_reviewed(&item_id, &review_id, &review_store, &scheduler, &cancel)
}

#[tauri::command]
pub fn get_checkout_detail(
    inventory: State<'_, Arc<LocalInventoryService>>,
    item_id: String,
) -> Result<CheckoutDetail, IpcError> {
    inventory.get_checkout_detail(&item_id)
}

#[tauri::command]
pub fn get_weekly_activity_report(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
) -> Result<WeeklyActivityReport, IpcError> {
    let cancel = scheduler.register_job_token("weekly_report");
    inventory.get_weekly_activity_report(&scheduler, &cancel)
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
pub fn execute_batch_operation(
    inventory: State<'_, Arc<LocalInventoryService>>,
    scheduler: State<'_, Arc<OperationScheduler>>,
    op: BulkOperationKind,
    item_ids: Vec<String>,
    metadata: Option<BulkMetadataPatch>,
) -> Result<BatchExecutionReport, IpcError> {
    let job_id = format!("batch:{op:?}:{}", item_ids.len());
    let cancel = scheduler.register_job_token(&job_id);
    inventory.execute_batch_operation(op, &item_ids, metadata.as_ref(), &scheduler, &cancel)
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
