use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct RepoActivitySummary {
    pub repo_id: String,
    pub repo_label: String,
    pub commits_in_window: u32,
    #[cfg_attr(feature = "ts-bindings", ts(type = "number | null"))]
    pub last_commit_epoch: Option<i64>,
    pub inactive_over_30_days: bool,
    /// `false` for a checkout with no configured upstream at all — distinct from `ahead_count`,
    /// which only has meaning when an upstream exists.
    pub has_upstream: bool,
    pub ahead_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct WeeklyActivityReport {
    pub schema_version: u32,
    #[cfg_attr(feature = "ts-bindings", ts(type = "number"))]
    pub window_start_epoch: i64,
    #[cfg_attr(feature = "ts-bindings", ts(type = "number"))]
    pub window_end_epoch: i64,
    pub timezone_label: String,
    pub repos: Vec<RepoActivitySummary>,
    pub incomplete: bool,
    /// Which trusted checkouts are shallow clones, so their history stops at a fetch boundary:
    /// their commit counts are real but truncated, and are never presented as a complete history.
    pub truncated_checkouts: Vec<String>,
    /// Which trusted checkouts' history could not be read at all (provenance) — distinct from
    /// `incomplete`, which only says *whether* anything was unreadable, not *what*.
    pub unavailable_checkouts: Vec<String>,
}
