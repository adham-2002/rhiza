pub mod backup;
pub mod journal;
pub mod migrate;
pub mod organization;

use rusqlite::{Connection, OpenFlags, params};
use spidergit_domain::{AnnotationTargetKind, LocalItemKind, ProviderKind, TrustState};
use std::path::Path;
use thiserror::Error;
use uuid::Uuid;

pub const DEFAULT_BUSY_TIMEOUT_MS: u32 = 5_000;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database schema version {found} is newer than supported version {supported}")]
    FutureSchema { found: u32, supported: u32 },
    #[error("Database schema is not initialized")]
    UninitializedSchema,
    #[error("Database integrity check failed: {0}")]
    IntegrityFailure(String),
    #[error("Unsupported metadata export version: {0}")]
    UnsupportedExportVersion(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservationRecord {
    pub local_item_id: String,
    pub schema_version: u32,
    pub generation: i64,
    pub scanned_at: String,
    pub elapsed_ms: i64,
    pub status_json: String,
    pub last_attempt_at: String,
    pub last_error_code: Option<String>,
    pub last_error_message: Option<String>,
}

pub struct Catalog {
    conn: Connection,
}

impl Catalog {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        configure_rw_connection(&conn)?;
        migrate::apply_migrations(&mut conn, migrate::MIGRATIONS)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", DEFAULT_BUSY_TIMEOUT_MS)?;
        migrate::apply_migrations(&mut conn, migrate::MIGRATIONS)?;
        Ok(Self { conn })
    }

    pub fn open_readonly(path: &Path) -> Result<Self, StorageError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", DEFAULT_BUSY_TIMEOUT_MS)?;
        migrate::verify_readonly_schema(&conn)?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn create_workspace(
        &self,
        label: &str,
        identity_ref: Option<&str>,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO workspace (id, label, identity_ref, created_at, updated_at)
             VALUES (?1, ?2, ?3, datetime('now'), datetime('now'))",
            params![id, label, identity_ref],
        )?;
        Ok(id)
    }

    pub fn register_root(
        &self,
        workspace_id: &str,
        canonical_path: &str,
        display_path: &str,
        filesystem_key: &str,
        depth: i64,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO root (id, workspace_id, canonical_path, display_path, filesystem_key, depth, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), datetime('now'))",
            params![id, workspace_id, canonical_path, display_path, filesystem_key, depth],
        )?;
        Ok(id)
    }

    pub fn create_repository(
        &self,
        workspace_id: &str,
        project_id: Option<&str>,
        label: &str,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO repository (id, workspace_id, project_id, label, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'), datetime('now'))",
            params![id, workspace_id, project_id, label],
        )?;
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_local_item(
        &self,
        root_id: &str,
        repo_id: Option<&str>,
        display_path: &str,
        canonical_key: &str,
        common_git_dir_key: Option<&str>,
        kind: LocalItemKind,
        trust: TrustState,
        generation: i64,
    ) -> Result<String, StorageError> {
        if let Ok(existing_id) = self.conn.query_row::<String, _, _>(
            "SELECT id FROM local_item WHERE canonical_key = ?1 AND detached_at IS NULL",
            params![canonical_key],
            |row| row.get(0),
        ) {
            self.conn.execute(
                "UPDATE local_item
                 SET display_path = ?1, repo_id = COALESCE(?2, repo_id),
                     common_git_dir_key = COALESCE(?3, common_git_dir_key),
                     last_seen_generation = MAX(last_seen_generation, ?4),
                     missing_since = NULL,
                     updated_at = datetime('now')
                 WHERE id = ?5",
                params![
                    display_path,
                    repo_id,
                    common_git_dir_key,
                    generation,
                    existing_id
                ],
            )?;
            return Ok(existing_id);
        }

        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO local_item (id, root_id, repo_id, display_path, canonical_key, common_git_dir_key, kind, trust, last_seen_generation, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, datetime('now'), datetime('now'))",
            params![
                id,
                root_id,
                repo_id,
                display_path,
                canonical_key,
                common_git_dir_key,
                kind.as_str(),
                trust.as_str(),
                generation
            ],
        )?;
        Ok(id)
    }

    pub fn upsert_endpoint(
        &self,
        provider: ProviderKind,
        instance_key: &str,
        external_id: &str,
        namespace_path: &str,
        repo_id: Option<&str>,
    ) -> Result<String, StorageError> {
        if let Ok(existing_id) = self.conn.query_row::<String, _, _>(
            "SELECT id FROM endpoint WHERE provider = ?1 AND instance_key = ?2 AND external_id = ?3",
            params![provider.as_str(), instance_key, external_id],
            |row| row.get(0),
        ) {
            self.conn.execute(
                "UPDATE endpoint SET namespace_path = ?1, repo_id = COALESCE(?2, repo_id), updated_at = datetime('now')
                 WHERE id = ?3",
                params![namespace_path, repo_id, existing_id],
            )?;
            return Ok(existing_id);
        }

        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO endpoint (id, provider, instance_key, external_id, namespace_path, repo_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), datetime('now'))",
            params![
                id,
                provider.as_str(),
                instance_key,
                external_id,
                namespace_path,
                repo_id
            ],
        )?;
        Ok(id)
    }

    pub fn set_annotation(
        &self,
        target_kind: AnnotationTargetKind,
        target_id: &str,
        note: &str,
        pinned: bool,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO annotation (target_kind, target_id, note, pinned, revision, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, datetime('now'))
             ON CONFLICT(target_kind, target_id) DO UPDATE SET
               note = excluded.note,
               pinned = excluded.pinned,
               revision = annotation.revision + 1,
               updated_at = datetime('now')",
            params![target_kind.as_str(), target_id, note, i64::from(pinned)],
        )?;
        Ok(())
    }

    /// Reads a device-wide key/value preference (e.g. a launcher command template). Not tied to
    /// any workspace.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        match self.conn.query_row(
            "SELECT value FROM app_setting WHERE key = ?1",
            params![key],
            |row| row.get(0),
        ) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Upserts a device-wide key/value preference.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT INTO app_setting (key, value, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn create_tag(&self, workspace_id: &str, label: &str) -> Result<String, StorageError> {
        let normalized = label.trim().to_lowercase();
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO tag (id, workspace_id, label, normalized_label, created_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'))",
            params![id, workspace_id, label.trim(), normalized],
        )?;
        Ok(id)
    }

    /// Transactionally updates the latest successful observation ONLY if `generation` is newer
    /// than or equal to the persisted generation. Returns `true` if accepted.
    pub fn upsert_observation_success(
        &mut self,
        local_item_id: &str,
        schema_version: u32,
        generation: i64,
        scanned_at: &str,
        elapsed_ms: i64,
        status_json: &str,
    ) -> Result<bool, StorageError> {
        let tx = self.conn.transaction()?;
        let existing_gen: Option<i64> = tx
            .query_row(
                "SELECT generation FROM observation WHERE local_item_id = ?1",
                params![local_item_id],
                |row| row.get(0),
            )
            .ok();

        if let Some(current) = existing_gen
            && generation < current
        {
            tx.commit()?;
            return Ok(false);
        }

        tx.execute(
            "INSERT INTO observation (local_item_id, schema_version, generation, scanned_at, elapsed_ms, status_json, last_attempt_at, last_error_code, last_error_message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?4, NULL, NULL)
             ON CONFLICT(local_item_id) DO UPDATE SET
               schema_version = excluded.schema_version,
               generation = excluded.generation,
               scanned_at = excluded.scanned_at,
               elapsed_ms = excluded.elapsed_ms,
               status_json = excluded.status_json,
               last_attempt_at = excluded.last_attempt_at,
               last_error_code = NULL,
               last_error_message = NULL",
            params![
                local_item_id,
                schema_version,
                generation,
                scanned_at,
                elapsed_ms,
                status_json
            ],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Records a failed scan attempt independently without overwriting the last successful snapshot.
    pub fn record_observation_error(
        &self,
        local_item_id: &str,
        attempt_at: &str,
        error_code: &str,
        safe_message: &str,
    ) -> Result<bool, StorageError> {
        let updated = self.conn.execute(
            "UPDATE observation
             SET last_attempt_at = ?1, last_error_code = ?2, last_error_message = ?3
             WHERE local_item_id = ?4",
            params![attempt_at, error_code, safe_message, local_item_id],
        )?;
        Ok(updated > 0)
    }

    pub fn get_observation(
        &self,
        local_item_id: &str,
    ) -> Result<Option<ObservationRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT local_item_id, schema_version, generation, scanned_at, elapsed_ms, status_json,
                    last_attempt_at, last_error_code, last_error_message
             FROM observation WHERE local_item_id = ?1",
        )?;
        let mut rows = stmt.query(params![local_item_id])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(ObservationRecord {
            local_item_id: row.get(0)?,
            schema_version: row.get(1)?,
            generation: row.get(2)?,
            scanned_at: row.get(3)?,
            elapsed_ms: row.get(4)?,
            status_json: row.get(5)?,
            last_attempt_at: row.get(6)?,
            last_error_code: row.get(7)?,
            last_error_message: row.get(8)?,
        }))
    }

    /// Marks unseen items under `root_id` as missing ONLY after a complete scoped enumeration.
    pub fn mark_unseen_after_complete_scan(
        &self,
        root_id: &str,
        completed_generation: i64,
    ) -> Result<usize, StorageError> {
        let affected = self.conn.execute(
            "UPDATE local_item
             SET missing_since = COALESCE(missing_since, datetime('now')),
                 updated_at = datetime('now')
             WHERE root_id = ?1 AND detached_at IS NULL AND last_seen_generation < ?2",
            params![root_id, completed_generation],
        )?;
        Ok(affected)
    }

    /// Clears disposable Git/provider caches while keeping all user organization, links and notes intact.
    pub fn clear_disposable_caches(&mut self) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM observation", [])?;
        tx.execute("DELETE FROM endpoint_access", [])?;
        tx.commit()?;
        Ok(())
    }
}

