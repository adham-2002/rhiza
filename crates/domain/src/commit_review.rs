use serde::{Deserialize, Serialize};

/// Result of reviewing a proposed commit: a short-lived, single-use review id bound to the
/// exact HEAD, index tree, and message reviewed. Must be presented to a confirm step before
/// anything is actually staged or committed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct CommitPreview {
    pub review_id: String,
    pub staged_paths: Vec<String>,
    /// The change set this commit would record for those paths, as unified diff text: tracked
    /// changes straight from Git, and files Git has never seen rendered as new-file hunks. It is
    /// computed from exactly the state the review id is bound to, so a stale review can never
    /// show a diff that differs from what `confirm_commit` would write.
    pub diff: String,
    /// True when the diff was cut at the preview cap rather than shown in full.
    pub diff_truncated: bool,
    /// Effective author identity that will be used for this commit (e.g. from workspace settings).
    pub author_label: Option<String>,
    /// Explicit warning when the workspace has no author identity set and Git config will be used.
    pub identity_warning: Option<String>,
}
