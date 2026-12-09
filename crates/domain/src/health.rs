use serde::{Deserialize, Serialize};

pub const HEALTH_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct GitToolStatus {
    pub available: bool,
    pub version: Option<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct HealthResponse {
    pub schema_version: u32,
    pub app_version: String,
    pub platform: String,
    pub git: GitToolStatus,
    pub checked_at: String,
}
