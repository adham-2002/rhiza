use crate::StorageError;
use rusqlite::Connection;

pub const CURRENT_SCHEMA_VERSION: u32 = 2;

pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "001_catalog",
        sql: include_str!("../migrations/001_catalog.sql"),
    },
    Migration {
        version: 2,
        name: "002_settings",
        sql: include_str!("../migrations/002_settings.sql"),
    },
];

pub fn current_schema_version(conn: &Connection) -> Result<u32, StorageError> {
    let table_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
        [],
        |row| row.get(0),
    )?;
    if table_exists == 0 {
        return Ok(0);
    }

    let version: Option<u32> =
        conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })?;
    Ok(version.unwrap_or(0))
}

pub fn apply_migrations(
    conn: &mut Connection,
    migrations: &[Migration],
) -> Result<u32, StorageError> {
    let max_supported = migrations.iter().map(|m| m.version).max().unwrap_or(0);
    let existing = current_schema_version(conn)?;
    if existing > max_supported {
        return Err(StorageError::FutureSchema {
            found: existing,
            supported: max_supported,
        });
    }

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;

    let mut applied = existing;
    for migration in migrations {
        if migration.version <= applied {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, datetime('now'))",
            rusqlite::params![migration.version, migration.name],
        )?;
        tx.commit()?;
        applied = migration.version;
    }

    Ok(applied)
}

pub fn verify_readonly_schema(conn: &Connection) -> Result<u32, StorageError> {
    let found = current_schema_version(conn)?;
    if found == 0 {
        return Err(StorageError::UninitializedSchema);
    }
    if found > CURRENT_SCHEMA_VERSION {
        return Err(StorageError::FutureSchema {
            found,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    Ok(found)
}
