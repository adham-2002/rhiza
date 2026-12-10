use serde::{Deserialize, Serialize};

/// Read-only preview of what `initialize_plain_folder` would do to one folder: the branch it would
/// create, whether a `.gitignore` would be written or left untouched (and which template lines an
/// existing one is missing), and how many files would make up the first commit. Computing this
/// writes nothing and runs no Git.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct InitPreview {
    pub checkout_id: String,
    pub folder_label: String,
    pub branch: String,
    pub already_initialized: bool,
    pub gitignore_exists: bool,
    pub gitignore_missing_lines: Vec<String>,
    pub file_count: u32,
    /// True when the walk stopped at its cap, so `file_count` is a floor rather than a total.
    pub file_count_capped: bool,
}
