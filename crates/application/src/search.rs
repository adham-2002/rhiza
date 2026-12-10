use crate::dashboard::{LocalInventoryService, build_target_registry, list_trusted_checkout_ids};
use crate::scheduler::OperationScheduler;
use spidergit_domain::{IpcError, IpcErrorCode, SearchMatch, SearchResults};
use spidergit_git::operation::OperationClass;
use spidergit_git::runner::{CancelToken, RunConfig, RunError, run_process_bounded};
use spidergit_git::search::{
    DEFAULT_SEARCH_MATCH_CAP, SearchError, SearchOptions, build_ripgrep_argv, parse_ripgrep_json,
    resolve_trusted_ripgrep,
};

impl LocalInventoryService {
    /// Plan 18.1: searches every trusted checkout in the current workspace for `query`, via a
    /// trusted `rg` resolved strictly from `PATH` (never a binary smuggled in by a repository),
    /// JSON output, literal matching by default, no symlink traversal — all already enforced by
    /// `build_ripgrep_argv`. Matches are grouped by checkout, capped globally at
    /// `DEFAULT_SEARCH_MATCH_CAP` (not just per-file, which `--max-count` alone would only
    /// bound), and nothing is persisted — results exist only for this call. If `rg` is missing
    /// entirely, only this capability is disabled; every other command is unaffected.
    pub fn search_code(
        &self,
        query: &str,
        regex_mode: bool,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<SearchResults, IpcError> {
        self.search_code_observed(query, regex_mode, scheduler, cancel, &mut |_, _, _| {})
    }

    /// The same sweep as `search_code`, but every checkout's matches are handed to `on_checkout`
    /// the moment that checkout finishes, so a caller can show results while the walk is still
    /// running instead of holding everything back until the last checkout is done.
    pub fn search_code_observed(
        &self,
        query: &str,
        regex_mode: bool,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
        on_checkout: &mut dyn FnMut(&str, &[SearchMatch], u32),
    ) -> Result<SearchResults, IpcError> {
        let ws_id = self.current_workspace();
        let (registry, item_ids) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let registry = build_target_registry(&catalog)?;
            let item_ids = list_trusted_checkout_ids(&catalog, None, Some(&ws_id))?;
            (registry, item_ids)
        };

        let options = SearchOptions {
            query: query.to_string(),
            regex_mode,
            max_matches: DEFAULT_SEARCH_MATCH_CAP,
        };

        let mut matches: Vec<SearchMatch> = Vec::new();
        let mut unavailable_checkouts = Vec::new();
        let mut searched_checkouts = 0u32;
        let mut truncated = false;

        'checkouts: for item_id in &item_ids {
            if cancel.is_cancelled() {
                break;
            }
            let Some(target) = registry.get(item_id) else {
                continue;
            };
            let checkout_dir = target.checkout_path.clone();
            if !checkout_dir.is_dir() {
                unavailable_checkouts.push(item_id.clone());
                continue;
            }

            let rg_bin = match resolve_trusted_ripgrep(&checkout_dir) {
                Ok(bin) => bin,
                Err(SearchError::RipgrepMissing) => {
                    return Err(IpcError::new(
                        IpcErrorCode::Unavailable,
                        "Code search is unavailable: ripgrep (rg) was not found on PATH. Every other feature is unaffected.",
                        true,
                    ));
                }
                Err(SearchError::BoundaryViolation) => {
                    unavailable_checkouts.push(item_id.clone());
                    continue;
                }
            };
            let Ok(argv) = build_ripgrep_argv(&options, &checkout_dir) else {
                continue;
            };

            let cfg = RunConfig {
                timeout: OperationClass::Search.default_timeout(),
                ..RunConfig::default()
            };
            let result = scheduler.run_read(item_id, "search", cancel, |c| {
                run_process_bounded(&rg_bin, &argv, &checkout_dir, &cfg, c)
            });

            let out = match result {
                Ok(Some(out)) => out,
                Ok(None) => continue, // an equivalent search for this checkout is already in flight
                Err(RunError::Cancelled) => break,
                Err(_) => {
                    unavailable_checkouts.push(item_id.clone());
                    continue;
                }
            };
            searched_checkouts += 1;
            // ripgrep: exit 0 = matches found, 1 = no matches (not an error), 2 = real error.
            if out.exit_code == Some(2) {
                unavailable_checkouts.push(item_id.clone());
                continue;
            }

            let label = checkout_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| item_id.clone());
            let mut checkout_matches: Vec<SearchMatch> = Vec::new();
            for m in parse_ripgrep_json(&out.stdout) {
                if matches.len() + checkout_matches.len() >= DEFAULT_SEARCH_MATCH_CAP {
                    truncated = true;
                    break;
                }
                // `build_ripgrep_argv` passes the absolute checkout dir as the search path, so
                // ripgrep's own output is absolute too — strip it back to checkout-relative
                // before this ever leaves the process, consistent with every other surface in
                // this app never exposing a host absolute path (see `readonly.rs`'s MCP facade).
                let relative_path = std::path::Path::new(&m.path)
                    .strip_prefix(&checkout_dir)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(m.path);
                checkout_matches.push(SearchMatch {
                    checkout_id: item_id.clone(),
                    checkout_label: label.clone(),
                    path: relative_path,
                    line_number: m.line_number,
                    line_text: m.line_text,
                });
            }
            if !checkout_matches.is_empty() {
                on_checkout(&label, &checkout_matches, searched_checkouts);
                matches.extend(checkout_matches);
            }
            if truncated {
                break 'checkouts;
            }
        }

        Ok(SearchResults {
            query: query.to_string(),
            matches,
            truncated,
            searched_checkouts,
            unavailable_checkouts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::{LocalItemKind, TrustState};
    use std::process::Command;

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-search-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn init_repo_with_content(repo: &std::path::Path, file_name: &str, content: &str) {
        std::fs::create_dir_all(repo).expect("create repo dir");
        let run_git = |args: &[&str]| {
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
        };
        run_git(&["init", "-b", "main"]);
        std::fs::write(repo.join(file_name), content).expect("write fixture file");
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "first"]);
    }

    fn ripgrep_available() -> bool {
        std::env::var_os("PATH")
            .and_then(|p| {
                std::env::split_paths(&p).find_map(|dir| {
                    let candidate = dir.join(if cfg!(windows) { "rg.exe" } else { "rg" });
                    candidate.is_file().then_some(candidate)
                })
            })
            .is_some()
    }

    #[test]
    fn search_code_finds_matches_across_two_trusted_checkouts_and_groups_by_checkout() {
        if !ripgrep_available() {
            eprintln!("skipping: ripgrep (rg) not installed on this machine");
            return;
        }
        let root = temp_dir("two-repos");
        let repo_a = root.join("repo-a");
        let repo_b = root.join("repo-b");
        init_repo_with_content(&repo_a, "main.rs", "fn needle() {}\n");
        init_repo_with_content(&repo_b, "lib.rs", "// no match here\n");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        {
            let catalog = service.catalog.lock().expect("catalog lock");
            let ws_id = service.current_workspace();
            let root_id = catalog
                .register_root(
                    &ws_id,
                    &root.to_string_lossy(),
                    &root.to_string_lossy(),
                    "fixture",
                    3,
                )
                .expect("register root");
            for (path, _) in [(&repo_a, "a"), (&repo_b, "b")] {
                catalog
                    .upsert_local_item(
                        &root_id,
                        None,
                        &path.to_string_lossy(),
                        &path.to_string_lossy(),
                        None,
                        LocalItemKind::Checkout,
                        TrustState::Trusted,
                        1,
                    )
                    .expect("register item");
            }
        }

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let results = service
            .search_code("needle", false, &scheduler, &cancel)
            .expect("search succeeds");

        assert_eq!(results.searched_checkouts, 2);
        assert_eq!(results.matches.len(), 1);
        assert_eq!(results.matches[0].path, "main.rs");
        assert_eq!(results.matches[0].checkout_label, "repo-a");
        assert!(!results.truncated);
        assert!(results.unavailable_checkouts.is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn search_code_reports_unavailable_for_a_checkout_missing_from_disk() {
        if !ripgrep_available() {
            eprintln!("skipping: ripgrep (rg) not installed on this machine");
            return;
        }
        let root = temp_dir("missing-checkout");
        let repo = root.join("repo-present");
        init_repo_with_content(&repo, "main.rs", "fn needle() {}\n");

        let service = LocalInventoryService::open_in_memory().expect("open service");
        {
            let catalog = service.catalog.lock().expect("catalog lock");
            let ws_id = service.current_workspace();
            let root_id = catalog
                .register_root(
                    &ws_id,
                    &root.to_string_lossy(),
                    &root.to_string_lossy(),
                    "fixture",
                    3,
                )
                .expect("register root");
            catalog
                .upsert_local_item(
                    &root_id,
                    None,
                    &repo.to_string_lossy(),
                    &repo.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register item");
            catalog
                .upsert_local_item(
                    &root_id,
                    None,
                    &root.join("repo-gone").to_string_lossy(),
                    &root.join("repo-gone").to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register missing item");
        }

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let results = service
            .search_code("needle", false, &scheduler, &cancel)
            .expect("search succeeds");

        assert_eq!(results.searched_checkouts, 1);
        assert_eq!(results.unavailable_checkouts.len(), 1);
        assert_eq!(results.matches.len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }
}
