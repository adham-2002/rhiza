use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedRemoteKey {
    Verified {
        canonical_key: String,
        host: String,
        path_display: String,
    },
    UnresolvedAlias {
        alias: String,
        path_display: String,
    },
    Unparseable,
}

/// Structurally normalizes SCP-style SSH (`git@host:org/repo.git`), `ssh://`, and `https://` URLs.
/// Strips credentials/userinfo and terminal `.git`, preserves nested namespaces and non-default ports,
/// and resolves SSH aliases ONLY when explicitly configured in `ssh_aliases`.
pub fn normalize_remote_url(
    raw: &str,
    ssh_aliases: &HashMap<String, String>,
) -> NormalizedRemoteKey {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return NormalizedRemoteKey::Unparseable;
    }

    // 1. Standard URL with scheme (https://, http://, ssh://)
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        let lower_scheme = scheme.to_ascii_lowercase();
        if !matches!(lower_scheme.as_str(), "https" | "http" | "ssh") {
            return NormalizedRemoteKey::Unparseable;
        }
        let Some((authority, raw_path)) = rest.split_once('/') else {
            return NormalizedRemoteKey::Unparseable;
        };
        // Strip userinfo (credentials / username)
        let host_port = authority
            .rsplit_once('@')
            .map(|(_, h)| h)
            .unwrap_or(authority);
        let (host, port) = split_host_port(host_port);
        if host.is_empty() {
            return NormalizedRemoteKey::Unparseable;
        }
        let resolved_host = ssh_aliases
            .get(&host.to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| host.to_ascii_lowercase());
        let port_part = match (lower_scheme.as_str(), port) {
            ("https", Some("443")) | ("http", Some("80")) | ("ssh", Some("22")) | (_, None) => {
                String::new()
            }
            (_, Some(p)) => format!(":{p}"),
        };
        let path_display = clean_repo_path(raw_path);
        if path_display.is_empty() {
            return NormalizedRemoteKey::Unparseable;
        }
        let canonical_key = format!(
            "{}{}/{}",
            resolved_host,
            port_part,
            path_display.to_ascii_lowercase()
        );
        return NormalizedRemoteKey::Verified {
            canonical_key,
            host: resolved_host,
            path_display,
        };
    }

    // 2. SCP-style SSH (`git@host:org/repo.git`)
    if let Some((left, raw_path)) = trimmed.split_once(':') {
        let host = left.rsplit_once('@').map(|(_, h)| h).unwrap_or(left).trim();
        let path_display = clean_repo_path(raw_path);
        if host.is_empty() || path_display.is_empty() {
            return NormalizedRemoteKey::Unparseable;
        }
        let lower_host = host.to_ascii_lowercase();
        if let Some(mapped) = ssh_aliases.get(&lower_host) {
            let mapped_lower = mapped.to_ascii_lowercase();
            return NormalizedRemoteKey::Verified {
                canonical_key: format!("{mapped_lower}/{}", path_display.to_ascii_lowercase()),
                host: mapped_lower,
                path_display,
            };
        }
        if !lower_host.contains('.') {
            return NormalizedRemoteKey::UnresolvedAlias {
                alias: host.to_string(),
                path_display,
            };
        }
        return NormalizedRemoteKey::Verified {
            canonical_key: format!("{lower_host}/{}", path_display.to_ascii_lowercase()),
            host: lower_host,
            path_display,
        };
    }

    NormalizedRemoteKey::Unparseable
}

fn split_host_port(host_port: &str) -> (&str, Option<&str>) {
    if let Some((h, p)) = host_port.rsplit_once(':')
        && !p.is_empty()
        && p.chars().all(|c| c.is_ascii_digit())
    {
        return (h, Some(p));
    }
    (host_port, None)
}

fn clean_repo_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('/').trim_end_matches('/');
    trimmed.strip_suffix(".git").unwrap_or(trimmed).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_scp_ssh_https_credentials_nested_paths_and_aliases() {
        let aliases = HashMap::new();
        let a = normalize_remote_url("git@github.com:Team/App.git", &aliases);
        let b = normalize_remote_url("https://user:secret@github.com/team/app", &aliases);
        let c = normalize_remote_url("ssh://git@github.com:22/Team/App.git", &aliases);
        match (&a, &b, &c) {
            (
                NormalizedRemoteKey::Verified {
                    canonical_key: ka, ..
                },
                NormalizedRemoteKey::Verified {
                    canonical_key: kb, ..
                },
                NormalizedRemoteKey::Verified {
                    canonical_key: kc, ..
                },
            ) => {
                assert_eq!(ka, "github.com/team/app");
                assert_eq!(ka, kb);
                assert_eq!(kb, kc);
            }
            _ => panic!("expected verified keys"),
        }

        // Unmapped SSH alias requires review
        let alias = normalize_remote_url("git@work:team/app.git", &aliases);
        assert!(matches!(alias, NormalizedRemoteKey::UnresolvedAlias { .. }));

        // Mapped SSH alias resolves cleanly
        let mut mapped = HashMap::new();
        mapped.insert("work".to_string(), "github.com".to_string());
        let resolved = normalize_remote_url("git@work:team/app.git", &mapped);
        assert!(matches!(
            resolved,
            NormalizedRemoteKey::Verified { ref canonical_key, .. } if canonical_key == "github.com/team/app"
        ));

        // Nested namespaces on self-managed GitLab stay distinct
        let g1 = normalize_remote_url("https://gitlab.example/a/b/app.git", &aliases);
        let g2 = normalize_remote_url("https://gitlab.example/a/c/app.git", &aliases);
        assert_ne!(g1, g2);
    }
}
