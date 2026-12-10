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

/// What a push review is bound to. Anything that changes which commits would leave the machine â€”
/// a new local commit, a different remote or remote branch â€” invalidates the review, so a push
/// can only ever send what the preview listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushReviewFingerprint {
    pub target_id: String,
    pub source_oid: String,
    pub remote: String,
    pub remote_branch: String,
}

struct StoredReview {
    fingerprint: WriteReviewFingerprint,
    expires_at: Instant,
}

struct StoredPushReview {
    fingerprint: PushReviewFingerprint,
    expires_at: Instant,
}

/// Short-lived, single-use review approval store.
/// Any external change to HEAD/index or replay of a consumed review fails with `StaleReview`.
#[derive(Default)]
pub struct ReviewStore {
    reviews: Mutex<HashMap<String, StoredReview>>,
    push_reviews: Mutex<HashMap<String, StoredPushReview>>,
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

    /// Same single-use, TTL-bound contract as `issue`, for a reviewed push rather than a reviewed
    /// commit. Kept as its own map so a commit review id can never be replayed as a push approval.
    pub fn issue_push(
        &self,
        review_id: String,
        fingerprint: PushReviewFingerprint,
        ttl: Duration,
    ) -> String {
        self.push_reviews.lock().expect("push review lock").insert(
            review_id.clone(),
            StoredPushReview {
                fingerprint,
                expires_at: Instant::now() + ttl,
            },
        );
        review_id
    }

    pub fn consume_push_and_verify(
        &self,
        review_id: &str,
        current: &PushReviewFingerprint,
    ) -> Result<(), IpcError> {
        let Some(stored) = self
            .push_reviews
            .lock()
            .expect("push review lock")
            .remove(review_id)
        else {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "Push review is missing or already used; preview the push again.",
                false,
            ));
        };
        if Instant::now() > stored.expires_at {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "Push review has expired; preview the push again.",
                false,
            ));
        }
        if &stored.fingerprint != current {
            return Err(IpcError::new(
                IpcErrorCode::StaleReview,
                "The repository or the remote moved after the preview; review the push again.",
                false,
            ));
        }
        Ok(())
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

    #[test]
    fn push_review_is_single_use_and_invalidates_when_the_source_oid_moves() {
        let store = ReviewStore::default();
        let fp = PushReviewFingerprint {
            target_id: "c1".into(),
            source_oid: "aaa".into(),
            remote: "origin".into(),
            remote_branch: "main".into(),
        };
        store.issue_push("push-1".into(), fp.clone(), Duration::from_secs(60));

        let mut moved = fp.clone();
        moved.source_oid = "bbb".into();
        assert_eq!(
            store
                .consume_push_and_verify("push-1", &moved)
                .unwrap_err()
                .code,
            IpcErrorCode::StaleReview
        );

        store.issue_push("push-2".into(), fp.clone(), Duration::from_secs(60));
        assert!(store.consume_push_and_verify("push-2", &fp).is_ok());
        assert_eq!(
            store
                .consume_push_and_verify("push-2", &fp)
                .unwrap_err()
                .code,
            IpcErrorCode::StaleReview
        );

        // A commit review id can never be spent as a push approval.
        assert_eq!(
            store
                .consume_push_and_verify("rev-1", &fp)
                .unwrap_err()
                .code,
            IpcErrorCode::StaleReview
        );
    }
}
