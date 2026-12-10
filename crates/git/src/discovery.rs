use spidergit_domain::{
    DEFAULT_EXCLUSIONS, DiscoveredEntry, DiscoveryIssue, DiscoveryReport, LocalItemKind,
    ManifestKind, normalize_canonical_key,
};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub max_depth: u32,
    pub extra_exclusions: Vec<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            max_depth: spidergit_domain::DEFAULT_SCAN_DEPTH,
            extra_exclusions: Vec::new(),
        }
    }
}

fn is_reparse_or_symlink(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

fn is_excluded_name(name: &str, extra: &HashSet<String>) -> bool {
    let lower = name.to_ascii_lowercase();
    // SpiderGit's own disposable staging/ownership artifacts (e.g. clone's
    // `.spidergit-clone-staging-<nanos>`) must never be discovered as a real checkout or plain
    // folder — an orphaned one left by a crash between "clone succeeded" and "promoted" would
    // otherwise surface under its temporary name as a stray catalog entry.
    if lower.starts_with(".spidergit-") {
        return true;
    }
    DEFAULT_EXCLUSIONS
        .iter()
        .any(|ex| ex.eq_ignore_ascii_case(&lower))
        || extra.contains(&lower)
}

fn detect_manifest(dir: &Path) -> Option<ManifestKind> {
    if dir.join("package.json").is_file() {
        return Some(ManifestKind::Node);
    }
    if dir.join("pyproject.toml").is_file() || dir.join("requirements.txt").is_file() {
        return Some(ManifestKind::Python);
    }
    if dir.join("Cargo.toml").is_file() {
        return Some(ManifestKind::Rust);
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.ends_with(".sln") || s.ends_with(".csproj") {
                return Some(ManifestKind::DotNet);
            }
        }
    }
    None
}

fn is_bare_repo(dir: &Path) -> bool {
    let head = dir.join("HEAD");
    let objects = dir.join("objects");
    let config = dir.join("config");
    if !(head.is_file() && objects.is_dir() && config.is_file()) {
        return false;
    }
    std::fs::read_to_string(&config)
        .map(|text| {
            text.lines().any(|line| {
                let trimmed = line.trim().to_ascii_lowercase();
                trimmed == "bare = true" || trimmed == "bare=true"
            })
        })
        .unwrap_or(false)
}

/// Validates a `.git` gitfile (`gitdir: ...`) and resolves its common Git directory key.
fn validate_gitfile(checkout_dir: &Path, gitfile: &Path) -> Result<(String, bool), String> {
    let raw = std::fs::read_to_string(gitfile).map_err(|_| "Unreadable .git file".to_string())?;
    let first = raw.lines().next().unwrap_or_default().trim();
    let target_str = first
        .strip_prefix("gitdir:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Malformed .git gitfile (missing gitdir:)".to_string())?;

    let target_path = if Path::new(target_str).is_absolute() {
        PathBuf::from(target_str)
    } else {
        checkout_dir.join(target_str)
    };

    if !target_path.is_dir() {
        return Err("Broken .git gitfile target does not exist".to_string());
    }

    let canonical_gitdir = std::fs::canonicalize(&target_path)
        .map_err(|_| "Cannot resolve .git gitfile target".to_string())?;

    // Check for linked worktree (`commondir` file inside `.git/worktrees/<name>`).
    let commondir_file = canonical_gitdir.join("commondir");
    if commondir_file.is_file() {
        let rel = std::fs::read_to_string(&commondir_file)
            .map_err(|_| "Unreadable worktree commondir".to_string())?;
        let common_path = canonical_gitdir.join(rel.trim());
        let canonical_common = std::fs::canonicalize(&common_path)
            .map_err(|_| "Broken worktree commondir target".to_string())?;
        return Ok((
            normalize_canonical_key(&canonical_common.to_string_lossy()),
            true,
        ));
    }

    Ok((
        normalize_canonical_key(&canonical_gitdir.to_string_lossy()),
        false,
    ))
}

