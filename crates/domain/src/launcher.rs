use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct LauncherSettings {
    pub ide_template: String,
    pub terminal_template: String,
    pub explorer_template: String,
}
