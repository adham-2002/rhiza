use spidergit_domain::{DiscoveryReport, TrustState, normalize_canonical_key, paths_overlap};
use spidergit_git::{ScanOptions, scan_root_bfs};
use spidergit_storage::{Catalog, StorageError};
use std::path::Path;

#[derive(Debug)]
pub enum DiscoveryServiceError {
    OverlappingRoot(String),
    ScanFailed(String),
    Storage(StorageError),
}

impl From<StorageError> for DiscoveryServiceError {
    fn from(value: StorageError) -> Self {
        Self::Storage(value)
    }
}

/// Registers a root after checking ancestor/descendant overlap against active roots.
pub fn register_root_checked(
    catalog: &Catalog,
    workspace_id: &str,
    path: &Path,
    depth: i64,
) -> Result<String, DiscoveryServiceError> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|_| DiscoveryServiceError::ScanFailed("Root path unavailable".to_string()))?;
    let canonical_key = normalize_canonical_key(&canonical.to_string_lossy());
    let display_path = canonical
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .unwrap_or(&canonical.to_string_lossy())
        .to_string();

    let mut stmt = catalog
        .connection()
        .prepare(
            "SELECT r.canonical_path, w.label
             FROM root r
             JOIN workspace w ON w.id = r.workspace_id
             WHERE r.enabled = 1",
        )
        .map_err(StorageError::from)?;
    let existing: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(StorageError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StorageError::from)?;

    if let Some((_, ws_label)) = existing
        .iter()
        .find(|(ex, _)| paths_overlap(ex, &canonical_key))
    {
        return Err(DiscoveryServiceError::OverlappingRoot(ws_label.clone()));
    }

    let root_id =
        catalog.register_root(workspace_id, &canonical_key, &display_path, "local", depth)?;
    Ok(root_id)
}

/// Detaches a root from catalog scope only — leaves all files on disk untouched.
pub fn detach_root(catalog: &Catalog, root_id: &str) -> Result<usize, StorageError> {
    let rows = catalog.connection().execute(
        "UPDATE root SET enabled = 0, updated_at = datetime('now') WHERE id = ?1",
        [root_id],
    )?;
    Ok(rows)
}

/// Scans a registered root and persists discovered items as `Untrusted` (new) or refreshes seen generation.
pub fn scan_and_persist_root(
    catalog: &Catalog,
    root_id: &str,
    root_path: &Path,
    options: &ScanOptions,
    generation: i64,
) -> Result<DiscoveryReport, DiscoveryServiceError> {
    let report = scan_root_bfs(root_path, options).map_err(DiscoveryServiceError::ScanFailed)?;
    for entry in &report.entries {
        catalog.upsert_local_item(
            root_id,
            None,
            &entry.display_path,
            &entry.canonical_key,
            entry.common_git_dir_key.as_deref(),
            entry.kind,
            TrustState::Untrusted,
            generation,
        )?;
    }
    catalog.mark_unseen_after_complete_scan(root_id, generation)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_rejects_overlap_and_detach_preserves_files_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-app-disc-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let sub = dir.join("nested");
        std::fs::create_dir_all(sub.join(".git")).expect("create nested repo");

        let catalog = Catalog::open_in_memory().expect("catalog");
        let ws = catalog.create_workspace("Work", None).expect("ws");

        let root_id = register_root_checked(&catalog, &ws, &dir, 3).expect("register root");

        // Overlapping nested path must be rejected.
        let overlap = register_root_checked(&catalog, &ws, &sub, 3);
        assert!(matches!(
            overlap,
            Err(DiscoveryServiceError::OverlappingRoot(_))
        ));

        // Scan persists the nested checkout.
        let report = scan_and_persist_root(&catalog, &root_id, &dir, &ScanOptions::default(), 1)
            .expect("scan");
        assert_eq!(report.entries.len(), 1);

        // Detaching root removes catalog scope only, leaving disk files intact.
        assert_eq!(detach_root(&catalog, &root_id).expect("detach"), 1);
        assert!(sub.join(".git").is_dir());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