/// Breadth-first discovery from depth 0 up to `options.max_depth`.
/// Stops at Git boundaries, skips reparse points and excluded directories,
/// reports broken gitfiles and permission failures individually.
pub fn scan_root_bfs(root: &Path, options: &ScanOptions) -> Result<DiscoveryReport, String> {
    let canonical_root =
        std::fs::canonicalize(root).map_err(|_| "Root directory is unavailable".to_string())?;
    let root_canonical_key = normalize_canonical_key(&canonical_root.to_string_lossy());

    let extra_set: HashSet<String> = options
        .extra_exclusions
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();

    let mut entries = Vec::new();
    let mut issues = Vec::new();
    let mut excluded_count = 0u32;
    let mut visited = HashSet::new();
    let mut queue: VecDeque<(PathBuf, u32, bool)> = VecDeque::new();
    queue.push_back((canonical_root.clone(), 0, false));

    while let Some((dir, depth, inside_manifest_project)) = queue.pop_front() {
        let canonical_key = normalize_canonical_key(&dir.to_string_lossy());
        if !visited.insert(canonical_key.clone()) {
            continue;
        }

        let display_path = dir
            .to_string_lossy()
            .strip_prefix(r"\\?\")
            .unwrap_or(&dir.to_string_lossy())
            .to_string();

        // 1. Check for Git checkout (.git directory or gitfile).
        let dot_git = dir.join(".git");
        if dot_git.exists() {
            if dot_git.is_dir() {
                let common_key = std::fs::canonicalize(&dot_git)
                    .map(|p| normalize_canonical_key(&p.to_string_lossy()))
                    .unwrap_or_else(|_| format!("{canonical_key}/.git"));
                entries.push(DiscoveredEntry {
                    display_path,
                    canonical_key,
                    common_git_dir_key: Some(common_key),
                    volume_file_id: None,
                    kind: LocalItemKind::Checkout,
                    manifest: detect_manifest(&dir),
                    linked_worktree: false,
                });
            } else if dot_git.is_file() {
                match validate_gitfile(&dir, &dot_git) {
                    Ok((common_key, linked_worktree)) => {
                        entries.push(DiscoveredEntry {
                            display_path,
                            canonical_key,
                            common_git_dir_key: Some(common_key),
                            volume_file_id: None,
                            kind: LocalItemKind::Checkout,
                            manifest: detect_manifest(&dir),
                            linked_worktree,
                        });
                    }
                    Err(msg) => {
                        issues.push(DiscoveryIssue {
                            display_path,
                            code: "corrupt_gitfile".to_string(),
                            safe_message: msg,
                        });
                    }
                }
            }
            // Stop descending at Git boundaries.
            continue;
        }

        // 2. Check for bare Git repository.
        if is_bare_repo(&dir) {
            entries.push(DiscoveredEntry {
                display_path,
                canonical_key: canonical_key.clone(),
                common_git_dir_key: Some(canonical_key),
                volume_file_id: None,
                kind: LocalItemKind::BareRepo,
                manifest: None,
                linked_worktree: false,
            });
            continue;
        }

        // 3. Check for non-Git manifest project candidate (avoid duplicate nested manifests).
        let mut now_in_manifest = inside_manifest_project;
        if depth > 0
            && !inside_manifest_project
            && let Some(manifest) = detect_manifest(&dir)
        {
            entries.push(DiscoveredEntry {
                display_path: display_path.clone(),
                canonical_key: canonical_key.clone(),
                common_git_dir_key: None,
                volume_file_id: None,
                kind: LocalItemKind::PlainFolder,
                manifest: Some(manifest),
                linked_worktree: false,
            });
            now_in_manifest = true;
        }

        if depth >= options.max_depth {
            continue;
        }

        let read_dir = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                issues.push(DiscoveryIssue {
                    display_path,
                    code: "permission_denied".to_string(),
                    safe_message: "Directory could not be read.".to_string(),
                });
                continue;
            }
        };

        let mut children: Vec<PathBuf> = Vec::new();
        for item in read_dir.flatten() {
            let child_path = item.path();
            if is_reparse_or_symlink(&child_path) {
                excluded_count += 1;
                continue;
            }
            if !child_path.is_dir() {
                continue;
            }
            let name = item.file_name().to_string_lossy().to_string();
            if is_excluded_name(&name, &extra_set) {
                excluded_count += 1;
                continue;
            }
            children.push(child_path);
        }
        children.sort();
        for child in children {
            queue.push_back((child, depth + 1, now_in_manifest));
        }
    }

    Ok(DiscoveryReport {
        root_canonical: root_canonical_key,
        entries,
        issues,
        excluded_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::paths_overlap;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-disc-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn bfs_discovers_checkouts_bare_repos_worktrees_broken_gitfiles_and_manifests() {
        let root = temp_root("bfs");

        // 1. Standard Git checkout with nested node_modules (must not descend into checkout or node_modules).
        let repo_a = root.join("repo-a");
        std::fs::create_dir_all(repo_a.join(".git")).expect("repo-a .git");
        std::fs::create_dir_all(repo_a.join("packages").join("nested-repo").join(".git"))
            .expect("nested .git inside repo-a");

        // 2. Linked worktree via gitfile + commondir.
        let wt_gitdir = repo_a.join(".git").join("worktrees").join("wt1");
        std::fs::create_dir_all(&wt_gitdir).expect("wt gitdir");
        std::fs::write(wt_gitdir.join("commondir"), "../..").expect("commondir");
        let repo_wt = root.join("repo-wt");
        std::fs::create_dir_all(&repo_wt).expect("repo-wt");
        std::fs::write(
            repo_wt.join(".git"),
            format!("gitdir: {}\n", wt_gitdir.to_string_lossy()),
        )
        .expect("wt gitfile");

        // 3. Broken gitfile.
        let broken = root.join("broken-wt");
        std::fs::create_dir_all(&broken).expect("broken");
        std::fs::write(broken.join(".git"), "gitdir: ./does-not-exist\n").expect("broken gitfile");

        // 4. Bare repository.
        let bare = root.join("mirror.git");
        std::fs::create_dir_all(bare.join("objects")).expect("bare objects");
        std::fs::write(bare.join("HEAD"), "ref: refs/heads/main\n").expect("bare HEAD");
        std::fs::write(bare.join("config"), "[core]\n\tbare = true\n").expect("bare config");

        // 5. Excluded subtree containing a repo (must be skipped).
        std::fs::create_dir_all(root.join("node_modules").join("dep-repo").join(".git"))
            .expect("excluded repo");

        // 6. Node monorepo (non-Git) with nested package.json (grouped under parent).
        let mono = root.join("node-mono");
        std::fs::create_dir_all(mono.join("packages").join("sub")).expect("mono");
        std::fs::write(mono.join("package.json"), "{}").expect("mono pkg");
        std::fs::write(mono.join("packages").join("sub").join("package.json"), "{}")
            .expect("sub pkg");

        // 7. Python folder, .NET folder, and plain notes directory (no manifest -> not auto-added).
        let py = root.join("py-app");
        std::fs::create_dir_all(&py).expect("py");
        std::fs::write(py.join("pyproject.toml"), "").expect("pyproject");

        let dotnet = root.join("dotnet-app");
        std::fs::create_dir_all(&dotnet).expect("dotnet");
        std::fs::write(dotnet.join("App.sln"), "").expect("sln");

        let plain = root.join("plain-notes");
        std::fs::create_dir_all(&plain).expect("plain");
        std::fs::write(plain.join("notes.txt"), "hello").expect("notes");

        let report = scan_root_bfs(&root, &ScanOptions::default()).expect("scan");

        let checkouts: Vec<_> = report
            .entries
            .iter()
            .filter(|e| e.kind == LocalItemKind::Checkout)
            .collect();
        let bare_repos: Vec<_> = report
            .entries
            .iter()
            .filter(|e| e.kind == LocalItemKind::BareRepo)
            .collect();
        let folders: Vec<_> = report
            .entries
            .iter()
            .filter(|e| e.kind == LocalItemKind::PlainFolder)
            .collect();

        // repo-a + repo-wt only (nested-repo inside repo-a and node_modules/dep-repo excluded)
        assert_eq!(checkouts.len(), 2);
        assert!(checkouts.iter().any(|c| c.linked_worktree));
        assert_eq!(
            checkouts[0].common_git_dir_key,
            checkouts[1].common_git_dir_key
        );

        assert_eq!(bare_repos.len(), 1);
        // node-mono (grouped once), py-app, dotnet-app (plain-notes excluded)
        assert_eq!(folders.len(), 3);
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].code, "corrupt_gitfile");
        assert!(report.excluded_count >= 1);

        // Overlap detection (case-insensitive Windows drive letters)
        assert!(paths_overlap(
            "C:\\Work\\Projects",
            "c:\\work\\projects\\sub"
        ));
        assert!(!paths_overlap("C:\\Work\\App1", "C:\\Work\\App2"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn orphaned_clone_staging_directory_is_never_discovered_as_a_checkout() {
        // Simulates a crash between "git clone succeeded" and "promoted to its final name": an
        // orphaned staging directory, complete with a real `.git`, left sitting under a
        // registered root. It must never surface as a stray checkout under its temporary name.
        let root = temp_root("orphan-staging");
        let staging = root.join(".spidergit-clone-staging-1234567890");
        std::fs::create_dir_all(staging.join(".git")).expect("orphaned staging .git");
        std::fs::write(root.join(".spidergit-clone-staging-1234567890.owned"), "")
            .expect("orphaned ownership marker");

        let report = scan_root_bfs(&root, &ScanOptions::default()).expect("scan");
        assert!(
            report.entries.is_empty(),
            "an orphaned staging directory must not be discovered: {:?}",
            report.entries
        );
        assert!(report.excluded_count >= 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
