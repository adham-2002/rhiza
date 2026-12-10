use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct LauncherSettings {
    pub ide_template: String,
    pub terminal_template: String,
    pub explorer_template: String,
    /// Opens one file at one line; requires `{file}` and `{line}` (see
    /// `validate_launcher_goto_template`).
    pub ide_goto_template: String,
}
