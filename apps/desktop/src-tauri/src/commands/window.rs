use tauri::WebviewWindow;

/// Ask Windows for a blurred backdrop behind the window. Windows 11 gives acrylic; where that is
/// unavailable we try mica, and where neither is available we say "none" so the UI can tell the
/// truth instead of showing a control that does nothing.
#[tauri::command]
pub fn set_window_backdrop(window: WebviewWindow, material: String) -> String {
    if material != "acrylic" {
        let _ = window_vibrancy::clear_acrylic(&window);
        let _ = window_vibrancy::clear_mica(&window);
        return "none".to_string();
    }

    if window_vibrancy::apply_acrylic(&window, Some((18, 18, 18, 40))).is_ok() {
        return "acrylic".to_string();
    }
    if window_vibrancy::apply_mica(&window, Some(true)).is_ok() {
        return "mica".to_string();
    }
    "none".to_string()
}
