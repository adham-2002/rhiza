use crate::RemoteDirection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct StatusFileEntry {
    pub path: String,
    pub orig_path: Option<String>,
    pub staged: Option<String>,
    pub unstaged: Option<String>,
    pub untracked: bool,
    pub conflict: bool,
    pub submodule: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CheckoutStatus {
    pub branch_oid: Option<String>,
    pub branch_head: Option<String>,
    pub unborn: bool,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub staged: u32,
    pub unstaged: u32,
    pub untracked_entries: u32,
    pub conflicts: u32,
    pub stash_count: u32,
    pub complete: bool,
    pub entries: Vec<StatusFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CommitSummary {
    pub oid: String,
    pub short_oid: String,
    #[cfg_attr(feature = "ts-bindings", ts(type = "number"))]
    pub committer_epoch: i64,
    pub author: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct RemoteEntry {
    pub name: String,
    pub url: String,
    pub direction: RemoteDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CheckoutDetail {
    pub commits: Vec<CommitSummary>,
    pub commits_truncated: bool,
    pub changed_files: Vec<StatusFileEntry>,
    pub remotes: Vec<RemoteEntry>,
}
