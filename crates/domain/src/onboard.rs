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

/// Read-only preview of what `publish_repository` would do: which private repository it would
/// create, on which account, from what first commit, and what would stop the run right now.
/// Talks to no provider and writes nothing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct PublishPreview {
    pub checkout_id: String,
    pub folder_label: String,
    pub account_id: String,
    pub account_label: String,
    pub provider: crate::ProviderKind,
    pub owner_id: String,
    pub repo_slug: String,
    /// The visibility publish requests and then verifies: always `private`.
    pub visibility: String,
    /// `owner/slug`, ready to show before anything is created.
    pub target: String,
    pub needs_init: bool,
    pub gitignore_exists: bool,
    pub gitignore_missing_lines: Vec<String>,
    pub file_count: u32,
    pub file_count_capped: bool,
    /// Whether `HEAD` already resolves, i.e. whether there is a reviewed commit to publish.
    pub has_commit: bool,
    /// The one thing that would stop the run right now, if anything would.
    pub blocking_issue: Option<String>,
    /// Set when the provider says a repository with this name already exists, so the caller can
    /// offer an explicit choice instead of letting the create call fail on the collision.
    pub existing_repository: Option<String>,
}
