use spidergit_domain::{CommitSummary, RemoteDirection, RemoteEntry};

/// Parses bounded machine-readable `git log --format=%H%x1f%ct%x1f%an%x1f%s%x00` bytes.
pub fn parse_log_bytes(raw: &[u8]) -> Vec<CommitSummary> {
    let mut commits = Vec::new();
    for rec in raw.split(|&b| b == 0) {
        if rec.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(rec);
        let mut parts = text.trim_start_matches(['\n', '\r']).split('\x1f');
        let Some(oid) = parts.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let committer_epoch = parts
            .next()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let author = parts.next().unwrap_or_default().trim().to_string();
        let subject = parts.next().unwrap_or_default().trim().to_string();
        let short_oid = oid.chars().take(7).collect();

        commits.push(CommitSummary {
            oid: oid.to_string(),
            short_oid,
            committer_epoch,
            author,
            subject,
        });
    }
    commits
}

/// Parses `git remote -v` output, stripping any embedded userinfo from URLs before display.
pub fn parse_remotes_bytes(raw: &[u8]) -> Vec<RemoteEntry> {
    let text = String::from_utf8_lossy(raw);
    let mut remotes = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(name), Some(raw_url), Some(dir_token)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let direction = if dir_token.contains("push") {
            RemoteDirection::Push
        } else {
            RemoteDirection::Fetch
        };
        let url = strip_url_credentials(raw_url);
        // `git remote -v` prints one line per direction, so a plain remote shows up twice with the
        // same URL. Collapse that into one entry; a remote that genuinely pushes somewhere else
        // keeps its separate push entry.
        if remotes
            .iter()
            .any(|r: &RemoteEntry| r.name == name && r.url == url)
        {
            continue;
        }
        remotes.push(RemoteEntry {
            name: name.to_string(),
            url,
            direction,
        });
    }
    remotes
}

fn strip_url_credentials(raw: &str) -> String {
    if let Some((scheme, rest)) = raw.split_once("://")
        && let Some((authority, tail)) = rest.split_once('/')
        && let Some((_creds, host)) = authority.rsplit_once('@')
    {
        return format!("{scheme}://{host}/{tail}");
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_and_strips_remote_credentials() {
        let log_raw = b"0123456789abcdef\x1f1765196000\x1fAlice\x1fInitial commit\x00";
        let commits = parse_log_bytes(log_raw);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short_oid, "0123456");
        assert_eq!(commits[0].subject, "Initial commit");

        let remotes_raw =
            b"origin\thttps://user:ghp_secret@github.com/acme/app.git (fetch)\norigin\thttps://user:ghp_secret@github.com/acme/app.git (push)\n";
        let remotes = parse_remotes_bytes(remotes_raw);
        assert_eq!(remotes.len(), 1, "fetch and push of one remote are one row");
        assert!(!remotes[0].url.contains("ghp_secret"));
        assert_eq!(remotes[0].url, "https://github.com/acme/app.git");

        let split_raw = b"origin\thttps://github.com/acme/app.git (fetch)\norigin\thttps://github.com/acme/fork.git (push)\n";
        let split = parse_remotes_bytes(split_raw);
        assert_eq!(
            split.len(),
            2,
            "a remote that pushes elsewhere keeps both rows"
        );
    }
}
