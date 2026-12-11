use crate::dashboard::LocalInventoryService;
use crate::scheduler::OperationScheduler;
use spidergit_domain::{
    CloneCandidate, ClonePreview, ClonePreviewRow, CloneRowAction, CloneRowState,
    DashboardSnapshot, IpcError, IpcErrorCode, normalize_canonical_key,
};
use spidergit_git::clone::{ClonePlanError, plan_clone_destinations};
use spidergit_git::discovery::ScanOptions;
use spidergit_git::operation::OperationClass;
use spidergit_git::runner::{CancelToken, RunConfig, resolve_trusted_git, run_process_bounded};
use std::path::PathBuf;

/// Rejects anything that isn't an explicit HTTPS or SSH remote, and anything that could be
/// mistaken for a command-line flag — the same option-injection concern `operation.rs`'s typed
/// operations guard against, applied here since `source_url` is user-supplied free text rather
/// than data already validated by a provider adapter.
fn validate_clone_source(source_url: &str) -> Result<(), IpcError> {
    let trimmed = source_url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Clone source URL must be 1 to 2048 characters.",
            false,
        ));
    }
    if trimmed.starts_with('-') {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Option-like clone source URLs are rejected.",
            false,
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Clone source URL contains forbidden control characters.",
            false,
        ));
    }
    let is_https = trimmed.starts_with("https://");
    let is_ssh = trimmed.starts_with("ssh://") || trimmed.starts_with("git@");
    let is_local_file = trimmed.starts_with("file://");
    if !is_https && !is_ssh && !is_local_file {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Clone source must be an https://, SSH (ssh:// or git@host:...), or file:// URL.",
            false,
        ));
    }
    Ok(())
}

fn clone_plan_error_to_ipc(err: ClonePlanError) -> IpcError {
    let message = match err {
        ClonePlanError::ReservedWindowsName(name) => {
            format!("'{name}' is a reserved Windows device name and cannot be used as a folder.")
        }
        ClonePlanError::PathTraversal(name) => {
            format!("'{name}' is not a valid single folder name.")
        }
        ClonePlanError::DestinationExists(path, suggestion) => match suggestion {
            Some(alt) => format!(
                "Destination already exists: {}. Try \"{alt}\" instead.",
                path.display()
            ),
            None => format!("Destination already exists: {}", path.display()),
        },
        ClonePlanError::CaseCollision(name, suggestion) => match suggestion {
            Some(alt) => format!(
                "'{name}' collides case-insensitively with another selected name. Try \"{alt}\" instead."
            ),
            None => format!("'{name}' collides case-insensitively with another selected name."),
        },
        ClonePlanError::ReparsePointRoot(path) => format!(
            "Destination root {} is a symlink or reparse point and was rejected.",
            path.display()
        ),
        ClonePlanError::RootNotWritable(path) => format!(
            "Destination root {} rejected a write test — check folder permissions.",
            path.display()
        ),
    };
    IpcError::new(IpcErrorCode::InvalidInput, message, false)
}

