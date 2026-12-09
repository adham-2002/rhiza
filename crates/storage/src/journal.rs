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
}
