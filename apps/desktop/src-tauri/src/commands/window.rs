use tauri::WebviewWindow;

/// Ask Windows for a blurred backdrop behind the window. Windows 11 gives acrylic; where that is
/// unavailable we try mica, and where neither is available we say "none" so the UI can tell the
/// truth instead of showing a control that does nothing.
/// Appends one line to a diagnostic file beside the user's temp directory. A release build has no
/// console, so without this a refused material is invisible from the outside.
fn log_backdrop(line: &str) {
    use std::io::Write;
    let dir = std::env::var("TEMP").unwrap_or_else(|_| ".".to_string());
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{dir}\\rhiza-backdrop.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

#[tauri::command]
pub fn set_window_backdrop(window: WebviewWindow, material: String) -> String {
    if material != "acrylic" {
        let _ = window_vibrancy::clear_acrylic(&window);
        let _ = window_vibrancy::clear_mica(&window);
        log_backdrop(&format!("material {material}: cleared"));
        return "none".to_string();
    }

    // Windows 10 renders ACCENT_ENABLE_ACRYLICBLURBEHIND as a flat sheet rather than a see-through
    // blur, which is what a maximised Clear window looked like on this machine. Try the older
    // blur-behind accent first: it is the one that actually lets the desktop through there.
    if window_vibrancy::apply_blur(&window, Some((0, 0, 0, 0))).is_ok() {
        log_backdrop("blur applied");
        return "blur".to_string();
    }
    log_backdrop("blur refused, trying acrylic");

    // A release build reaches this command before Windows has finished compositing the window,
    // and the material is refused for a window that is not ready yet. Retry briefly instead of
    // reporting "none" and falling back to an opaque surface for the rest of the session.
    for attempt in 0..8 {
        match window_vibrancy::apply_acrylic(&window, Some((0, 0, 0, 0))) {
            Ok(()) => {
                log_backdrop(&format!("acrylic applied on attempt {attempt}"));
                return "acrylic".to_string();
            }
            Err(err) => log_backdrop(&format!("acrylic attempt {attempt} refused: {err}")),
        }
        if attempt < 7 {
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
    if window_vibrancy::apply_mica(&window, Some(true)).is_ok() {
        log_backdrop("acrylic refused, mica applied");
        return "mica".to_string();
    }
    log_backdrop("acrylic and mica both refused");
    "none".to_string()
}

/// Parse `#rgb` or `#rrggbb` into its channels. Anything else is refused rather than guessed.
fn parse_hex(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().strip_prefix('#')?;
    match hex.len() {
        3 => {
            let b = hex.as_bytes();
            let expand = |c: u8| -> Option<u8> {
                let n = (c as char).to_digit(16)? as u8;
                Some(n * 16 + n)
            };
            Some((expand(b[0])?, expand(b[1])?, expand(b[2])?))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// Paint the native caption bar and its text in the app's own colours, so a dark window does not
/// wear a light strip above it. Windows 11 22H2 and later honour `DWMWA_CAPTION_COLOR`; on builds
/// that ignore it the call reports `false` and the caption keeps the system colours, which is why
/// the UI is told the result instead of assuming it worked. The standard minimise/maximise/close
/// controls are untouched: only their colours change.
#[tauri::command]
pub fn set_window_caption(window: WebviewWindow, base: String, text: String, dark: bool) -> bool {
    let Some((br, bg, bb)) = parse_hex(&base) else {
        return false;
    };
    let Some((tr, tg, tb)) = parse_hex(&text) else {
        return false;
    };
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

        // Windows 10 1809+ darkens the caption with this one; the per-colour attributes below are
        // Windows 11 22000+ only and come back E_INVALIDARG on Windows 10, so this flag is what
        // actually takes effect there.
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWA_CAPTION_COLOR: u32 = 35;
        const DWMWA_TEXT_COLOR: u32 = 36;

        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let hwnd = match handle.as_raw() {
            RawWindowHandle::Win32(win) => win.hwnd.get() as *mut core::ffi::c_void,
            _ => return false,
        };
        // COLORREF is 0x00BBGGRR, the reverse of the CSS hex order.
        let colorref =
            |r: u8, g: u8, b: u8| -> u32 { (b as u32) << 16 | (g as u32) << 8 | r as u32 };

        let dark_value: u32 = u32::from(dark);
        let dark_rc = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_value as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };

        let mut applied = dark_rc == 0;
        for (attribute, value) in [
            (DWMWA_CAPTION_COLOR, colorref(br, bg, bb)),
            (DWMWA_BORDER_COLOR, colorref(br, bg, bb)),
            (DWMWA_TEXT_COLOR, colorref(tr, tg, tb)),
        ] {
            let rc = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    attribute,
                    &value as *const u32 as *const core::ffi::c_void,
                    std::mem::size_of::<u32>() as u32,
                )
            };
            if rc != 0 {
                applied = false;
            }
        }
        applied
    }
    #[cfg(not(windows))]
    {
        let _ = (br, bg, bb, tr, tg, tb);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::parse_hex;

    #[test]
    fn parses_six_digit_hex() {
        assert_eq!(parse_hex("#0c0e12"), Some((12, 14, 18)));
        assert_eq!(parse_hex("#FFFFFF"), Some((255, 255, 255)));
    }

    #[test]
    fn parses_three_digit_hex() {
        assert_eq!(parse_hex("#abc"), Some((170, 187, 204)));
    }

    #[test]
    fn refuses_colours_it_cannot_read() {
        assert_eq!(parse_hex("rgba(1, 2, 3, 0.4)"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("FFFFFF"), None);
    }
}

/// The picture Windows is painting on the desktop, returned as a data URL so the webview can paint
/// the same wallpaper behind its own panels. The system material is only an enhancement: Windows 10
/// composites it as a flat sheet, so this painted layer is what actually lets the desktop show.
#[tauri::command]
pub fn get_desktop_wallpaper() -> Result<String, String> {
    use base64::Engine as _;
    let Some(path) = desktop_wallpaper_path() else {
        return Ok(String::new());
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => return Err(format!("reading the desktop wallpaper failed: {err}")),
    };
    if bytes.is_empty() {
        return Ok(String::new());
    }
    let mime = if path.to_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

/// Where Windows keeps the picture it is painting right now. `TranscodedWallpaper` is the copy it
/// writes for the current desktop, so it follows a slideshow or a Spotlight image that leaves no
/// plain path anywhere; `CachedFiles` holds the per-monitor copies, newest first.
fn desktop_wallpaper_path() -> Option<String> {
    let appdata = std::env::var("APPDATA").ok()?;
    let themes = std::path::Path::new(&appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Themes");
    let transcoded = themes.join("TranscodedWallpaper");
    if transcoded.is_file() {
        return Some(transcoded.to_string_lossy().to_string());
    }
    let mut newest: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(themes.join("CachedFiles")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
                continue;
            };
            if newest
                .as_ref()
                .map(|(seen, _)| modified > *seen)
                .unwrap_or(true)
            {
                newest = Some((modified, path));
            }
        }
    }
    newest.map(|(_, path)| path.to_string_lossy().to_string())
}
