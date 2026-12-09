use std::collections::HashSet;
use std::path::{Path, PathBuf};

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClonePlanError {
    ReservedWindowsName(String),
    PathTraversal(String),
    DestinationExists(PathBuf),
    CaseCollision(String),
}

/// Validates a clone destination folder name against Windows reserved names and traversal.
pub fn validate_folder_segment(segment: &str) -> Result<(), ClonePlanError> {
    let trimmed = segment.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
    {
        return Err(ClonePlanError::PathTraversal(segment.to_string()));
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
        return Err(ClonePlanError::ReservedWindowsName(segment.to_string()));
    }
    Ok(())
}

/// Plans clone destinations under `root`, rejecting reserved names, case-insensitive collisions,
/// and any existing directory (including existing empty folders).
pub fn plan_clone_destinations(
    root: &Path,
    folder_names: &[String],
) -> Result<Vec<PathBuf>, ClonePlanError> {
    let mut seen_lower = HashSet::new();
    let mut destinations = Vec::with_capacity(folder_names.len());

    for name in folder_names {
        validate_folder_segment(name)?;
        let lower = name.to_ascii_lowercase();
        if !seen_lower.insert(lower.clone()) {
            return Err(ClonePlanError::CaseCollision(name.clone()));
        }
        let target = root.join(name);
        if target.exists() {
            return Err(ClonePlanError::DestinationExists(target));
        }
        destinations.push(target);
    }

    Ok(destinations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_plan_rejects_reserved_names_case_collisions_and_existing_empty_folders() {
        let root = std::env::temp_dir().join(format!(
            "spidergit-clone-plan-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("already-empty")).expect("create empty dir");

        assert!(matches!(
            plan_clone_destinations(&root, &["CON".into()]),
            Err(ClonePlanError::ReservedWindowsName(_))
        ));
        assert!(matches!(
            plan_clone_destinations(&root, &["App".into(), "app".into()]),
            Err(ClonePlanError::CaseCollision(_))
        ));
        assert!(matches!(
            plan_clone_destinations(&root, &["already-empty".into()]),
            Err(ClonePlanError::DestinationExists(_))
        ));
        assert_eq!(
            plan_clone_destinations(&root, &["fresh-repo".into()])
                .expect("valid")
                .len(),
            1
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
