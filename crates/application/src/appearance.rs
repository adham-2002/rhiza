//! The device-wide backdrop choice for the transparent theme: which source paints behind the
//! window, the picture the user picked, and the bytes the UI needs to paint it.
//!
//! The choice lives in the catalog's `app_setting` table, next to the launcher templates, because
//! it belongs to the machine rather than to any one workspace. The picture itself is never copied
//! into the catalog: the path is stored, and the file is read on demand so a moved or deleted
//! picture shows up as a note instead of a broken window.

use crate::dashboard::LocalInventoryService;
use spidergit_domain::appearance::resolve_background;
use spidergit_domain::{AppearanceBackground, BackgroundSource, IpcError, IpcErrorCode};
use std::path::{Path, PathBuf};

pub const APPEARANCE_SOURCE_KEY: &str = "appearance.background.source";
pub const APPEARANCE_IMAGE_KEY: &str = "appearance.background.image";
/// Big enough for a 4K photograph, small enough that a data URL stays a reasonable IPC payload.
pub const MAX_BACKGROUND_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

/// A picture the UI can paint, with the media type its extension implies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundImageData {
    pub mime: String,
    pub bytes: Vec<u8>,
}

fn invalid(message: &str) -> IpcError {
    IpcError::new(IpcErrorCode::InvalidInput, message.to_string(), false)
}

fn internal() -> IpcError {
    IpcError::new(IpcErrorCode::Internal, "Failed to read settings.", true)
}

/// The media type for an extension the webview can display, or `None` for anything else.
pub fn image_mime_for(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

/// Accepts only an absolute path to a readable image file of a type the webview displays. The
/// path is user-chosen free text, so it is treated as untrusted: no control characters, no
/// relative paths, a real file, a known extension, and a size the UI can actually paint.
pub fn validate_background_image(raw: &str) -> Result<PathBuf, IpcError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return Err(invalid(
            "Background image path must be 1 to 4096 characters.",
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(invalid(
            "Background image path contains forbidden control characters.",
        ));
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(invalid(
            "Choose an absolute path to a background image file.",
        ));
    }
    if image_mime_for(&path).is_none() {
        return Err(invalid(
            "Background image must be a PNG, JPEG, WebP, BMP or GIF file.",
        ));
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|_| invalid("That background image file could not be read."))?;
    if !metadata.is_file() {
        return Err(invalid("That background image path is not a file."));
    }
    if metadata.len() > MAX_BACKGROUND_IMAGE_BYTES {
        return Err(invalid("Background image is larger than 20 MB."));
    }
    Ok(path)
}

impl LocalInventoryService {
    /// The stored choice resolved against the file system, so the UI can say "the picture you
    /// chose is gone, here is the default" instead of painting nothing.
    pub fn get_appearance_background(&self) -> Result<AppearanceBackground, IpcError> {
        let (source_key, stored_path) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            (
                catalog
                    .get_setting(APPEARANCE_SOURCE_KEY)
                    .map_err(|_| internal())?,
                catalog
                    .get_setting(APPEARANCE_IMAGE_KEY)
                    .map_err(|_| internal())?,
            )
        };
        let available = stored_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(|path| Path::new(path).is_file())
            .unwrap_or(false);
        Ok(resolve_background(
            source_key.as_deref(),
            stored_path.as_deref(),
            available,
        ))
    }

    /// Persists the source, and the picture path when one is given. An empty path clears the
    /// choice and returns to the shipped default; `None` leaves the stored path alone so
    /// switching to Desktop and back does not lose the picture.
    pub fn save_appearance_background(
        &self,
        source: &str,
        image_path: Option<&str>,
    ) -> Result<AppearanceBackground, IpcError> {
        let source = BackgroundSource::from_key(source)
            .ok_or_else(|| invalid("Background source must be either \"image\" or \"desktop\"."))?;
        let validated = match image_path {
            Some(raw) if raw.trim().is_empty() => Some(String::new()),
            Some(raw) => Some(
                validate_background_image(raw)?
                    .to_string_lossy()
                    .to_string(),
            ),
            None => None,
        };
        {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .set_setting(APPEARANCE_SOURCE_KEY, source.as_key())
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to save settings.", true)
                })?;
            if let Some(path) = validated {
                catalog
                    .set_setting(APPEARANCE_IMAGE_KEY, &path)
                    .map_err(|_| {
                        IpcError::new(IpcErrorCode::Internal, "Failed to save settings.", true)
                    })?;
            }
        }
        self.get_appearance_background()
    }

    /// Reads the chosen picture for painting. `Ok(None)` means there is nothing to paint: no
    /// choice was stored, or the stored file has since moved or been deleted.
    pub fn read_background_image(&self) -> Result<Option<BackgroundImageData>, IpcError> {
        let stored_path = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .get_setting(APPEARANCE_IMAGE_KEY)
                .map_err(|_| internal())?
        };
        let Some(raw) = stored_path else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        let path = match validate_background_image(&raw) {
            Ok(path) => path,
            // A moved or deleted picture is not an error: the UI already explains it and falls
            // back to the shipped default.
            Err(_) => return Ok(None),
        };
        let mime = image_mime_for(&path)
            .expect("validated extension")
            .to_string();
        let bytes = std::fs::read(&path).map_err(|_| {
            IpcError::new(
                IpcErrorCode::Unavailable,
                "That background image file could not be read.",
                true,
            )
        })?;
        Ok(Some(BackgroundImageData { mime, bytes }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("spidergit-appearance-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn rejects_a_relative_path() {
        let err = validate_background_image("pics/ribbon.png").unwrap_err();
        assert_eq!(err.code, IpcErrorCode::InvalidInput);
    }

    #[test]
    fn rejects_an_unknown_extension() {
        let dir = temp_dir("ext");
        let file = dir.join("notes.txt");
        std::fs::write(&file, b"x").expect("write");
        assert!(validate_background_image(&file.to_string_lossy()).is_err());
    }

    #[test]
    fn rejects_a_missing_file() {
        let dir = temp_dir("missing");
        let file = dir.join("gone.png");
        assert!(validate_background_image(&file.to_string_lossy()).is_err());
    }

    #[test]
    fn accepts_a_real_png() {
        let dir = temp_dir("ok");
        let file = dir.join("ribbon.png");
        std::fs::write(&file, b"\x89PNG").expect("write");
        let validated = validate_background_image(&file.to_string_lossy()).expect("valid");
        assert_eq!(image_mime_for(&validated), Some("image/png"));
    }

    #[test]
    fn rejects_control_characters() {
        let err = validate_background_image("C:\\pics\\rib\nbon.png").unwrap_err();
        assert_eq!(err.code, IpcErrorCode::InvalidInput);
    }
}