fn configure_rw_connection(conn: &Connection) -> Result<(), StorageError> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "busy_timeout", DEFAULT_BUSY_TIMEOUT_MS)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{
        export_metadata, online_backup, preview_metadata_import, restore_verified_backup,
    };
    use crate::migrate::Migration;

    fn temp_db_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("spidergit-{name}-{}.sqlite", Uuid::new_v4()))
    }

    #[test]
    fn catalog_supports_two_copies_of_one_repo_and_two_providers_sharing_id_17() {
        let catalog = Catalog::open_in_memory().expect("open catalog");
        let ws = catalog.create_workspace("Work", None).expect("workspace");
        let root = catalog
            .register_root(&ws, "c:/work", "C:\\Work", "vol-1", 3)
            .expect("root");
        let repo = catalog
            .create_repository(&ws, None, "app")
            .expect("repository");

        // Two checkouts of the same logical repository remain independently addressable.
        let copy_a = catalog
            .upsert_local_item(
                &root,
                Some(&repo),
                "C:\\Work\\app-a",
                "c:/work/app-a",
                Some("c:/work/app-a/.git"),
                LocalItemKind::Checkout,
                TrustState::Trusted,
                1,
            )
            .expect("copy a");
        let copy_b = catalog
            .upsert_local_item(
                &root,
                Some(&repo),
                "C:\\Work\\app-b",
                "c:/work/app-b",
                Some("c:/work/app-b/.git"),
                LocalItemKind::Checkout,
                TrustState::Trusted,
                1,
            )
            .expect("copy b");
        assert_ne!(copy_a, copy_b);

        // Repeated upsert of copy_a is idempotent and returns the same stable ID.
        let copy_a_again = catalog
            .upsert_local_item(
                &root,
                Some(&repo),
                "C:\\Work\\app-a",
                "c:/work/app-a",
                Some("c:/work/app-a/.git"),
                LocalItemKind::Checkout,
                TrustState::Trusted,
                2,
            )
            .expect("idempotent copy a");
        assert_eq!(copy_a, copy_a_again);

        // Two providers/hosts sharing external numeric ID "17" stay distinct.
        let gh_ep = catalog
            .upsert_endpoint(
                ProviderKind::Github,
                "github.com",
                "17",
                "acme/app",
                Some(&repo),
            )
            .expect("github endpoint 17");
        let gl_ep = catalog
            .upsert_endpoint(
                ProviderKind::Gitlab,
                "gitlab.example.com",
                "17",
                "acme/app",
                Some(&repo),
            )
            .expect("gitlab endpoint 17");
        assert_ne!(gh_ep, gl_ep);

        // Invalid foreign key link fails.
        let fk_err = catalog.register_root("nonexistent-ws", "c:/bad", "C:\\Bad", "vol-1", 3);
        assert!(fk_err.is_err(), "expected foreign key violation");
    }

    #[test]
    fn settings_default_to_none_then_round_trip_and_upsert_overwrites() {
        let catalog = Catalog::open_in_memory().expect("open catalog");

        assert_eq!(catalog.get_setting("launcher.ide").expect("read"), None);

        catalog
            .set_setting("launcher.ide", "cursor {path}")
            .expect("set");
        assert_eq!(
            catalog.get_setting("launcher.ide").expect("read"),
            Some("cursor {path}".to_string())
        );

        // Setting the same key again overwrites rather than erroring or duplicating.
        catalog
            .set_setting("launcher.ide", "subl {path}")
            .expect("overwrite");
        assert_eq!(
            catalog.get_setting("launcher.ide").expect("read"),
            Some("subl {path}".to_string())
        );

        // A different key is independent.
        assert_eq!(
            catalog.get_setting("launcher.terminal").expect("read"),
            None
        );
    }

    #[test]
    fn cache_ownership_blocks_stale_generation_and_preserves_metadata_on_clear() {
        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        let ws = catalog.create_workspace("Personal", None).expect("ws");
        let root = catalog
            .register_root(&ws, "c:/dev", "C:\\Dev", "vol-1", 3)
            .expect("root");
        let item = catalog
            .upsert_local_item(
                &root,
                None,
                "C:\\Dev\\notes",
                "c:/dev/notes",
                None,
                LocalItemKind::Checkout,
                TrustState::Trusted,
                5,
            )
            .expect("item");

        catalog
            .set_annotation(
                AnnotationTargetKind::LocalItem,
                &item,
                "Keep this note",
                true,
            )
            .expect("annotation");

        // Newer scan generation 10 succeeds.
        assert!(
            catalog
                .upsert_observation_success(
                    &item,
                    1,
                    10,
                    "2026-12-08T10:00:00Z",
                    42,
                    r#"{"staged":1}"#
                )
                .expect("gen 10")
        );

        // Older scan generation 8 finishing late must NOT overwrite generation 10.
        assert!(
            !catalog
                .upsert_observation_success(
                    &item,
                    1,
                    8,
                    "2026-12-08T09:59:00Z",
                    50,
                    r#"{"staged":0}"#
                )
                .expect("gen 8 rejected")
        );

        // Disconnected drive error updates attempt/error independently without losing last success.
        assert!(
            catalog
                .record_observation_error(
                    &item,
                    "2026-12-08T10:05:00Z",
                    "unavailable",
                    "Root drive unavailable"
                )
                .expect("record error")
        );

        let obs = catalog
            .get_observation(&item)
            .expect("get obs")
            .expect("obs exists");
        assert_eq!(obs.generation, 10);
        assert_eq!(obs.status_json, r#"{"staged":1}"#);
        assert_eq!(obs.last_error_code.as_deref(), Some("unavailable"));

        // Clearing disposable caches deletes observations while preserving notes & items.
        catalog.clear_disposable_caches().expect("clear caches");
        assert!(
            catalog
                .get_observation(&item)
                .expect("obs cleared")
                .is_none()
        );

        let exported = export_metadata(&catalog).expect("export metadata");
        assert_eq!(exported.annotations.len(), 1);
        assert_eq!(exported.annotations[0].note, "Keep this note");
    }

    #[test]
    fn recovery_rolls_back_failed_migration_supports_concurrent_reader_and_restores_backup() {
        let db_path = temp_db_path("recovery");
        let backup_path = temp_db_path("backup");

        let mut catalog = Catalog::open(&db_path).expect("open db");
        let ws = catalog.create_workspace("Main", None).expect("ws");
        let tag_id = catalog.create_tag(&ws, "Priority").expect("tag");
        catalog
            .set_annotation(
                AnnotationTargetKind::Project,
                "proj-1",
                "Important note",
                true,
            )
            .expect("note");

        // Take online backup before upgrade.
        online_backup(catalog.connection(), &backup_path).expect("online backup");

        // Concurrent read-only reader (simulating MCP) can read while DB is open.
        let reader = Catalog::open_readonly(&db_path).expect("concurrent readonly reader");
        let exported = export_metadata(&reader).expect("export from reader");
        assert_eq!(exported.tags.len(), 1);
        assert_eq!(exported.tags[0].id, tag_id);
        drop(reader);

        // Inject a failing migration one version past what's already applied; transaction must
        // roll back cleanly.
        let failing_migrations = &[Migration {
            version: migrate::CURRENT_SCHEMA_VERSION + 1,
            name: "999_bad",
            sql: "CREATE TABLE partial_table (id TEXT PRIMARY KEY); INVALID SQL HERE;",
        }];
        let err = migrate::apply_migrations(&mut catalog.conn, failing_migrations);
        assert!(err.is_err(), "expected failing migration to error");

        // Verify partial_table was rolled back and the previously-applied schema version is
        // intact.
        let partial_exists: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'partial_table'",
                [],
                |row| row.get(0),
            )
            .expect("check rollback");
        assert_eq!(partial_exists, 0);
        assert_eq!(
            migrate::current_schema_version(catalog.connection()).expect("schema version"),
            migrate::CURRENT_SCHEMA_VERSION
        );

        // Preview metadata import conflict detection.
        let mut modified_export = exported.clone();
        modified_export.annotations[0].note = "Conflicting note".to_string();
        let preview = preview_metadata_import(&catalog, &modified_export).expect("preview");
        assert_eq!(preview.conflicts.len(), 1);

        // Simulate future schema version -> readonly open returns FutureSchema diagnostics error.
        catalog
            .connection()
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (99, 'future', datetime('now'))",
                [],
            )
            .expect("insert future schema");
        drop(catalog);

        let future_err = Catalog::open_readonly(&db_path);
        assert!(matches!(
            future_err,
            Err(StorageError::FutureSchema {
                found: 99,
                supported: migrate::CURRENT_SCHEMA_VERSION
            })
        ));

        // Restore verified backup and confirm notes + tags are recovered.
        let restored_version = restore_verified_backup(&backup_path, &db_path).expect("restore");
        assert_eq!(restored_version, migrate::CURRENT_SCHEMA_VERSION);

        let restored = Catalog::open_readonly(&db_path).expect("reopen restored");
        let recovered = export_metadata(&restored).expect("export recovered");
        assert_eq!(recovered.annotations.len(), 1);
        assert_eq!(recovered.annotations[0].note, "Important note");
        assert_eq!(recovered.tags.len(), 1);
        drop(restored);

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(&backup_path);
    }
}
