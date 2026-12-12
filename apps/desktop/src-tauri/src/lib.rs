pub mod commands;

use spidergit_application::LocalInventoryService;
use spidergit_application::writes::ReviewStore;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;

fn default_catalog_path() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("SpiderGit")
            .join("catalog.sqlite");
    }
    std::env::temp_dir()
        .join("SpiderGit")
        .join("catalog.sqlite")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let scheduler = spidergit_application::new_shared_scheduler();
    let review_store = Arc::new(ReviewStore::default());
    let inventory = Arc::new(
        LocalInventoryService::open(&default_catalog_path())
            .expect("failed to initialize SpiderGit catalog"),
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // A transparent window still shows a flat sheet when the webview keeps its own opaque
            // background, which is what the Clear theme looked like on Windows 10: the material was
            // composited behind the window and the webview painted over it. Clearing the webview's
            // background is what lets what is behind the window be seen.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
            }
            Ok(())
        })
        .manage(scheduler)
        .manage(review_store)
        .manage(inventory)
        .invoke_handler(tauri::generate_handler![
            commands::health::health,
            commands::git::cancel_job,
            commands::dashboard::get_dashboard_snapshot,
            commands::dashboard::create_workspace,
            commands::dashboard::switch_workspace,
            commands::dashboard::update_workspace,
            commands::dashboard::delete_workspace,
            commands::dashboard::move_root_to_workspace,
            commands::dashboard::create_project,
            commands::dashboard::rename_project,
            commands::dashboard::set_project_archived,
            commands::dashboard::delete_project,
            commands::dashboard::assign_item_to_project,
            commands::dashboard::create_tag,
            commands::dashboard::delete_tag,
            commands::dashboard::toggle_item_tag,
            commands::dashboard::list_recent_actions,
            commands::dashboard::backup_catalog,
            commands::dashboard::export_catalog_metadata,
            commands::dashboard::clear_disposable_caches,
            commands::dashboard::list_checkout_refs,
            commands::dashboard::switch_branch,
            commands::dashboard::create_branch,
            commands::dashboard::create_stash,
            commands::dashboard::apply_stash,
            commands::dashboard::get_file_diff,
            commands::dashboard::discard_file_changes,
            commands::dashboard::get_commit_diff,
            commands::dashboard::delete_branch,
            commands::dashboard::drop_stash,
            commands::dashboard::add_remote,
            commands::dashboard::remove_remote,
            commands::dashboard::create_saved_view,
            commands::dashboard::delete_saved_view,
            commands::dashboard::verify_catalog_backup,
            commands::dashboard::import_catalog_metadata_preview,
            commands::dashboard::rescan_workspace_roots,
            commands::dashboard::list_provider_account_repos,
            commands::dashboard::connect_provider_account,
            commands::dashboard::disconnect_provider_account,
            commands::dashboard::get_provider_account_identity,
            commands::github_public::probe_github_public,
            commands::github_public::list_github_public_repos,
            commands::github_public::get_github_public_avatar,
            commands::dashboard::save_item_annotation,
            commands::dashboard::register_and_scan_root,
            commands::dashboard::detach_root,
            commands::dashboard::trust_item_and_scan,
            commands::dashboard::trust_root_and_scan,
            commands::dashboard::refresh_all_checkouts,
            commands::dashboard::fetch_item,
            commands::dashboard::fetch_all_checkouts,
            commands::dashboard::clone_repository,
            commands::dashboard::preview_repo_clone,
            commands::dashboard::initialize_plain_folder,
            commands::dashboard::preview_initialize_plain_folder,
            commands::dashboard::preview_publish,
            commands::dashboard::publish_repository,
            commands::dashboard::preview_batch,
            commands::dashboard::execute_batch_operation,
            commands::dashboard::get_batch_progress,
            commands::dashboard::preview_commit,
            commands::dashboard::confirm_commit,
            commands::dashboard::pull_fast_forward,
            commands::dashboard::preview_push,
            commands::dashboard::push_current_branch,
            commands::dashboard::get_checkout_detail,
            commands::dashboard::get_weekly_activity_report,
            commands::dashboard::open_in_launcher,
            commands::dashboard::open_search_result,
            commands::dashboard::search_code,
            commands::dashboard::search_stream,
            commands::appearance::get_appearance_background,
            commands::appearance::save_appearance_background,
            commands::appearance::get_background_image,
            commands::dashboard::get_launcher_settings,
            commands::dashboard::save_launcher_settings,
            commands::window::set_window_backdrop,
            commands::window::desktop_effects_state,
            commands::window::set_window_caption
        ])
        .run(tauri::generate_context!())
        .expect("error while running SpiderGit desktop application");
}
