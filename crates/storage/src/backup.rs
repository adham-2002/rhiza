use crate::migrate::{CURRENT_SCHEMA_VERSION, current_schema_version};
use crate::{Catalog, StorageError};
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

pub const METADATA_EXPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportedAnnotation {
    pub target_kind: String,
    pub target_id: String,
    pub note: String,
    pub pinned: bool,
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportedTag {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub normalized_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetadataExport {
    pub schema_version: u32,
    pub annotations: Vec<ExportedAnnotation>,
    pub tags: Vec<ExportedTag>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportConflict {
    pub entity: String,
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub new_annotations: usize,
    pub new_tags: usize,
    pub conflicts: Vec<ImportConflict>,
}

/// Performs a consistent SQLite online backup to `dest_path`.
pub fn online_backup(src: &Connection, dest_path: &Path) -> Result<(), StorageError> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut dst = Connection::open(dest_path)?;
    let backup = Backup::new(src, &mut dst)?;
    backup.run_to_completion(64, Duration::from_millis(5), None)?;
    Ok(())
}

/// Verifies integrity, schema version, and foreign keys of a SQLite file.
pub fn verify_database_file(path: &Path) -> Result<u32, StorageError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(StorageError::IntegrityFailure(integrity));
    }

    let fk_errors: i64 = {
        let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
        let mut rows = stmt.query([])?;
        let mut count = 0i64;
        while rows.next()?.is_some() {
            count += 1;
        }
        count
    };
    if fk_errors > 0 {
        return Err(StorageError::IntegrityFailure(format!(
            "{fk_errors} foreign key violation(s) detected"
        )));
    }

    let version = current_schema_version(&conn)?;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::FutureSchema {
            found: version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    Ok(version)
}

/// Restores a backup into a temporary sibling file, verifies integrity/schema/FKs, closes handles,
/// and swaps it into `target_path`.
pub fn restore_verified_backup(
    backup_path: &Path,
    target_path: &Path,
) -> Result<u32, StorageError> {
    let staging = target_path.with_extension("restore.tmp");
    if staging.exists() {
        std::fs::remove_file(&staging)?;
    }

    {
        let src = Connection::open_with_flags(backup_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        online_backup(&src, &staging)?;
    }

    let version = match verify_database_file(&staging) {
        Ok(v) => v,
        Err(err) => {
            let _ = std::fs::remove_file(&staging);
            return Err(err);
        }
    };

    if target_path.exists() {
        std::fs::remove_file(target_path)?;
    }
    std::fs::rename(&staging, target_path)?;
    Ok(version)
}

pub fn export_metadata(catalog: &Catalog) -> Result<MetadataExport, StorageError> {
    let conn = catalog.connection();
    let mut ann_stmt = conn.prepare(
        "SELECT target_kind, target_id, note, pinned, revision FROM annotation ORDER BY target_kind, target_id",
    )?;
    let annotations = ann_stmt
        .query_map([], |row| {
            Ok(ExportedAnnotation {
                target_kind: row.get(0)?,
                target_id: row.get(1)?,
                note: row.get(2)?,
                pinned: row.get::<_, i64>(3)? != 0,
                revision: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut tag_stmt = conn.prepare(
        "SELECT id, workspace_id, label, normalized_label FROM tag ORDER BY workspace_id, normalized_label",
    )?;
    let tags = tag_stmt
        .query_map([], |row| {
            Ok(ExportedTag {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                label: row.get(2)?,
                normalized_label: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(MetadataExport {
        schema_version: METADATA_EXPORT_VERSION,
        annotations,
        tags,
    })
}

pub fn preview_metadata_import(
    catalog: &Catalog,
    export: &MetadataExport,
) -> Result<ImportPreview, StorageError> {
    if export.schema_version != METADATA_EXPORT_VERSION {
        return Err(StorageError::UnsupportedExportVersion(
            export.schema_version,
        ));
    }

    let conn = catalog.connection();
    let mut new_annotations = 0usize;
    let mut new_tags = 0usize;
    let mut conflicts = Vec::new();

    for ann in &export.annotations {
        let existing: Option<(String, i64)> = conn
            .query_row(
                "SELECT note, revision FROM annotation WHERE target_kind = ?1 AND target_id = ?2",
                rusqlite::params![ann.target_kind, ann.target_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok();

        match existing {
            Some((existing_note, _)) if existing_note != ann.note => {
                conflicts.push(ImportConflict {
                    entity: "annotation".to_string(),
                    key: format!("{}:{}", ann.target_kind, ann.target_id),
                    reason: "Existing note differs from imported note".to_string(),
                });
            }
            Some(_) => {}
            None => new_annotations += 1,
        }
    }

    for tag in &export.tags {
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM tag WHERE workspace_id = ?1 AND normalized_label = ?2",
                rusqlite::params![tag.workspace_id, tag.normalized_label],
                |row| row.get(0),
            )
            .ok();

        match existing {
            Some(existing_id) if existing_id != tag.id => {
                conflicts.push(ImportConflict {
                    entity: "tag".to_string(),
                    key: format!("{}:{}", tag.workspace_id, tag.normalized_label),
                    reason: "Tag label already exists under a different ID".to_string(),
                });
            }
            Some(_) => {}
            None => new_tags += 1,
        }
    }

    Ok(ImportPreview {
        new_annotations,
        new_tags,
        conflicts,
    })
}
