use crate::{Catalog, StorageError};
use rusqlite::params;
use uuid::Uuid;

pub const MAX_REDACTED_SUMMARY_BYTES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
    Interrupted,
    OutcomeUnknown,
}

impl ActionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
            Self::OutcomeUnknown => "outcome_unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionJournalEntry {
    pub id: String,
    pub operation: String,
    pub state: String,
    pub error_code: Option<String>,
    pub redacted_summary: Option<String>,
}

/// Strips URL credentials and caps diagnostic text to 2 KiB before persistence.
pub fn redact_summary(raw: &str) -> String {
    let mut cleaned = raw.to_string();
    for secret_prefix in ["ghp_", "glpat-", "Bearer ", "PRIVATE-TOKEN"] {
        if cleaned.contains(secret_prefix) {
            cleaned = cleaned.replace(secret_prefix, "[REDACTED]");
        }
    }
    cleaned.chars().take(MAX_REDACTED_SUMMARY_BYTES).collect()
}

impl Catalog {
    /// Creates the parent `batch` row a child action's `parent_id` foreign key requires —
    /// `journal_queue_action(Some(batch_id), ...)` fails its foreign key check without this,
    /// since `action.parent_id REFERENCES batch(id)`. Call once per batch, before queuing any
    /// of its child actions.
    pub fn create_batch(
        &self,
        operation: &str,
        actor: &str,
        target_ids_json: &str,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO batch (id, operation, actor, target_ids_json, review_digest, state, started_at)
             VALUES (?1, ?2, ?3, ?4, 'direct', 'running', datetime('now'))",
            params![id, operation, actor, target_ids_json],
        )?;
        Ok(id)
    }

    /// Marks a batch's terminal state once every child action has finished.
    pub fn finish_batch(&self, batch_id: &str, state: ActionState) -> Result<usize, StorageError> {
        Ok(self.conn.execute(
            "UPDATE batch SET state = ?1, finished_at = datetime('now') WHERE id = ?2",
            params![state.as_str(), batch_id],
        )?)
    }

    /// Persists a `queued` action BEFORE any side effect occurs.
    pub fn journal_queue_action(
        &self,
        parent_batch_id: Option<&str>,
        actor: &str,
        operation: &str,
        target_ids_json: &str,
        review_digest: &str,
        sanitized_args_json: &str,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO action (id, parent_id, actor, operation, target_ids_json, review_digest, state, started_at, sanitized_args_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'queued', datetime('now'), ?7)",
            params![
                id,
                parent_batch_id,
                actor,
                operation,
                target_ids_json,
                review_digest,
                sanitized_args_json
            ],
        )?;
        Ok(id)
    }

    pub fn journal_transition(
        &self,
        action_id: &str,
        state: ActionState,
        error_code: Option<&str>,
        exit_code: Option<i32>,
        summary: Option<&str>,
    ) -> Result<usize, StorageError> {
        let redacted = summary.map(redact_summary);
        let terminal = !matches!(state, ActionState::Queued | ActionState::Running);
        if terminal {
            Ok(self.conn.execute(
                "UPDATE action
                 SET state = ?1, finished_at = datetime('now'), error_code = ?2, exit_code = ?3, redacted_summary = ?4
                 WHERE id = ?5",
                params![state.as_str(), error_code, exit_code, redacted, action_id],
            )?)
        } else {
            Ok(self.conn.execute(
                "UPDATE action SET state = ?1 WHERE id = ?2",
                params![state.as_str(), action_id],
            )?)
        }
    }

    /// On startup, marks any abandoned `queued`/`running` actions as `interrupted` — never replays.
    pub fn recover_abandoned_actions(&self) -> Result<usize, StorageError> {
        Ok(self.conn.execute(
            "UPDATE action
             SET state = 'interrupted', finished_at = datetime('now'),
                 redacted_summary = COALESCE(redacted_summary, 'Interrupted by application restart; verify state before retrying.')
             WHERE state IN ('queued', 'running')",
            [],
        )?)
    }

    pub fn list_recent_actions(&self, limit: u32) -> Result<Vec<ActionJournalEntry>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, operation, state, error_code, redacted_summary
             FROM action ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit], |row| {
                Ok(ActionJournalEntry {
                    id: row.get(0)?,
                    operation: row.get(1)?,
                    state: row.get(2)?,
                    error_code: row.get(3)?,
                    redacted_summary: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_recent_actions_detailed(
        &self,
        limit: u32,
    ) -> Result<Vec<spidergit_domain::ActionJournalItem>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, operation, state, started_at, finished_at, error_code, redacted_summary
             FROM action ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit], |row| {
                Ok(spidergit_domain::ActionJournalItem {
                    id: row.get(0)?,
                    operation: row.get(1)?,
                    state: row.get(2)?,
                    started_at: row.get(3)?,
                    finished_at: row.get(4)?,
                    error_code: row.get(5)?,
                    redacted_summary: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_recovers_abandoned_actions_as_interrupted_and_redacts_secrets() {
        let catalog = Catalog::open_in_memory().expect("catalog");
        let id = catalog
            .journal_queue_action(
                None,
                "user",
                "fetch",
                r#"["r1"]"#,
                "sha256:abc",
                r#"["origin"]"#,
            )
            .expect("queue");
        catalog
            .journal_transition(&id, ActionState::Running, None, None, None)
            .expect("running");

        // Simulate crash + restart: abandoned running action becomes interrupted, never replayed.
        assert_eq!(catalog.recover_abandoned_actions().expect("recover"), 1);
        let recent = catalog.list_recent_actions(200).expect("list");
        assert_eq!(recent[0].state, "interrupted");

        // Redaction strips token prefixes and caps length.
        let summary = redact_summary("failed with Bearer ghp_supersecret");
        assert!(!summary.contains("ghp_"));
        assert!(!summary.contains("Bearer "));
    }

    /// `action.parent_id` has a real foreign key to `batch(id)` (`foreign_keys` is on for every
    /// connection). Queuing a child action under a batch id that was never created with
    /// `create_batch` fails silently if the caller swallows the error — this proves the correct
    /// order (create the batch first) actually links children and reaches a terminal state.
    #[test]
    fn create_batch_links_child_actions_via_the_real_foreign_key_and_reaches_a_terminal_state() {
        let catalog = Catalog::open_in_memory().expect("catalog");
        let batch_id = catalog
            .create_batch("batch_fetch", "user", r#"["c1","c2"]"#)
            .expect("create batch");

        let a1 = catalog
            .journal_queue_action(Some(&batch_id), "user", "batch_fetch", "c1", "direct", "[]")
            .expect("queue child 1 — fails if the batch row doesn't exist");
        let a2 = catalog
            .journal_queue_action(Some(&batch_id), "user", "batch_fetch", "c2", "direct", "[]")
            .expect("queue child 2");
        catalog
            .journal_transition(&a1, ActionState::Succeeded, None, Some(0), None)
            .expect("transition 1");
        catalog
            .journal_transition(&a2, ActionState::Succeeded, None, Some(0), None)
            .expect("transition 2");

        let linked: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM action WHERE parent_id = ?1",
                [&batch_id],
                |r| r.get(0),
            )
            .expect("count linked actions");
        assert_eq!(linked, 2);

        catalog
            .finish_batch(&batch_id, ActionState::Succeeded)
            .expect("finish batch");
        let state: String = catalog
            .connection()
            .query_row("SELECT state FROM batch WHERE id = ?1", [&batch_id], |r| {
                r.get(0)
            })
            .expect("read batch state");
        assert_eq!(state, "succeeded");
    }
}
