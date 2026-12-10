use base64::Engine;
use spidergit_application::LocalInventoryService;
use spidergit_domain::{AppearanceBackground, IpcError};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_appearance_background(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<AppearanceBackground, IpcError> {
    inventory.get_appearance_background()
}

#[tauri::command]
pub fn save_appearance_background(
    inventory: State<'_, Arc<LocalInventoryService>>,
    source: String,
    image_path: Option<String>,
) -> Result<AppearanceBackground, IpcError> {
    inventory.save_appearance_background(&source, image_path.as_deref())
}

/// The chosen picture as a data URL the webview can paint without a file-system permission. `None`
/// means there is nothing to paint and the UI should fall back to the shipped default.
#[tauri::command]
pub fn get_background_image(
    inventory: State<'_, Arc<LocalInventoryService>>,
) -> Result<Option<String>, IpcError> {
    let Some(image) = inventory.read_background_image()? else {
        return Ok(None);
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(image.bytes);
    Ok(Some(format!("data:{};base64,{}", image.mime, encoded)))
}