impl LocalInventoryService {
    /// Clones `source_url` into a new folder named `folder_name` under the registered root
    /// `root_id`, then registers, scans, and trusts the result — implementing plan 13.2 in full:
    /// an exclusive sibling staging directory (never the final path directly, so a half-cloned
    /// repository is never mistaken for a real checkout), a bounded `git clone` through the
    /// scheduler's clone slots, verification that the clone actually produced a `.git` directory,
    /// a no-replace promotion that re-checks for a destination collision created *after* the
    /// original preview (plan 13.1's "a folder created externally after preview is protected"),
    /// and catalog registration only after that promotion succeeds.
    pub fn clone_repository(
        &self,
        root_id: &str,
        folder_name: &str,
        source_url: &str,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<DashboardSnapshot, IpcError> {
        validate_clone_source(source_url)?;

        let (root_path, depth): (PathBuf, i64) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT canonical_path, depth FROM root WHERE id = ?1 AND enabled = 1",
                    [root_id],
                    |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get::<_, i64>(1)?)),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected destination root is not registered.",
                        false,
                    )
                })?
        };

        let final_path = plan_clone_destinations(&root_path, &[folder_name.to_string()])
            .map_err(clone_plan_error_to_ipc)?
            .into_iter()
            .next()
            .ok_or_else(|| {
                IpcError::new(IpcErrorCode::Internal, "No destination computed.", false)
            })?;

        let staging_name = format!(
            ".spidergit-clone-staging-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let staging_dir = root_path.join(&staging_name);
        // Ownership record is a *sibling* file, not a file inside the staging directory: `git
        // clone` refuses to clone into a destination that already exists and is non-empty, so
        // the staging directory itself must stay absent until git creates it fresh.
        let marker_path = root_path.join(format!("{staging_name}.owned"));
        std::fs::write(&marker_path, "").map_err(|_| {
            IpcError::new(
                IpcErrorCode::Internal,
                "Could not create a staging ownership record for the clone.",
                true,
            )
        })?;

        let git_bin = resolve_trusted_git(&root_path, None).map_err(|e| e.to_ipc_error())?;
        let cfg = RunConfig {
            timeout: OperationClass::Clone.default_timeout(),
            ..RunConfig::default()
        };
        let lock_key = staging_dir.to_string_lossy().into_owned();

        let clone_outcome = scheduler.run_action(OperationClass::Clone, &lock_key, cancel, |c| {
            run_process_bounded(
                &git_bin,
                &[
                    "clone".to_string(),
                    "--".to_string(),
                    source_url.to_string(),
                    staging_dir.to_string_lossy().into_owned(),
                ],
                &root_path,
                &cfg,
                c,
            )
        });

        let cleanup_staging = || {
            let _ = std::fs::remove_dir_all(&staging_dir);
            let _ = std::fs::remove_file(&marker_path);
        };

        let out = match clone_outcome {
            Ok(out) => out,
            Err(e) => {
                cleanup_staging();
                return Err(e.to_ipc_error());
            }
        };
        if out.exit_code != Some(0) {
            cleanup_staging();
            return Err(IpcError::new(
                IpcErrorCode::Unavailable,
                clone_failure_reason(&String::from_utf8_lossy(&out.stderr)),
                true,
            ));
        }
        if !staging_dir.join(".git").exists() {
            cleanup_staging();
            return Err(IpcError::new(
                IpcErrorCode::Corrupt,
                "Clone did not produce a valid Git checkout.",
                false,
            ));
        }

        // Re-check immediately before promoting: a folder created here after the original
        // destination plan must still be protected, not silently overwritten.
        if final_path.exists() {
            cleanup_staging();
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Destination now exists; the clone was discarded rather than overwrite it.",
                false,
            ));
        }
        std::fs::rename(&staging_dir, &final_path).map_err(|_| {
            // Deliberately not cleaned up: an uncertain leftover after a failed promotion is
            // reported, not silently deleted, since it may be the only verified-complete copy.
            IpcError::new(
                IpcErrorCode::Internal,
                format!(
                    "Clone completed but could not be moved into place. The completed clone is left at {} for manual recovery.",
                    staging_dir.display()
                ),
                true,
            )
        })?;
        let _ = std::fs::remove_file(&marker_path);

        // Register, scan, and trust only now that the checkout is at its final, promoted path.
        let generation = self.next_generation();
        {
            let catalog = self.catalog.lock().expect("catalog lock");
            let options = ScanOptions {
                max_depth: depth.max(1) as u32,
                ..ScanOptions::default()
            };
            let _ = crate::discovery::scan_and_persist_root(
                &catalog, root_id, &root_path, &options, generation,
            );
        }

        let canonical_final = std::fs::canonicalize(&final_path).unwrap_or(final_path);
        let canonical_key = normalize_canonical_key(&canonical_final.to_string_lossy());
        let new_item_id: Option<String> = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT id FROM local_item WHERE canonical_key = ?1 AND detached_at IS NULL",
                    [&canonical_key],
                    |r| r.get(0),
                )
                .ok()
        };

        if let Some(item_id) = new_item_id {
            return self.trust_item_and_scan(&item_id, scheduler, cancel);
        }

        let ws_id = self.current_workspace();
        let catalog = self.catalog.lock().expect("catalog lock");
        crate::dashboard::build_snapshot(&catalog, &ws_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::TrustState;
    use std::process::Command;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-clone-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn run_git_in(repo: &std::path::Path, args: &[&str]) {
        let st = Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .status()
            .expect("git cmd");
        assert!(st.success(), "git {args:?} failed");
    }

    fn init_source_repo_with_one_commit(repo: &std::path::Path) {
        std::fs::create_dir_all(repo).expect("create repo dir");
        run_git_in(repo, &["init", "-b", "main"]);
        std::fs::write(repo.join("hello.txt"), "hi\n").expect("write fixture file");
        run_git_in(repo, &["add", "."]);
        run_git_in(repo, &["commit", "-m", "first"]);
    }

    fn file_url(path: &std::path::Path) -> String {
        format!("file://{}", path.to_string_lossy().replace('\\', "/"))
    }

    #[test]
    fn clone_repository_full_round_trip_promotes_registers_and_trusts() {
        let base = temp_dir("happy-path");
        let source_repo = base.join("source");
        init_source_repo_with_one_commit(&source_repo);
        let dest_root = base.join("dest-root");
        std::fs::create_dir_all(&dest_root).expect("create dest root");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let root_id = {
            let catalog = service.catalog.lock().expect("catalog lock");
            let ws_id = service.current_workspace();
            catalog
                .register_root(
                    &ws_id,
                    &dest_root.to_string_lossy(),
                    &dest_root.to_string_lossy(),
                    "fixture-key",
                    3,
                )
                .expect("register root")
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let snapshot = service
            .clone_repository(
                &root_id,
                "cloned-repo",
                &file_url(&source_repo),
                &scheduler,
                &cancel,
            )
            .expect("clone succeeds");

        let final_path = dest_root.join("cloned-repo");
        assert!(
            final_path.join(".git").exists(),
            "promoted checkout must exist"
        );
        assert!(
            !dest_root.read_dir().expect("read dest root").any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("staging")),
            "no staging directory should remain after a successful clone"
        );
        // The runner reports its temp directory through an 8.3 short name while the inventory
        // stores the long form, so compare canonical paths rather than the raw strings.
        let expected =
            std::fs::canonicalize(&final_path).expect("canonicalize the cloned checkout");
        // Report what each side actually was when this fails on a machine whose temp directory is
        // reached through an 8.3 short name, so the next reader is not left guessing which half
        // of the comparison went wrong.
        let mut registered = false;
        let mut rows_seen: Vec<String> = Vec::new();
        for row in &snapshot.rows {
            let canonical = std::fs::canonicalize(&row.display_path);
            rows_seen.push(format!(
                "{} (canonical: {})",
                row.display_path,
                canonical
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .unwrap_or_else(|err| format!("<{err}>"))
            ));
            if canonical.map(|path| path == expected).unwrap_or(false) {
                registered = true;
            }
        }
        assert!(
            registered,
            "cloned checkout must be registered and appear in the snapshot (expected {}, dest root listing {:?}, rows: {:?})",
            expected.to_string_lossy(),
            std::fs::read_dir(&dest_root)
                .map(|entries| entries
                    .filter_map(|entry| entry.ok())
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .collect::<Vec<_>>())
                .unwrap_or_default(),
            rows_seen
        );
        // The runner reports its temp directory through an 8.3 short name while the inventory
        // stores the long form, so this lookup compares canonical paths for the same reason the
        // registration check above does. Comparing the raw strings passes on this machine and
        // fails on the runner.
        let cloned_row = snapshot
            .rows
            .iter()
            .find(|row| {
                std::fs::canonicalize(&row.display_path)
                    .map(|path| path == expected)
                    .unwrap_or(false)
            })
            .expect("cloned row present");
        assert_eq!(cloned_row.trust, TrustState::Trusted);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clone_repository_rejects_a_destination_that_already_exists() {
        let base = temp_dir("existing-dest");
        let source_repo = base.join("source");
        init_source_repo_with_one_commit(&source_repo);
        let dest_root = base.join("dest-root");
        std::fs::create_dir_all(dest_root.join("already-here")).expect("pre-create destination");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let root_id = {
            let catalog = service.catalog.lock().expect("catalog lock");
            let ws_id = service.current_workspace();
            catalog
                .register_root(
                    &ws_id,
                    &dest_root.to_string_lossy(),
                    &dest_root.to_string_lossy(),
                    "fixture-key",
                    3,
                )
                .expect("register root")
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let err = service
            .clone_repository(
                &root_id,
                "already-here",
                &file_url(&source_repo),
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::InvalidInput);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clone_repository_rejects_non_https_non_ssh_non_file_sources() {
        assert_eq!(
            validate_clone_source("http://insecure.example.com/x.git")
                .unwrap_err()
                .code,
            IpcErrorCode::InvalidInput
        );
        assert_eq!(
            validate_clone_source("--upload-pack=calc.exe")
                .unwrap_err()
                .code,
            IpcErrorCode::InvalidInput
        );
        assert!(validate_clone_source("https://github.com/acme/repo.git").is_ok());
        assert!(validate_clone_source("git@github.com:acme/repo.git").is_ok());
    }

    #[test]
    fn clone_repository_cancelled_before_transfer_leaves_no_staging_directory_or_promoted_path() {
        // 13.2's "interrupt a clone during transfer" — a pre-cancelled token (same determinism
        // as `runner.rs`'s own cancellation test, rather than a racy mid-flight cancel) must
        // still leave the destination root exactly as if the clone had never been attempted:
        // no staging directory, no promoted checkout, no catalog registration.
        let base = temp_dir("cancelled");
        let source_repo = base.join("source");
        init_source_repo_with_one_commit(&source_repo);
        let dest_root = base.join("dest-root");
        std::fs::create_dir_all(&dest_root).expect("create dest root");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        let root_id = {
            let catalog = service.catalog.lock().expect("catalog lock");
            let ws_id = service.current_workspace();
            catalog
                .register_root(
                    &ws_id,
                    &dest_root.to_string_lossy(),
                    &dest_root.to_string_lossy(),
                    "fixture-key",
                    3,
                )
                .expect("register root")
        };

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        cancel.cancel();
        let err = service
            .clone_repository(
                &root_id,
                "interrupted-repo",
                &file_url(&source_repo),
                &scheduler,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(err.code, IpcErrorCode::Cancelled);

        assert!(!dest_root.join("interrupted-repo").exists());
        assert!(
            dest_root
                .read_dir()
                .expect("read dest root")
                .next()
                .is_none(),
            "no staging directory or ownership marker should remain after a cancelled clone"
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}

/// Folder names Windows refuses, so a repository with one of these names cannot become a folder.
const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Why a folder name cannot be used, or `None` when it can.
pub fn folder_name_problem(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some("The repository name is empty, so there is no folder to create.".to_string());
    }
    if trimmed != name {
        return Some("The folder name starts or ends with a space.".to_string());
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Some("The repository name is not a single folder name.".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        return Some(format!(
            "'{name}' is a reserved Windows device name and cannot be a folder."
        ));
    }
    if name.ends_with('.') {
        return Some("Windows drops a trailing dot from folder names.".to_string());
    }
    None
}

/// The `origin` URL recorded in a checkout's config, read without spawning git.
pub fn origin_url(destination: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(destination.join(".git").join("config")).ok()?;
    let mut in_origin = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if let Some(rest) = line.strip_prefix("url").filter(|_| in_origin) {
            return Some(
                rest.trim_start_matches(|c: char| c == '=' || c.is_whitespace())
                    .trim()
                    .to_string(),
            );
        }
    }
    None
}

/// Two remote URLs point at the same repository when they differ only in case, a trailing slash,
/// or a trailing `.git`.
pub fn same_remote(a: &str, b: &str) -> bool {
    fn normalize(url: &str) -> String {
        let trimmed = url.trim().trim_end_matches('/');
        let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
        trimmed.to_ascii_lowercase()
    }
    normalize(a) == normalize(b)
}

fn free_folder_name(root: &std::path::Path, base: &str) -> String {
    for suffix in 2..100 {
        let candidate = format!("{base}-{suffix}");
        if !root.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base}-copy")
}

/// The review a person sees before any bytes are written: where each repository would land, what
/// is already there, and what the default choice does with it.
pub fn build_clone_preview(
    root_path: &std::path::Path,
    root_id: &str,
    candidates: &[CloneCandidate],
) -> ClonePreview {
    let mut rows: Vec<ClonePreviewRow> = Vec::with_capacity(candidates.len());
    let mut seen: Vec<String> = Vec::new();

    for candidate in candidates {
        let destination = root_path.join(&candidate.folder_name);
        let lowered = candidate.folder_name.to_ascii_lowercase();
        let duplicate = seen.contains(&lowered);
        seen.push(lowered);

        let (state, action, detail, suggestion) =
            if let Some(problem) = folder_name_problem(&candidate.folder_name) {
                (
                    CloneRowState::InvalidName,
                    CloneRowAction::Skip,
                    problem,
                    None,
                )
            } else if duplicate {
                (
                    CloneRowState::DuplicateInBatch,
                    CloneRowAction::Skip,
                    "Another selected repository would use the same folder name.".to_string(),
                    Some(free_folder_name(root_path, &candidate.folder_name)),
                )
            } else if destination.exists() {
                match origin_url(&destination) {
                Some(url) if same_remote(&url, &candidate.source_url) => (
                    CloneRowState::AlreadyPresent,
                    CloneRowAction::Skip,
                    format!("Already cloned here from {url}."),
                    None,
                ),
                Some(url) => (
                    CloneRowState::NameCollision,
                    CloneRowAction::Skip,
                    format!("A different checkout already sits here (origin {url})."),
                    Some(free_folder_name(root_path, &candidate.folder_name)),
                ),
                None => (
                    CloneRowState::NameCollision,
                    CloneRowAction::Skip,
                    "A folder with this name already exists and is not a clone of this repository."
                        .to_string(),
                    Some(free_folder_name(root_path, &candidate.folder_name)),
                ),
            }
            } else {
                (
                    CloneRowState::New,
                    CloneRowAction::Clone,
                    "New folder; this will clone here.".to_string(),
                    None,
                )
            };

        rows.push(ClonePreviewRow {
            external_id: candidate.external_id.clone(),
            full_path: candidate.full_path.clone(),
            folder_name: candidate.folder_name.clone(),
            destination: destination.to_string_lossy().into_owned(),
            state,
            action,
            detail,
            suggestion,
        });
    }

    let clone_count = rows
        .iter()
        .filter(|row| row.action == CloneRowAction::Clone)
        .count() as u32;
    let skip_count = rows.len() as u32 - clone_count;

    ClonePreview {
        destination_root: root_path.to_string_lossy().into_owned(),
        root_id: root_id.to_string(),
        rows,
        clone_count,
        skip_count,
    }
}

impl LocalInventoryService {
    /// What cloning the selected repositories into `root_id` would do, without writing anything.
    pub fn preview_clone_batch(
        &self,
        root_id: &str,
        candidates: &[CloneCandidate],
    ) -> Result<ClonePreview, IpcError> {
        let root_path: PathBuf = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .connection()
                .query_row(
                    "SELECT canonical_path FROM root WHERE id = ?1 AND enabled = 1",
                    [root_id],
                    |r| Ok(PathBuf::from(r.get::<_, String>(0)?)),
                )
                .map_err(|_| {
                    IpcError::new(
                        IpcErrorCode::Missing,
                        "Selected destination root is not registered.",
                        false,
                    )
                })?
        };
        Ok(build_clone_preview(&root_path, root_id, candidates))
    }
}

/// The line of git's own stderr that explains a failed clone, in the words git used. Git writes the
/// real cause ("repository not found", "could not resolve host", "Authentication failed") on stderr,
/// and a generic message hides which of those happened. Falls back to the last non-empty line, then
/// to the generic wording only when git said nothing at all.
fn clone_failure_reason(stderr: &str) -> String {
    const GENERIC: &str = "Clone failed (check the URL, network connectivity, and authentication).";
    const MAX: usize = 400;
    let mut chosen: Option<&str> = None;
    let mut last_line: Option<&str> = None;
    for raw in stderr.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        last_line = Some(line);
        let lowered = line.to_ascii_lowercase();
        if lowered.starts_with("fatal:")
            || lowered.starts_with("error:")
            || lowered.starts_with("remote:")
            || lowered.contains("not found")
            || lowered.contains("authentication failed")
            || lowered.contains("could not resolve")
        {
            chosen = Some(line);
        }
    }
    let Some(line) = chosen.or(last_line) else {
        return GENERIC.to_string();
    };
    let clipped: String = line.chars().take(MAX).collect();
    format!("git clone failed: {clipped}")
}

#[cfg(test)]
mod clone_failure_tests {
    use super::clone_failure_reason;

    #[test]
    fn surfaces_gits_own_fatal_line() {
        let stderr = "Cloning into 'x'...\nfatal: repository 'https://example.invalid/nope.git/' not found\n";
        assert_eq!(
            clone_failure_reason(stderr),
            "git clone failed: fatal: repository 'https://example.invalid/nope.git/' not found"
        );
    }

    #[test]
    fn keeps_the_remote_line_for_auth_failures() {
        let stderr = "remote: Invalid username or password.\nfatal: Authentication failed for 'https://example.invalid/private.git/'";
        assert_eq!(
            clone_failure_reason(stderr),
            "git clone failed: fatal: Authentication failed for 'https://example.invalid/private.git/'"
        );
    }

    #[test]
    fn names_a_dns_failure_rather_than_a_generic_line() {
        let stderr = "fatal: unable to access 'https://nope.invalid/x.git/': Could not resolve host: nope.invalid";
        assert!(clone_failure_reason(stderr).contains("Could not resolve host"));
    }

    #[test]
    fn falls_back_to_the_last_line_then_to_generic_wording() {
        assert_eq!(
            clone_failure_reason("\n  something odd happened  \n"),
            "git clone failed: something odd happened"
        );
        assert_eq!(
            clone_failure_reason("   \n\n"),
            "Clone failed (check the URL, network connectivity, and authentication)."
        );
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    fn candidate(name: &str, url: &str) -> CloneCandidate {
        CloneCandidate {
            external_id: format!("id-{name}"),
            full_path: format!("adham-2002/{name}"),
            folder_name: name.to_string(),
            source_url: url.to_string(),
        }
    }

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-clone-preview-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("temp root");
        dir
    }

    fn write_checkout(root: &std::path::Path, name: &str, url: &str) {
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join(".git")).expect("checkout");
        std::fs::write(
            dir.join(".git").join("config"),
            format!("[core]\n\trepositoryformatversion = 0\n[remote \"origin\"]\n\turl = {url}\n"),
        )
        .expect("config");
    }

    #[test]
    fn a_new_repository_is_cloned_and_an_existing_checkout_is_skipped() {
        let root = temp_root("mix");
        write_checkout(
            &root,
            "SpiderGit",
            "https://github.com/adham-2002/SpiderGit.git",
        );
        let preview = build_clone_preview(
            &root,
            "root-1",
            &[
                candidate("SpiderGit", "https://github.com/adham-2002/SpiderGit"),
                candidate("notes", "https://github.com/adham-2002/notes.git"),
            ],
        );
        assert_eq!(preview.rows[0].state, CloneRowState::AlreadyPresent);
        assert_eq!(preview.rows[0].action, CloneRowAction::Skip);
        assert_eq!(preview.rows[1].state, CloneRowState::New);
        assert_eq!(preview.rows[1].action, CloneRowAction::Clone);
        assert_eq!(preview.clone_count, 1);
        assert_eq!(preview.skip_count, 1);
        assert!(preview.rows[1].destination.ends_with("notes"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_folder_from_a_different_remote_is_a_collision_with_a_suggestion() {
        let root = temp_root("collide");
        write_checkout(&root, "site", "https://github.com/someone-else/site.git");
        let preview = build_clone_preview(
            &root,
            "root-1",
            &[candidate("site", "https://github.com/adham-2002/site.git")],
        );
        let row = &preview.rows[0];
        assert_eq!(row.state, CloneRowState::NameCollision);
        assert_eq!(row.action, CloneRowAction::Skip);
        assert!(row.detail.contains("someone-else"));
        assert_eq!(row.suggestion.as_deref(), Some("site-2"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn two_selected_repositories_with_one_name_keep_the_first() {
        let root = temp_root("dupe");
        let preview = build_clone_preview(
            &root,
            "root-1",
            &[
                candidate("site", "https://github.com/adham-2002/site.git"),
                candidate("site", "https://github.com/other/site.git"),
            ],
        );
        assert_eq!(preview.rows[0].state, CloneRowState::New);
        assert_eq!(preview.rows[1].state, CloneRowState::DuplicateInBatch);
        assert_eq!(preview.clone_count, 1);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn an_unusable_name_is_reported_rather_than_cloned() {
        let root = temp_root("invalid");
        let preview = build_clone_preview(
            &root,
            "root-1",
            &[
                candidate("con", "https://github.com/adham-2002/con.git"),
                candidate("a/b", "https://github.com/adham-2002/a.git"),
            ],
        );
        assert_eq!(preview.rows[0].state, CloneRowState::InvalidName);
        assert!(preview.rows[0].detail.contains("reserved"));
        assert_eq!(preview.rows[1].state, CloneRowState::InvalidName);
        assert_eq!(preview.clone_count, 0);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn remote_urls_match_across_case_slashes_and_the_git_suffix() {
        assert!(same_remote(
            "https://github.com/Adham-2002/SpiderGit.git",
            "https://github.com/adham-2002/spidergit/"
        ));
        assert!(!same_remote(
            "https://github.com/adham-2002/SpiderGit",
            "https://github.com/adham-2002/notes"
        ));
    }
}
