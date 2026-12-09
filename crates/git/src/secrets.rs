#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretFinding {
    pub rule: &'static str,
    pub path: String,
    pub blocking: bool,
}

const SENSITIVE_FILENAMES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.production",
    "id_rsa",
    "id_ed25519",
    "credentials.json",
    ".npmrc",
    ".pypirc",
];

const SENSITIVE_EXTENSIONS: &[&str] = &[".pem", ".key", ".p12", ".pfx"];

const HIGH_CONFIDENCE_PATTERNS: &[(&str, &str)] = &[
    ("github_pat", "ghp_"),
    ("github_fine_grained_pat", "github_pat_"),
    ("gitlab_pat", "glpat-"),
    ("aws_access_key", "AKIA"),
    ("private_key_block", "-----BEGIN PRIVATE KEY-----"),
    ("rsa_private_key", "-----BEGIN RSA PRIVATE KEY-----"),
];

/// Inspects a path name and content bytes for sensitive files or high-confidence secret tokens.
/// Reports ONLY rule name and path — never returns matched secret values.
pub fn scan_content_for_secrets(path: &str, content: &[u8]) -> Vec<SecretFinding> {
    let mut findings = Vec::new();
    let lower_path = path.to_ascii_lowercase();
    let file_name = lower_path.rsplit(['/', '\\']).next().unwrap_or(&lower_path);

    if SENSITIVE_FILENAMES.contains(&file_name)
        || SENSITIVE_EXTENSIONS
            .iter()
            .any(|ext| file_name.ends_with(ext))
    {
        findings.push(SecretFinding {
            rule: "sensitive_filename",
            path: path.to_string(),
            blocking: true,
        });
    }

    let text = String::from_utf8_lossy(content);
    for (rule, pattern) in HIGH_CONFIDENCE_PATTERNS {
        if text.contains(pattern) {
            findings.push(SecretFinding {
                rule,
                path: path.to_string(),
                blocking: true,
            });
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_scanner_flags_sensitive_filenames_and_historical_tokens_without_leaking_value() {
        let env_hits = scan_content_for_secrets("config/.env", b"PORT=3000");
        assert_eq!(env_hits.len(), 1);
        assert_eq!(env_hits[0].rule, "sensitive_filename");

        let token_hits =
            scan_content_for_secrets("src/old.ts", b"const token = 'ghp_1234567890abcdef';");
        assert_eq!(token_hits.len(), 1);
        assert_eq!(token_hits[0].rule, "github_pat");
        assert!(token_hits[0].blocking);
    }
}
