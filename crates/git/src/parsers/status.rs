use spidergit_domain::{CheckoutStatus, StatusFileEntry};

/// Splits `record` into `prefix_count` space-delimited tokens and returns the raw remaining path bytes
/// (preserving leading spaces, tabs, Unicode, leading dashes, and embedded newlines).
fn split_prefix_and_path(record: &[u8], prefix_count: usize) -> Option<(Vec<&str>, &[u8])> {
    let mut fields = Vec::with_capacity(prefix_count);
    let mut idx = 0usize;
    let len = record.len();

    for _ in 0..prefix_count {
        let start = idx;
        while idx < len && record[idx] != b' ' {
            idx += 1;
        }
        if idx >= len {
            return None;
        }
        let field = std::str::from_utf8(&record[start..idx]).ok()?;
        fields.push(field);
        idx += 1; // consume exactly one space delimiter
    }

    Some((fields, &record[idx..]))
}

fn decode_path_lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn parse_xy_flags(xy: &str) -> (Option<String>, Option<String>) {
    let mut chars = xy.chars();
    let x = chars.next().filter(|&c| c != '.').map(|c| c.to_string());
    let y = chars.next().filter(|&c| c != '.').map(|c| c.to_string());
    (x, y)
}

/// Parses raw bytes from:
/// `git --no-optional-locks -c core.quotepath=false -c core.fsmonitor=false status --porcelain=v2 --branch --show-stash --untracked-files=normal -z`
pub fn parse_status_porcelain_v2_z(raw: &[u8]) -> CheckoutStatus {
    let mut status = CheckoutStatus {
        branch_oid: None,
        branch_head: None,
        unborn: false,
        detached: false,
        upstream: None,
        ahead: None,
        behind: None,
        staged: 0,
        unstaged: 0,
        untracked_entries: 0,
        conflicts: 0,
        stash_count: 0,
        complete: true,
        entries: Vec::new(),
    };

    if raw.is_empty() {
        return status;
    }

    let records: Vec<&[u8]> = raw.split(|&b| b == 0).collect();
    // A valid NUL-terminated stream ends with an empty trailing slice after the final NUL.
    let mut i = 0usize;
    let total = if raw.ends_with(&[0]) {
        records.len().saturating_sub(1)
    } else {
        // Missing terminal NUL indicates truncation.
        status.complete = false;
        records.len()
    };

    while i < total {
        let rec = records[i];
        i += 1;
        if rec.is_empty() {
            continue;
        }

        match rec[0] {
            b'#' => {
                let line = String::from_utf8_lossy(rec);
                if let Some(oid) = line.strip_prefix("# branch.oid ") {
                    if oid == "(initial)" {
                        status.unborn = true;
                        status.branch_oid = None;
                    } else {
                        status.branch_oid = Some(oid.to_string());
                    }
                } else if let Some(head) = line.strip_prefix("# branch.head ") {
                    if head == "(detached)" {
                        status.detached = true;
                        status.branch_head = None;
                    } else {
                        status.branch_head = Some(head.to_string());
                    }
                } else if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
                    status.upstream = Some(upstream.to_string());
                } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
                    let mut parts = ab.split_whitespace();
                    if let (Some(a), Some(b)) = (parts.next(), parts.next()) {
                        status.ahead = a.strip_prefix('+').and_then(|v| v.parse::<u32>().ok());
                        status.behind = b.strip_prefix('-').and_then(|v| v.parse::<u32>().ok());
                    }
                } else if let Some(stash) = line.strip_prefix("# stash ")
                    && let Ok(count) = stash.trim().parse::<u32>()
                {
                    status.stash_count = count;
                }
                // Tolerate unknown headers.
            }
            b'1' => {
                let Some((fields, path_bytes)) = split_prefix_and_path(rec, 8) else {
                    status.complete = false;
                    continue;
                };
                let (x, y) = parse_xy_flags(fields[1]);
                if x.is_some() {
                    status.staged += 1;
                }
                if y.is_some() {
                    status.unstaged += 1;
                }
                let sub = if fields[2] != "N..." {
                    Some(fields[2].to_string())
                } else {
                    None
                };
                status.entries.push(StatusFileEntry {
                    path: decode_path_lossy(path_bytes),
                    orig_path: None,
                    staged: x,
                    unstaged: y,
                    untracked: false,
                    conflict: false,
                    submodule: sub,
                });
            }
            b'2' => {
                let Some((fields, path_bytes)) = split_prefix_and_path(rec, 9) else {
                    status.complete = false;
                    continue;
                };
                if i >= total {
                    status.complete = false;
                    break;
                }
                let orig_bytes = records[i];
                i += 1;
                let (x, y) = parse_xy_flags(fields[1]);
                if x.is_some() {
                    status.staged += 1;
                }
                if y.is_some() {
                    status.unstaged += 1;
                }
                let sub = if fields[2] != "N..." {
                    Some(fields[2].to_string())
                } else {
                    None
                };
                status.entries.push(StatusFileEntry {
                    path: decode_path_lossy(path_bytes),
                    orig_path: Some(decode_path_lossy(orig_bytes)),
                    staged: x,
                    unstaged: y,
                    untracked: false,
                    conflict: false,
                    submodule: sub,
                });
            }
            b'u' => {
                let Some((fields, path_bytes)) = split_prefix_and_path(rec, 10) else {
                    status.complete = false;
                    continue;
                };
                status.conflicts += 1;
                let (x, y) = parse_xy_flags(fields[1]);
                status.entries.push(StatusFileEntry {
                    path: decode_path_lossy(path_bytes),
                    orig_path: None,
                    staged: x,
                    unstaged: y,
                    untracked: false,
                    conflict: true,
                    submodule: None,
                });
            }
            b'?' => {
                if rec.len() < 3 || rec[1] != b' ' {
                    status.complete = false;
                    continue;
                }
                status.untracked_entries += 1;
                status.entries.push(StatusFileEntry {
                    path: decode_path_lossy(&rec[2..]),
                    orig_path: None,
                    staged: None,
                    unstaged: None,
                    untracked: true,
                    conflict: false,
                    submodule: None,
                });
            }
            b'!' => {
                // Ignored entries skipped.
            }
            _ => {
                status.complete = false;
            }
        }
    }

    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mm_untracked_no_upstream_example_from_catalog_design() {
        let fixture = concat!(
            "# branch.oid 1111111111111111111111111111111111111111\0",
            "# branch.head main\0",
            "1 MM N... 100644 100644 100644 aaaaaaa bbbbbbb src/main.rs\0",
            "? new-dir/\0",
        );
        let s = parse_status_porcelain_v2_z(fixture.as_bytes());
        assert_eq!(s.staged, 1);
        assert_eq!(s.unstaged, 1);
        assert_eq!(s.untracked_entries, 1);
        assert_eq!(s.conflicts, 0);
        assert_eq!(s.upstream, None);
        assert_eq!(s.ahead, None);
        assert_eq!(s.behind, None);
        assert!(s.complete);
    }

    #[test]
    fn parses_rename_conflict_stash_unicode_spaces_dash_tab_and_newline() {
        let fixture = concat!(
            "# branch.oid abcdef1234567890\0",
            "# branch.head feature/عربي\0",
            "# branch.upstream origin/feature\0",
            "# branch.ab +3 -1\0",
            "# stash 2\0",
            "# unknown.header ignored\0",
            "2 R. N... 100644 100644 100644 1111111 2222222 R100  leading-space/ملف.txt\0",
            "old-name\twith-tab.txt\0",
            "1 .M N... 100644 100644 100644 1111111 2222222 -dash-file\nnewline.txt\0",
            "u UU N... 100644 100644 100644 100644 1111111 2222222 3333333 conflict.rs\0",
            "! ignored.log\0",
        );
        let s = parse_status_porcelain_v2_z(fixture.as_bytes());
        assert!(s.complete);
        assert_eq!(s.branch_head.as_deref(), Some("feature/عربي"));
        assert_eq!(s.upstream.as_deref(), Some("origin/feature"));
        assert_eq!(s.ahead, Some(3));
        assert_eq!(s.behind, Some(1));
        assert_eq!(s.stash_count, 2);
        assert_eq!(s.staged, 1);
        assert_eq!(s.unstaged, 1);
        assert_eq!(s.conflicts, 1);
        assert_eq!(s.entries.len(), 3);
        assert_eq!(s.entries[0].path, " leading-space/ملف.txt");
        assert_eq!(
            s.entries[0].orig_path.as_deref(),
            Some("old-name\twith-tab.txt")
        );
        assert_eq!(s.entries[1].path, "-dash-file\nnewline.txt");
        assert!(s.entries[2].conflict);
    }

    #[test]
    fn parses_unborn_detached_and_marks_unknown_or_truncated_incomplete() {
        let unborn = b"# branch.oid (initial)\0# branch.head main\0";
        let su = parse_status_porcelain_v2_z(unborn);
        assert!(su.unborn);
        assert_eq!(su.branch_head.as_deref(), Some("main"));
        assert!(su.complete);

        let detached = b"# branch.oid deadbeef\0# branch.head (detached)\0";
        let sd = parse_status_porcelain_v2_z(detached);
        assert!(sd.detached);
        assert_eq!(sd.branch_head, None);
        assert!(sd.complete);

        // Missing NUL terminator -> truncated/incomplete
        let truncated = b"# branch.oid deadbeef\0? partial-file";
        assert!(!parse_status_porcelain_v2_z(truncated).complete);

        // Unknown record type -> incomplete
        let unknown = b"Z unknown-record\0";
        assert!(!parse_status_porcelain_v2_z(unknown).complete);
    }
}
