use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum BulkOperationKind {
    Refresh,
    Fetch,
    Clone,
    SafeFastForward,
    MetadataAssign,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum BulkRowDisposition {
    Eligible,
    Blocked(String),
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkTargetInput {
    pub checkout_id: String,
    pub common_git_dir_key: Option<String>,
    pub remote_name: Option<String>,
    pub missing: bool,
    pub diverged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BulkPreviewRow {
    pub checkout_id: String,
    pub disposition: BulkRowDisposition,
    /// What this row would change, in the user's own terms, so a confirmation can show the change
    /// before it happens. `None` for operations whose effect is the operation itself.
    pub detail: Option<String>,
}

/// What a bulk metadata assignment should write, field by field. `Some` assigns that value to
/// every selected item; `None` leaves the field as it is, the way an empty form field means "don't
/// change". Both fields are the ones the per-item inspector already edits, so bulk assignment adds
/// no new concept: a note and a pin, and both are reversible by assigning them again.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BulkMetadataPatch {
    pub note: Option<String>,
    pub pinned: Option<bool>,
}

impl BulkMetadataPatch {
    pub fn is_empty(&self) -> bool {
        self.note.is_none() && self.pinned.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BatchItemResult {
    pub checkout_id: String,
    pub succeeded: bool,
    pub message: Option<String>,
}

/// Live counts for the batch that is running, so the UI can say where it has got to instead of
/// only telling you when it finished. `finished` is false only while a batch is in flight, and
/// `queued + running + succeeded + failed` always equals `total`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BatchProgress {
    /// The running operation's journal name (`batch_refresh`, `batch_fetch`, `batch_pull`), or
    /// empty when nothing is running.
    pub operation: String,
    pub total: u32,
    pub queued: u32,
    pub running: u32,
    pub succeeded: u32,
    pub failed: u32,
    pub finished: bool,
}

impl Default for BatchProgress {
    fn default() -> Self {
        Self {
            operation: String::new(),
            total: 0,
            queued: 0,
            running: 0,
            succeeded: 0,
            failed: 0,
            finished: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct BatchExecutionReport {
    pub batch_id: String,
    pub total: u32,
    pub succeeded: u32,
    pub failed: u32,
    pub skipped: u32,
    pub results: Vec<BatchItemResult>,
}

/// Builds a frozen, deduplicated batch preview. Bulk commit, push and deletion are excluded by type.
pub fn preview_bulk_operation(
    op: BulkOperationKind,
    targets: &[BulkTargetInput],
) -> Vec<BulkPreviewRow> {
    let mut seen_ids = HashSet::new();
    let mut seen_fetch_keys = HashSet::new();
    let mut rows = Vec::with_capacity(targets.len());

    for t in targets {
        if !seen_ids.insert(t.checkout_id.clone()) {
            rows.push(BulkPreviewRow {
                checkout_id: t.checkout_id.clone(),
                detail: None,
                disposition: BulkRowDisposition::Skipped("Duplicate selection".to_string()),
            });
            continue;
        }
        if t.missing {
            rows.push(BulkPreviewRow {
                checkout_id: t.checkout_id.clone(),
                detail: None,
                disposition: BulkRowDisposition::Blocked("Checkout path is missing".to_string()),
            });
            continue;
        }
        if matches!(op, BulkOperationKind::SafeFastForward) && t.diverged {
            rows.push(BulkPreviewRow {
                checkout_id: t.checkout_id.clone(),
                detail: None,
                disposition: BulkRowDisposition::Blocked(
                    "Branch diverged; fast-forward only".to_string(),
                ),
            });
            continue;
        }
        if matches!(op, BulkOperationKind::Fetch)
            && let (Some(git_dir), Some(remote)) = (&t.common_git_dir_key, &t.remote_name)
            && !seen_fetch_keys.insert((git_dir.clone(), remote.clone()))
        {
            rows.push(BulkPreviewRow {
                checkout_id: t.checkout_id.clone(),
                detail: None,
                disposition: BulkRowDisposition::Skipped(
                    "Deduplicated fetch for shared common Git directory".to_string(),
                ),
            });
            continue;
        }

        rows.push(BulkPreviewRow {
            checkout_id: t.checkout_id.clone(),
            detail: None,
            disposition: BulkRowDisposition::Eligible,
        });
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_preview_deduplicates_fetch_and_blocks_missing_or_diverged() {
        let targets = vec![
            BulkTargetInput {
                checkout_id: "c1".into(),
                common_git_dir_key: Some("c:/repo/.git".into()),
                remote_name: Some("origin".into()),
                missing: false,
                diverged: false,
            },
            BulkTargetInput {
                checkout_id: "c2".into(),
                common_git_dir_key: Some("c:/repo/.git".into()),
                remote_name: Some("origin".into()),
                missing: false,
                diverged: false,
            },
            BulkTargetInput {
                checkout_id: "c3".into(),
                common_git_dir_key: None,
                remote_name: None,
                missing: true,
                diverged: false,
            },
        ];

        let preview = preview_bulk_operation(BulkOperationKind::Fetch, &targets);
        assert_eq!(preview.len(), 3);
        assert_eq!(preview[0].disposition, BulkRowDisposition::Eligible);
        assert!(matches!(
            preview[1].disposition,
            BulkRowDisposition::Skipped(_)
        ));
        assert!(matches!(
            preview[2].disposition,
            BulkRowDisposition::Blocked(_)
        ));
    }
}
