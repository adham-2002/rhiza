use serde::{Deserialize, Serialize};

/// Where the transparent (Clear) theme's backdrop comes from: a picture the app paints itself, or
/// the Windows acrylic material behind a transparent window.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum BackgroundSource {
    Image,
    Desktop,
}

impl BackgroundSource {
    /// The value persisted in the device-wide settings table.
    pub fn as_key(self) -> &'static str {
        match self {
            BackgroundSource::Image => "image",
            BackgroundSource::Desktop => "desktop",
        }
    }

    /// Parses a persisted key; anything unrecognised is not a valid choice.
    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim() {
            "image" => Some(BackgroundSource::Image),
            "desktop" => Some(BackgroundSource::Desktop),
            _ => None,
        }
    }
}

/// The device-wide backdrop choice, resolved against what is actually on disk so the UI can tell
/// the truth about a picture that has been moved or deleted.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct AppearanceBackground {
    pub source: BackgroundSource,
    /// The file the user picked, exactly as stored. `None` means the shipped default is in use.
    pub image_path: Option<String>,
    /// Whether that stored file still resolves to a readable image.
    pub image_available: bool,
    /// True when image mode is on and the shipped default picture is what gets painted.
    pub using_default_image: bool,
    /// One line for the UI when a chosen picture went missing; `None` when nothing is wrong.
    pub note: Option<String>,
}

/// Turns stored settings into the answer the UI paints from. `chosen_file_available` is passed in
/// rather than read here so the decision stays pure and testable.
pub fn resolve_background(
    source_key: Option<&str>,
    stored_path: Option<&str>,
    chosen_file_available: bool,
) -> AppearanceBackground {
    let source = source_key
        .and_then(BackgroundSource::from_key)
        .unwrap_or(BackgroundSource::Image);
    let image_path = stored_path
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(str::to_string);
    let image_available = image_path.is_some() && chosen_file_available;
    let using_default_image = source == BackgroundSource::Image && !image_available;
    let note = if image_path.is_some() && !image_available {
        Some(
            "The background image you chose is no longer at that path, so the default is showing. Choose another image to replace it."
                .to_string(),
        )
    } else {
        None
    };
    AppearanceBackground {
        source,
        image_path,
        image_available,
        using_default_image,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_install_paints_the_default_picture() {
        let resolved = resolve_background(None, None, false);
        assert_eq!(resolved.source, BackgroundSource::Image);
        assert_eq!(resolved.image_path, None);
        assert!(!resolved.image_available);
        assert!(resolved.using_default_image);
        assert_eq!(resolved.note, None);
    }

    #[test]
    fn a_chosen_picture_that_is_still_there_is_used() {
        let resolved = resolve_background(Some("image"), Some("C:\\pics\\ribbon.png"), true);
        assert_eq!(resolved.image_path.as_deref(), Some("C:\\pics\\ribbon.png"));
        assert!(resolved.image_available);
        assert!(!resolved.using_default_image);
        assert_eq!(resolved.note, None);
    }

    #[test]
    fn a_moved_picture_falls_back_to_the_default_with_one_line_of_explanation() {
        let resolved = resolve_background(Some("image"), Some("C:\\pics\\gone.png"), false);
        assert!(!resolved.image_available);
        assert!(resolved.using_default_image);
        assert_eq!(
            resolved.note.as_deref(),
            Some(
                "The background image you chose is no longer at that path, so the default is showing. Choose another image to replace it."
            )
        );
    }

    #[test]
    fn desktop_mode_never_claims_to_paint_a_picture() {
        let resolved = resolve_background(Some("desktop"), None, false);
        assert_eq!(resolved.source, BackgroundSource::Desktop);
        assert!(!resolved.using_default_image);
        assert_eq!(resolved.note, None);
    }

    #[test]
    fn an_unknown_stored_source_falls_back_to_image_mode() {
        let resolved = resolve_background(Some("hologram"), None, false);
        assert_eq!(resolved.source, BackgroundSource::Image);
    }

    #[test]
    fn an_empty_stored_path_is_treated_as_no_choice() {
        let resolved = resolve_background(Some("image"), Some("   "), false);
        assert_eq!(resolved.image_path, None);
        assert!(resolved.using_default_image);
        assert_eq!(resolved.note, None);
    }
}
