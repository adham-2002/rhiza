use crate::{CheckoutStatus, LocalItemKind, ProviderKind, TrustState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct WorkspaceSummary {
    pub id: String,
    pub label: String,
    pub identity_ref: Option<String>,
    pub root_count: u32,
    pub item_count: u32,
    pub project_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ProjectSummary {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub archived: bool,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct SavedViewSummary {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub filter_json: String,
    pub sort_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ProviderRepoItem {
    pub external_id: String,
    pub full_name: String,
    pub name: String,
    pub clone_url: String,
    pub web_url: Option<String>,
    pub visibility: String,
    pub archived: bool,
    pub default_branch: Option<String>,
    pub cloned_locally: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct DiffOutput {
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct TagSummary {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ActionJournalItem {
    pub id: String,
    pub operation: String,
    pub state: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub error_code: Option<String>,
    pub redacted_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BranchSummary {
    pub name: String,
    pub is_current: bool,
    pub upstream: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct StashSummary {
    pub index: u32,
    pub reference: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CheckoutRefs {
    pub branches: Vec<BranchSummary>,
    pub stashes: Vec<StashSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ProviderAccountSummary {
    pub id: String,
    pub provider: ProviderKind,
    pub instance_key: String,
    pub label: String,
    pub last_success_at: Option<String>,
}

/// Who a connected provider account is, for the account row: the handle the provider uses, the
/// display name it reports, and the avatar as a data URL the webview can paint under its CSP.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ProviderAccountIdentity {
    pub login: String,
    pub display_name: String,
    pub avatar_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct RootSummary {
    pub id: String,
    pub workspace_id: String,
    pub display_path: String,
    pub depth: u32,
    pub item_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct InventoryRow {
    pub id: String,
    pub root_id: String,
    pub project_id: Option<String>,
    pub tag_ids: Vec<String>,
    pub name: String,
    pub display_path: String,
    pub kind: LocalItemKind,
    pub trust: TrustState,
    pub status: Option<CheckoutStatus>,
    pub last_commit_author: Option<String>,
    pub last_commit_subject: Option<String>,
    #[cfg_attr(feature = "ts-bindings", ts(type = "number | null"))]
    pub last_commit_epoch: Option<i64>,
    pub remote_web_url: Option<String>,
    pub scanned_at: Option<String>,
    pub last_error: Option<String>,
    pub needs_attention: bool,
    pub note: Option<String>,
    pub pinned: bool,
    pub version: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub project_type: Option<String>,
    pub lifecycle: Option<String>,
    pub cadence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct DashboardSnapshot {
    pub active_workspace_id: String,
    pub workspaces: Vec<WorkspaceSummary>,
    pub projects: Vec<ProjectSummary>,
    pub tags: Vec<TagSummary>,
    pub saved_views: Vec<SavedViewSummary>,
    pub accounts: Vec<ProviderAccountSummary>,
    pub roots: Vec<RootSummary>,
    pub rows: Vec<InventoryRow>,
    pub total_checkouts: u32,
    pub needs_attention_count: u32,
    pub plain_folders_count: u32,
}
