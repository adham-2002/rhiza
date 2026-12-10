use spidergit_domain::ManifestKind;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnboardError {
    NestedInsideGitRepo,
    ContainsChildGitRepo,
    Io(String),
}

/// Checks ancestors (up to `stop_at_root` if provided) and immediate descendants to prevent accidental nested Git repositories.
pub fn verify_plain_folder_for_init(
    folder: &Path,
    stop_at_root: Option<&Path>,
) -> Result<(), OnboardError> {
    let mut cur = Some(folder);
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return Err(OnboardError::NestedInsideGitRepo);
        }
        if stop_at_root.is_some_and(|root| dir == root) {
            break;
        }
        cur = dir.parent();
    }
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join(".git").exists() {
                return Err(OnboardError::ContainsChildGitRepo);
            }
        }
    }
    Ok(())
}

pub fn gitignore_template(manifest: ManifestKind) -> &'static str {
    match manifest {
        ManifestKind::Node => "node_modules/\ndist/\n.env\n.env.local\n*.log\n",
        ManifestKind::Python => "__pycache__/\n.venv/\nvenv/\n*.pyc\n.env\n",
        ManifestKind::DotNet => "bin/\nobj/\n.vs/\n*.user\n.env\n",
        ManifestKind::Rust => "target/\n.env\n",
    }
}

/// Creates `.gitignore` exclusively (`create_new(true)`), returning `Ok(false)` if it already exists
/// so pre-existing ignore rules are never overwritten.
pub fn create_gitignore_if_missing(
    folder: &Path,
    manifest: ManifestKind,
) -> Result<bool, OnboardError> {
    let path = folder.join(".gitignore");
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            file.write_all(gitignore_template(manifest).as_bytes())
                .map_err(|e| OnboardError::Io(e.to_string()))?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(OnboardError::Io(e.to_string())),
    }
}

/// Plan 15.1's "show a diff for manual merge with existing rules" — a pure, non-mutating
/// computation of which template lines `existing_gitignore` is missing, in template order. Never
/// writes anything; `create_gitignore_if_missing` already leaves an existing file completely
/// untouched, and this stays that way — the caller decides what, if anything, to do with the
/// returned lines.
pub fn gitignore_merge_diff(existing_gitignore: &str, manifest: ManifestKind) -> Vec<String> {
    let existing_lines: std::collections::HashSet<&str> = existing_gitignore
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    gitignore_template(manifest)
        .lines()
        .filter(|template_line| !existing_lines.contains(template_line.trim()))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboard_blocks_nesting_and_preserves_existing_gitignore() {
        let root = std::env::temp_dir().join(format!(
            "spidergit-onboard-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let nested = root.join("parent").join("child");
        std::fs::create_dir_all(root.join("parent").join(".git")).expect("parent git");
        std::fs::create_dir_all(&nested).expect("child");
        assert_eq!(
            verify_plain_folder_for_init(&nested, Some(&root)),
            Err(OnboardError::NestedInsideGitRepo)
        );

        let clean = root.join("plain-app");
        std::fs::create_dir_all(&clean).expect("plain");
        assert!(verify_plain_folder_for_init(&clean, Some(&root)).is_ok());

        // Pre-existing .gitignore must survive untouched.
        std::fs::write(clean.join(".gitignore"), "custom-rule/\n").expect("existing gitignore");
        assert!(!create_gitignore_if_missing(&clean, ManifestKind::Node).expect("skip existing"));
        assert_eq!(
            std::fs::read_to_string(clean.join(".gitignore")).unwrap(),
            "custom-rule/\n"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn gitignore_merge_diff_lists_only_missing_template_lines_in_template_order() {
        let existing = "custom-rule/\n.env\n*.log\n";
        let diff = gitignore_merge_diff(existing, ManifestKind::Node);
        // Node's template is "node_modules/\ndist/\n.env\n.env.local\n*.log\n" — .env and *.log
        // are already present (in any order/position), node_modules/, dist/, and .env.local are
        // not.
        assert_eq!(diff, vec!["node_modules/", "dist/", ".env.local"]);
    }

    #[test]
    fn gitignore_merge_diff_is_empty_when_every_template_line_is_already_present() {
        let existing = "target/\n.env\nextra-custom-rule/\n";
        assert!(gitignore_merge_diff(existing, ManifestKind::Rust).is_empty());
    }
}
