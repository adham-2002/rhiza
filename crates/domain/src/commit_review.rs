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
}
