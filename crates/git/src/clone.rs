use std::collections::HashSet;
use std::path::{Path, PathBuf};

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// How many `<name>-2`, `<name>-3`, ... suffixes to try before giving up on a suggestion.
const MAX_ALTERNATIVE_ATTEMPTS: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClonePlanError {
    ReservedWindowsName(String),
    PathTraversal(String),
    /// A conflicting destination, plus one suggested alternative folder name if a free one was
    /// found nearby (plan 13.1: "offer one destination change per conflict").
    DestinationExists(PathBuf, Option<String>),
    CaseCollision(String, Option<String>),
    /// `root` itself is a symlink or reparse point — rejected at plan time rather than only
    /// discovered later when the real checkout is verified at execution.
    ReparsePointRoot(PathBuf),
    /// `root` rejected a disposable write probe.
    RootNotWritable(PathBuf),
}

#[cfg(windows)]
fn is_reparse_or_symlink(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
fn is_reparse_or_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Probes `root` for write access with a disposable marker file — the same shape of check
/// `clone_repository` already performs for its own staging ownership record, done here so a
/// permission problem surfaces at plan time, not only after a clone has already started.
fn check_root_writable(root: &Path) -> Result<(), ClonePlanError> {
    let probe = root.join(format!(
        ".spidergit-write-probe-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(_) => Err(ClonePlanError::RootNotWritable(root.to_path_buf())),
    }
}

/// Finds a free, non-colliding `<base_name>-2`, `<base_name>-3`, ... folder name under `root`,
/// or `None` if nothing was free within `MAX_ALTERNATIVE_ATTEMPTS` tries.
fn suggest_alternative(
    root: &Path,
    base_name: &str,
    seen_lower: &HashSet<String>,
) -> Option<String> {
    for n in 2..=MAX_ALTERNATIVE_ATTEMPTS {
        let candidate = format!("{base_name}-{n}");
        if seen_lower.contains(&candidate.to_ascii_lowercase()) {
            continue;
        }
        if !root.join(&candidate).exists() {
            return Some(candidate);
        }
    }
    None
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
/// any existing directory (including existing empty folders), a reparse-point/symlinked `root`,
/// and a `root` that rejects a write probe. A conflict carries one suggested alternative folder
/// name when a free one was found nearby (plan 13.1: "offer one destination change per
/// conflict").
pub fn plan_clone_destinations(
    root: &Path,
    folder_names: &[String],
) -> Result<Vec<PathBuf>, ClonePlanError> {
    if is_reparse_or_symlink(root) {
        return Err(ClonePlanError::ReparsePointRoot(root.to_path_buf()));
    }
    check_root_writable(root)?;

    let mut seen_lower = HashSet::new();
    let mut destinations = Vec::with_capacity(folder_names.len());

    for name in folder_names {
        validate_folder_segment(name)?;
        let lower = name.to_ascii_lowercase();
        if !seen_lower.insert(lower.clone()) {
            let suggestion = suggest_alternative(root, name, &seen_lower);
            return Err(ClonePlanError::CaseCollision(name.clone(), suggestion));
        }
        let target = root.join(name);
        if target.exists() {
            let suggestion = suggest_alternative(root, name, &seen_lower);
            return Err(ClonePlanError::DestinationExists(target, suggestion));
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
            Err(ClonePlanError::CaseCollision(_, _))
        ));
        assert!(matches!(
            plan_clone_destinations(&root, &["already-empty".into()]),
            Err(ClonePlanError::DestinationExists(_, _))
        ));
        assert_eq!(
            plan_clone_destinations(&root, &["fresh-repo".into()])
                .expect("valid")
                .len(),
            1
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn clone_plan_suggests_one_free_alternative_name_on_conflict() {
        let root = std::env::temp_dir().join(format!(
            "spidergit-clone-plan-alt-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("repo")).expect("create occupied dir");
        std::fs::create_dir_all(root.join("repo-2")).expect("create occupied alt dir");

        let err = plan_clone_destinations(&root, &["repo".into()]).unwrap_err();
        match err {
            ClonePlanError::DestinationExists(_, suggestion) => {
                // "repo-2" is also occupied, so the next free one ("repo-3") must be offered.
                assert_eq!(suggestion, Some("repo-3".to_string()));
            }
            other => panic!("expected DestinationExists, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn clone_plan_rejects_a_reparse_point_root() {
        let base = std::env::temp_dir().join(format!(
            "spidergit-clone-plan-reparse-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let real_dir = base.join("real");
        let junction_root = base.join("junction-root");
        std::fs::create_dir_all(&real_dir).expect("create real dir");

        let status = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction_root.to_string_lossy(),
                &real_dir.to_string_lossy(),
            ])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            assert!(matches!(
                plan_clone_destinations(&junction_root, &["repo".into()]),
                Err(ClonePlanError::ReparsePointRoot(_))
            ));
        }
        // If junction creation isn't available in this environment, there's nothing to assert —
        // the non-reparse path is already covered by every other test in this module.

        let _ = std::fs::remove_dir_all(&base);
    }
}
