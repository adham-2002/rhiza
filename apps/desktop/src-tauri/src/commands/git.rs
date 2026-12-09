use spidergit_application::OperationScheduler;
use spidergit_domain::IpcError;
use std::sync::Arc;
use tauri::State;

/// Thin cancellation endpoint. No generic `run_git`, shell, or arbitrary filesystem IPC is exposed.
#[tauri::command]
pub fn cancel_job(
    scheduler: State<'_, Arc<OperationScheduler>>,
    job_id: String,
) -> Result<bool, IpcError> {
    Ok(scheduler.cancel_job(&job_id))
}
