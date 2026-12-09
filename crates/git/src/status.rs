use crate::operation::{GitOperation, OperationClass};
use crate::parsers::{parse_log_bytes, parse_remotes_bytes, parse_status_porcelain_v2_z};
use crate::runner::{CancelToken, RunConfig, RunError, run_git_operation};
use crate::trust::TargetRegistry;
use spidergit_domain::{CheckoutDetail, CheckoutStatus};

/// Runs live `git status --porcelain=v2 -z` on a trusted registered checkout and returns parsed DTO.
pub fn inspect_checkout_status(
    registry: &TargetRegistry,
    target_id: &str,
    cancel: &CancelToken,
) -> Result<CheckoutStatus, RunError> {
    let config = RunConfig {
        timeout: OperationClass::Status.default_timeout(),
        ..RunConfig::default()
    };
    let out = run_git_operation(
        registry,
        target_id,
        &GitOperation::StatusPorcelainV2,
        &config,
        cancel,
    )?;
    if out.exit_code != Some(0) {
        return Err(RunError::SpawnFailed);
    }
    Ok(parse_status_porcelain_v2_z(&out.stdout))
}

/// Loads bounded commits, changed files, and remotes for a trusted registered checkout.
pub fn inspect_checkout_detail(
    registry: &TargetRegistry,
    target_id: &str,
    commit_limit: u32,
    cancel: &CancelToken,
) -> Result<CheckoutDetail, RunError> {
    let status = inspect_checkout_status(registry, target_id, cancel)?;
    let config = RunConfig {
        timeout: OperationClass::Status.default_timeout(),
        ..RunConfig::default()
    };

    let fetch_limit = commit_limit.saturating_add(1).min(200);
    let commits = if status.unborn {
        Vec::new()
    } else {
        match run_git_operation(
            registry,
            target_id,
            &GitOperation::LogRecent {
                max_count: fetch_limit,
            },
            &config,
            cancel,
        ) {
            Ok(out) if out.exit_code == Some(0) => parse_log_bytes(&out.stdout),
            _ => Vec::new(),
        }
    };

    let commits_truncated = commits.len() > commit_limit as usize;
    let commits = commits.into_iter().take(commit_limit as usize).collect();

    let remotes = match run_git_operation(
        registry,
        target_id,
        &GitOperation::ListRemotes,
        &config,
        cancel,
    ) {
        Ok(out) if out.exit_code == Some(0) => parse_remotes_bytes(&out.stdout),
        _ => Vec::new(),
    };

    Ok(CheckoutDetail {
        commits,
        commits_truncated,
        changed_files: status.entries,
        remotes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trust::RegisteredTarget;
    use spidergit_domain::TrustState;
    use std::process::Command;

    #[test]
    fn live_status_and_detail_detect_unstaged_edit_and_unborn_history() {
        let root = std::env::temp_dir().join(format!(
            "spidergit-status-live-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let repo = root.join("demo");
        std::fs::create_dir_all(&repo).expect("create repo dir");

        let run_git = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(&repo)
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

        let mut registry = TargetRegistry::default();
        registry.register(RegisteredTarget {
            id: "r1".to_string(),
            root_canonical: root.clone(),
            checkout_path: repo.clone(),
            trust: TrustState::Trusted,
            common_git_dir_key: None,
        });

        // Unborn repo has empty history and unborn=true
        let detail = inspect_checkout_detail(&registry, "r1", 10, &CancelToken::new())
            .expect("unborn detail");
        assert!(detail.commits.is_empty());

        // Commit a file then edit it without touching HEAD or index
        std::fs::write(repo.join("hello.txt"), "v1\n").expect("write v1");
        run_git(&["add", "hello.txt"]);
        run_git(&["commit", "-m", "first commit"]);
        std::fs::write(repo.join("hello.txt"), "v2\n").expect("write v2");

        let st = inspect_checkout_status(&registry, "r1", &CancelToken::new()).expect("status");
        assert!(!st.unborn);
        assert_eq!(st.branch_head.as_deref(), Some("main"));
        assert_eq!(st.unstaged, 1);
        assert_eq!(st.staged, 0);
        assert!(st.complete);

        let detail2 = inspect_checkout_detail(&registry, "r1", 10, &CancelToken::new())
            .expect("committed detail");
        assert_eq!(detail2.commits.len(), 1);
        assert_eq!(detail2.commits[0].subject, "first commit");

        let _ = std::fs::remove_dir_all(&root);
    }
}
