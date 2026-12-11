use tauri::WebviewWindow;

/// The material Windows accepted last time. Re-applying an accent that is already in place can be
/// refused, and reporting "none" for that would make the UI paint its own opaque sheet over a
/// window that is already transparent, which is how a working backdrop turned black when the theme
/// or the background choice changed a second time.
static LAST_MATERIAL: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Ask Windows for a blurred backdrop behind the window. Windows 11 gives acrylic; where that is
/// unavailable we try mica, and where neither is available we say "none" so the UI can tell the
/// truth instead of showing a control that does nothing.
#[tauri::command]
pub fn set_window_backdrop(window: WebviewWindow, material: String) -> String {
    let mut last = LAST_MATERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // "clear" is a plain see-through window: no Windows material at all, so the desktop shows
    // through crisply. Windows 11 acrylic is a luminance-remapped grey slab that never reads as
    // transparency, so Clear uses this path. The frame still has to reach over the client area
    // first, otherwise the web content sits on a solid sheet; that is the same sequence that was
    // verified to make the desktop visible (extend the frame, then drop the material).
    if material == "clear" {
        if windows_build_number() >= 22000 {
            let _ = apply_system_backdrop(&window);
        }
        let _ = window_vibrancy::clear_acrylic(&window);
        let _ = window_vibrancy::clear_mica(&window);
        *last = None;
        return "clear".to_string();
    }
    if material != "acrylic" {
        let _ = window_vibrancy::clear_acrylic(&window);
        let _ = window_vibrancy::clear_mica(&window);
        *last = None;
        return "none".to_string();
    }

    // Windows 10 renders ACCENT_ENABLE_ACRYLICBLURBEHIND as a flat sheet rather than a see-through
    // blur, which is what a maximised Clear window looked like on this machine. Try the older
    // blur-behind accent first: it is the one that actually lets the desktop through there.
    // Windows 11 has its own backdrop route; the Windows 10 accent below is accepted there and
    // composites nothing, which is why a Windows 11 window stayed black.
    if windows_build_number() >= 22000 && apply_system_backdrop(&window) {
        *last = Some("acrylic");
        return "acrylic".to_string();
    }

    if window_vibrancy::apply_blur(&window, Some((0, 0, 0, 0))).is_ok() {
        *last = Some("blur");
        return "blur".to_string();
    }

    // A release build reaches this command before Windows has finished compositing the window,
    // and the material is refused for a window that is not ready yet. Retry briefly instead of
    // reporting "none" and falling back to an opaque surface for the rest of the session.
    for attempt in 0..8 {
        if window_vibrancy::apply_acrylic(&window, Some((0, 0, 0, 0))).is_ok() {
            *last = Some("acrylic");
            return "acrylic".to_string();
        }
        if attempt < 7 {
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
    if window_vibrancy::apply_mica(&window, Some(true)).is_ok() {
        *last = Some("mica");
        return "mica".to_string();
    }
    // Nothing new was accepted. If a material is already in place, say so instead of reporting
    // "none": the window is still transparent and the UI must not paint over it.
    if let Some(previous) = *last {
        return previous.to_string();
    }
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

/// Why Windows may be drawing this window opaque. The blur the Clear theme relies on is withheld
/// in a few states, and the UI can only say something useful if it knows which one applies.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopEffects {
    transparency_enabled: bool,
    remote_session: bool,
    battery_saver: bool,
    composition_enabled: bool,
}

#[tauri::command]
pub fn desktop_effects_state() -> DesktopEffects {
    DesktopEffects {
        transparency_enabled: transparency_enabled(),
        remote_session: remote_session(),
        battery_saver: battery_saver(),
        composition_enabled: composition_enabled(),
    }
}

#[cfg(windows)]
fn transparency_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let path: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "EnableTransparency\0".encode_utf16().collect();
    let mut value: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut value as *mut u32 as *mut core::ffi::c_void,
            &mut size,
        )
    };
    status != 0 || value != 0
}

#[cfg(windows)]
fn remote_session() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

#[cfg(windows)]
fn battery_saver() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetSystemPowerStatus(&mut status) } != 0;
    ok && status.SystemStatusFlag == 1
}

#[cfg(windows)]
fn composition_enabled() -> bool {
    let mut enabled = 0i32;
    let ok =
        unsafe { windows_sys::Win32::Graphics::Dwm::DwmIsCompositionEnabled(&mut enabled) } == 0;
    ok && enabled != 0
}

#[cfg(not(windows))]
fn transparency_enabled() -> bool {
    true
}
#[cfg(not(windows))]
fn remote_session() -> bool {
    false
}
#[cfg(not(windows))]
fn battery_saver() -> bool {
    false
}
#[cfg(not(windows))]
fn composition_enabled() -> bool {
    false
}

/// Windows 11 draws its own system backdrop (Mica or acrylic) through DWM, which is a different
/// route from the Windows 10 accent: the accent call is accepted on 11 and composites nothing, so a
/// window using only that path stays a black slab there.
#[cfg(windows)]
fn windows_build_number() -> u32 {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let path: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "CurrentBuildNumber\0".encode_utf16().collect();
    let mut buffer = [0u16; 32];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
            &mut size,
        )
    };
    if status != 0 {
        return 0;
    }
    let text = String::from_utf16_lossy(&buffer);
    text.trim_end_matches('\0').trim().parse().unwrap_or(0)
}

/// Asks DWM for the Windows 11 system backdrop on the app's own window. True when DWM accepted it.
#[cfg(windows)]
fn apply_system_backdrop(window: &WebviewWindow) -> bool {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_TRANSIENTWINDOW: i32 = 3;
    let Ok(handle) = window.hwnd() else {
        return false;
    };
    let hwnd = handle.0;
    let dark: i32 = 1;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const core::ffi::c_void,
            4,
        );
    }
    // The system backdrop only paints where the frame reaches, so extend it over the whole client
    // area; without this the material is accepted but the web content still sits on a solid sheet.
    let margins = windows_sys::Win32::UI::Controls::MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
    let backdrop: i32 = DWMSBT_TRANSIENTWINDOW;
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const i32 as *const core::ffi::c_void,
            4,
        )
    };
    result == 0
}

#[cfg(not(windows))]
fn apply_system_backdrop(_window: &WebviewWindow) -> bool {
    false
}

#[cfg(not(windows))]
fn windows_build_number() -> u32 {
    0
}
