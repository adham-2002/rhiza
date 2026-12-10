use serde::{Deserialize, Serialize};

/// What a push is about to do, reviewed before anything leaves the machine.
///
/// Plan 14.3 keeps "preview first publication and tracking" as a step of its own: this is the
/// reviewed half of a push. `review_id` is bound to the exact HEAD, remote and remote branch the
/// preview was computed from, so confirming after any of them moved fails as a stale review
/// instead of pushing something nobody was shown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct PushPreview {
    pub review_id: String,
    pub remote: String,
    pub remote_branch: String,
    pub local_branch: String,
    /// The local OID the push would send (`HEAD` at preview time).
    pub source_oid: String,
    /// The remote branch's current tip, resolved with `ls-remote` while previewing. `None` means
    /// the push would create the branch rather than update it.
    pub old_remote_oid: Option<String>,
    /// Outgoing commits, newest first, as "<short oid> <subject>", capped with
    /// `commits_truncated` set when there are more.
    pub commits: Vec<String>,
    pub commits_truncated: bool,
    /// True when this push would also set upstream tracking for the branch.
    pub sets_upstream: bool,
}
