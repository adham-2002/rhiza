use spidergit_domain::{IpcError, IpcErrorCode};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReviewFingerprint {
    pub operation: String,
    pub target_id: String,
    pub head_oid: String,
    pub index_tree: String,
    pub message_digest: String,
    /// `user.name`/`user.email` as configured at preview time — changing Git identity between
    /// preview and confirm invalidates the review, since the eventual commit's author would
    /// otherwise silently differ from what was reviewed.
    pub author_identity: String,
    /// The current branch name (`--abbrev-ref HEAD`) at preview time — catches a branch rename
    /// that doesn't itself move `HEAD` (e.g. `git branch -m`), which `head_oid` alone would miss.
    pub branch: String,
    /// A digest of each selected path's *current working-tree content* at preview time. Unlike
    /// `index_tree` (a snapshot of the already-staged index, which says nothing about a selected
    /// file that hasn't been staged yet), this catches a selected file being edited again between
    /// preview and confirm — otherwise the new content would be silently committed as if it had
    /// been reviewed.
    pub selected_files_digest: String,
}

struct StoredReview {
    fingerprint: WriteReviewFingerprint,
    expires_at: Instant,
}

/// Short-lived, single-use review approval store.
/// Any external change to HEAD/index or replay of a consumed review fails with `StaleReview`.
#[derive(Default)]
pub struct ReviewStore {
    reviews: Mutex<HashMap<String, StoredReview>>,
}

impl ReviewStore {
    pub fn issue(
        &self,
        review_id: String,
        fingerprint: WriteReviewFingerprint,
        ttl: Duration,
    ) -> String {
        self.reviews.lock().expect("review lock").insert(
            review_id.clone(),
            StoredReview {
                fingerprint,
                expires_at: Instant::now() + ttl,
            },
        );
        review_id
    }

    pub fn consume_and_verify(
        &self,
        review_id: &str,
        current: &WriteReviewFingerprint,
    ) -> Result<(), IpcError> {
        let Some(stored) = self.reviews.lock().expect("review lock").remove(review_id) else {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "Review approval is missing or already used; preview again.",
                false,
            ));
        };
        if Instant::now() > stored.expires_at {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "Review approval has expired; preview again.",
                false,
            ));
        }
        if &stored.fingerprint != current {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "Repository state changed after preview; review again before confirming.",
                false,
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_store_is_single_use_and_invalidates_on_changed_index() {
        let store = ReviewStore::default();
        let fp = WriteReviewFingerprint {
            operation: "commit".into(),
            target_id: "c1".into(),
            head_oid: "aaa".into(),
            index_tree: "bbb".into(),
            message_digest: "ccc".into(),
            author_identity: "Fixture <fixture@example.invalid>".into(),
            branch: "main".into(),
            selected_files_digest: "ddd".into(),
        };
        store.issue("rev-1".into(), fp.clone(), Duration::from_secs(60));

        // Changed index tree fails with StaleReview
        let mut changed = fp.clone();
        changed.index_tree = "modified".into();
        let err = store.consume_and_verify("rev-1", &changed).unwrap_err();
        assert_eq!(err.code, IpcErrorCode::StaleReview);

        // Single-use: second attempt also fails with StaleReview
        store.issue("rev-2".into(), fp.clone(), Duration::from_secs(60));
        assert!(store.consume_and_verify("rev-2", &fp).is_ok());
        assert_eq!(
            store.consume_and_verify("rev-2", &fp).unwrap_err().code,
            IpcErrorCode::StaleReview
        );
    }
}
