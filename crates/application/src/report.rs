use std::collections::{HashMap, HashSet};

pub use spidergit_domain::{RepoActivitySummary, WeeklyActivityReport};

pub const REPORT_SCHEMA_VERSION: u32 = 2;
pub const INACTIVE_THRESHOLD_SECS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct RepoCommitInput {
    pub repo_id: String,
    pub repo_label: String,
    pub commit_oid: String,
    pub committer_epoch: i64,
}

/// One trusted checkout's identity and current ahead/upstream state, independent of whether it
/// contributed any commits this window — every roster entry appears in the final report (even
/// with zero commits), so "genuinely no activity" and "silently absent" are never the same thing.
#[derive(Debug, Clone)]
pub struct RepoRosterEntry {
    pub repo_id: String,
    pub repo_label: String,
    pub has_upstream: bool,
    pub ahead_count: u32,
}

/// Computes distinct reachable commit OIDs per logical repository over `[window_start, window_end)`.
/// Deduplicates identical commit OIDs across multiple clones of the same repository and omits
/// absolute paths, emails, and credentials. `roster` must include every repo to report on, even
/// one with zero commits in `commits` at all — that's what makes "no activity" (present, zero
/// commits) distinguishable from a repo whose history couldn't be read (listed in
/// `unavailable_checkouts`, absent from `roster` entirely). A shallow checkout is neither: its
/// history is real but stops at the shallow boundary, so it keeps its roster entry and is named
/// in `truncated_checkouts`, which also marks the whole report `incomplete`.
#[allow(clippy::too_many_arguments)]
pub fn build_weekly_report(
    roster: &[RepoRosterEntry],
    commits: &[RepoCommitInput],
    unavailable_checkouts: Vec<String>,
    truncated_checkouts: Vec<String>,
    window_start_epoch: i64,
    window_end_epoch: i64,
    now_epoch: i64,
    timezone_label: &str,
    incomplete: bool,
) -> WeeklyActivityReport {
    // (repo_label, distinct in-window commit OIDs, last-seen commit epoch, has_upstream, ahead_count)
    type RepoAccumulator = (String, HashSet<String>, Option<i64>, bool, u32);
    let mut by_repo: HashMap<String, RepoAccumulator> = HashMap::new();

    for entry in roster {
        by_repo.insert(
            entry.repo_id.clone(),
            (
                entry.repo_label.clone(),
                HashSet::new(),
                None,
                entry.has_upstream,
                entry.ahead_count,
            ),
        );
    }

    for c in commits {
        let Some(entry) = by_repo.get_mut(&c.repo_id) else {
            // A commit for a repo not in the roster is treated as data to ignore rather than a
            // reason to fabricate a roster entry — the roster is the source of truth for which
            // repos exist in this report.
            continue;
        };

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
        .map(
            |(repo_id, (repo_label, oids, last_epoch, has_upstream, ahead_count))| {
                let inactive_over_30_days = last_epoch
                    .map(|last| now_epoch.saturating_sub(last) > INACTIVE_THRESHOLD_SECS)
                    .unwrap_or(true);
                RepoActivitySummary {
                    repo_id,
                    repo_label,
                    commits_in_window: oids.len() as u32,
                    last_commit_epoch: last_epoch,
                    inactive_over_30_days,
                    has_upstream,
                    ahead_count,
                }
            },
        )
        .collect();
    repos.sort_by(|a, b| a.repo_label.cmp(&b.repo_label));

    WeeklyActivityReport {
        schema_version: REPORT_SCHEMA_VERSION,
        window_start_epoch,
        window_end_epoch,
        timezone_label: timezone_label.to_string(),
        repos,
        incomplete: incomplete || !truncated_checkouts.is_empty(),
        truncated_checkouts,
        unavailable_checkouts,
    }
}

/// The local-time week the activity report covers: `[start, end)` in UTC seconds, plus the label
/// to report it under. `start` is the most recent Monday at local midnight and `end` is the moment
/// this ran, so a user on Cairo time reads Cairo's week rather than UTC's. The offset comes from
/// the machine's own timezone; a daylight-saving shift inside the window makes that week 167 or
/// 169 hours long, which is the honest length of that local week.
pub fn local_week_window(now_epoch: i64) -> (i64, i64, String) {
    use chrono::{Datelike, Days, Local, TimeZone};
    let now = Local
        .timestamp_opt(now_epoch, 0)
        .single()
        .unwrap_or_else(Local::now);
    let today = now.date_naive();
    let start_date = today
        .checked_sub_days(Days::new(u64::from(today.weekday().num_days_from_monday())))
        .unwrap_or(today);
    let naive = start_date.and_hms_opt(0, 0, 0).unwrap_or_default();
    let start = Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp())
        .unwrap_or(now_epoch);
    let label = format!("UTC{}", now.format("%:z"));
    (start, now_epoch + 1, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_week_window_starts_at_local_midnight_and_ends_now() {
        let now = 1_765_200_000;
        let (start, end, label) = local_week_window(now);
        assert_eq!(end, now + 1, "the window is half-open at this moment");
        assert!(start <= now, "the week cannot start after now");
        assert!(
            now - start < 7 * 86_400 + 3_600,
            "a local week is at most seven days plus a daylight-saving shift"
        );
        assert!(
            label.starts_with("UTC"),
            "label names the offset, got {label}"
        );
        assert_eq!(
            local_week_window(now),
            (start, end, label.clone()),
            "the same instant must give the same window"
        );
        let offset_secs: i64 = {
            let sign = if label.as_bytes()[3] == b'-' { -1 } else { 1 };
            let hours: i64 = label[4..6].parse().unwrap_or(0);
            let mins: i64 = label[7..9].parse().unwrap_or(0);
            sign * (hours * 3_600 + mins * 60)
        };
        assert_eq!(
            (start + offset_secs) % 86_400,
            0,
            "the window must start at local midnight"
        );
    }

    #[test]
    fn report_deduplicates_shared_clones_and_flags_inactive_repos() {
        let now = 1_765_200_000;
        let week_start = now - 7 * 86_400;
        let old = now - 45 * 86_400;

        let roster = vec![
            RepoRosterEntry {
                repo_id: "repo-1".into(),
                repo_label: "API".into(),
                has_upstream: true,
                ahead_count: 2,
            },
            RepoRosterEntry {
                repo_id: "repo-2".into(),
                repo_label: "Legacy".into(),
                has_upstream: false,
                ahead_count: 0,
            },
        ];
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

        let report = build_weekly_report(
            &roster,
            &commits,
            vec!["repo-unreadable".to_string()],
            vec![],
            week_start,
            now,
            now,
            "UTC",
            true,
        );
        assert_eq!(report.repos.len(), 2);
        assert_eq!(report.repos[0].repo_label, "API");
        assert_eq!(report.repos[0].commits_in_window, 1);
        assert!(!report.repos[0].inactive_over_30_days);
        assert!(report.repos[0].has_upstream);
        assert_eq!(report.repos[0].ahead_count, 2);
        assert_eq!(report.repos[1].repo_label, "Legacy");
        assert_eq!(report.repos[1].commits_in_window, 0);
        assert!(report.repos[1].inactive_over_30_days);
        assert!(!report.repos[1].has_upstream);
        assert_eq!(
            report.unavailable_checkouts,
            vec!["repo-unreadable".to_string()]
        );
    }

    #[test]
    fn report_includes_a_roster_entry_with_zero_commits_distinct_from_an_unavailable_one() {
        // 18.2's "no activity and unknown history differ": a repo with genuinely zero commits
        // in its history must still appear (with commits_in_window: 0), never silently dropped
        // the way an unreadable checkout is (listed in unavailable_checkouts, absent from
        // roster/repos entirely).
        let now = 1_765_200_000;
        let week_start = now - 7 * 86_400;

        let roster = vec![RepoRosterEntry {
            repo_id: "repo-empty".into(),
            repo_label: "Brand New".into(),
            has_upstream: false,
            ahead_count: 0,
        }];
        let report = build_weekly_report(
            &roster,
            &[],
            vec!["repo-broken".to_string()],
            vec![],
            week_start,
            now,
            now,
            "UTC",
            true,
        );

        assert_eq!(report.repos.len(), 1);
        assert_eq!(report.repos[0].repo_id, "repo-empty");
        assert_eq!(report.repos[0].commits_in_window, 0);
        assert_eq!(report.repos[0].last_commit_epoch, None);
        assert!(report.repos[0].inactive_over_30_days);
        assert_eq!(
            report.unavailable_checkouts,
            vec!["repo-broken".to_string()]
        );
        assert!(
            !report.repos.iter().any(|r| r.repo_id == "repo-broken"),
            "an unavailable checkout must not also appear in repos"
        );
    }

    #[test]
    fn report_names_a_shallow_checkout_as_truncated_and_marks_the_report_incomplete() {
        // 18.2's "Reproduce" item, shallow-history case: a shallow clone's log is real but stops
        // at the fetch boundary, so its counts must never be presented as a complete history —
        // and unlike an unreadable checkout it keeps its roster entry.
        let now = 1_765_200_000;
        let week_start = now - 7 * 86_400;

        let roster = vec![RepoRosterEntry {
            repo_id: "repo-shallow".into(),
            repo_label: "Shallow".into(),
            has_upstream: true,
            ahead_count: 0,
        }];
        let report = build_weekly_report(
            &roster,
            &[],
            vec![],
            vec!["repo-shallow".to_string()],
            week_start,
            now,
            now,
            "UTC",
            false,
        );

        assert!(
            report.incomplete,
            "a truncated history must mark the report incomplete"
        );
        assert_eq!(report.truncated_checkouts, vec!["repo-shallow".to_string()]);
        assert_eq!(
            report.repos.len(),
            1,
            "a shallow checkout is truncated, not unavailable"
        );
        assert_eq!(report.repos[0].commits_in_window, 0);
    }
}
