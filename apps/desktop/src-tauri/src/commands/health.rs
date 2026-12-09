use spidergit_domain::{HealthResponse, IpcError};

#[tauri::command]
pub fn health() -> Result<HealthResponse, IpcError> {
    Ok(spidergit_application::collect_health(
        env!("CARGO_PKG_VERSION"),
        None,
    ))
}
