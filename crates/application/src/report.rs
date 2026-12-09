use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const REPORT_SCHEMA_VERSION: u32 = 1;
pub const INACTIVE_THRESHOLD_SECS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct RepoCommitInput {
    pub repo_id: String,
    pub repo_label: String,
    pub commit_oid: String,
    pub committer_epoch: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RepoActivitySummary {
    pub repo_id: String,
    pub repo_label: String,
    pub commits_in_window: u32,
    pub last_commit_epoch: Option<i64>,
    pub inactive_over_30_days: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyActivityReport {
    pub schema_version: u32,
    pub window_start_epoch: i64,
    pub window_end_epoch: i64,
    pub timezone_label: String,
    pub repos: Vec<RepoActivitySummary>,
    pub incomplete: bool,
}

/// Computes distinct reachable commit OIDs per logical repository over `[window_start, window_end)`.
/// Deduplicates identical commit OIDs across multiple clones of the same repository and omits
/// absolute paths, emails, and credentials.
pub fn build_weekly_report(
    commits: &[RepoCommitInput],
    window_start_epoch: i64,
    window_end_epoch: i64,
    now_epoch: i64,
    timezone_label: &str,
    incomplete: bool,
) -> WeeklyActivityReport {
    let mut by_repo: HashMap<String, (String, HashSet<String>, Option<i64>)> = HashMap::new();

    for c in commits {
        let entry = by_repo
            .entry(c.repo_id.clone())
            .or_insert_with(|| (c.repo_label.clone(), HashSet::new(), None));

        entry.2 = Some(
            entry
                .2
                .map_or(c.committer_epoch, |prev| prev.max(c.committer_epoch)),
        );

        // Half-open interval [start, end) ensures boundary commits belong to exactly one week.
        if c.committer_epoch >= window_start_epoch && c.committer_epoch < window_end_epoch {
            entry.1.insert(c.commit_oid.clone());
        }
    }

    let mut repos: Vec<RepoActivitySummary> = by_repo
        .into_iter()
        .map(|(repo_id, (repo_label, oids, last_epoch))| {
            let inactive_over_30_days = last_epoch
                .map(|last| now_epoch.saturating_sub(last) > INACTIVE_THRESHOLD_SECS)
                .unwrap_or(true);
            RepoActivitySummary {
                repo_id,
                repo_label,
                commits_in_window: oids.len() as u32,
                last_commit_epoch: last_epoch,
                inactive_over_30_days,
            }
        })
        .collect();
    repos.sort_by(|a, b| a.repo_label.cmp(&b.repo_label));

    WeeklyActivityReport {
        schema_version: REPORT_SCHEMA_VERSION,
        window_start_epoch,
        window_end_epoch,
        timezone_label: timezone_label.to_string(),
        repos,
        incomplete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_deduplicates_shared_clones_and_flags_inactive_repos() {
        let now = 1_765_200_000;
        let week_start = now - 7 * 86_400;
        let old = now - 45 * 86_400;

        let commits = vec![
            // Same OID reported by two clones of repo-1 -> must count ONCE
            RepoCommitInput {
                repo_id: "repo-1".into(),
                repo_label: "API".into(),
                commit_oid: "abc123".into(),
                committer_epoch: week_start + 100,
            },
            RepoCommitInput {
                repo_id: "repo-1".into(),
                repo_label: "API".into(),
                commit_oid: "abc123".into(),
                committer_epoch: week_start + 100,
            },
            // Inactive repo (> 30 days)
            RepoCommitInput {
                repo_id: "repo-2".into(),
                repo_label: "Legacy".into(),
                commit_oid: "old999".into(),
                committer_epoch: old,
            },
        ];

        let report = build_weekly_report(&commits, week_start, now, now, "UTC", false);
        assert_eq!(report.repos.len(), 2);
        assert_eq!(report.repos[0].repo_label, "API");
        assert_eq!(report.repos[0].commits_in_window, 1);
        assert!(!report.repos[0].inactive_over_30_days);
        assert_eq!(report.repos[1].repo_label, "Legacy");
        assert_eq!(report.repos[1].commits_in_window, 0);
        assert!(report.repos[1].inactive_over_30_days);
    }
}
