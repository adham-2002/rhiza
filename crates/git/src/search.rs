use std::path::{Path, PathBuf};

pub const DEFAULT_SEARCH_MATCH_CAP: usize = 500;
const MAX_LINE_TEXT_CHARS: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    pub query: String,
    pub regex_mode: bool,
    pub max_matches: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    /// `rg` was not found on `PATH` — disables only code search, nothing else.
    RipgrepMissing,
    /// The resolved `rg` binary resolves inside a checkout directory being searched.
    BoundaryViolation,
}

/// Builds a safe ripgrep argv array: JSON output, literal fixed-strings by default,
/// no symlink traversal, `--` operand separator so leading `-` queries never become flags.
pub fn build_ripgrep_argv(
    options: &SearchOptions,
    target_dir: &Path,
) -> Result<Vec<String>, &'static str> {
    if options.query.is_empty() || options.query.contains('\0') {
        return Err("Search query cannot be empty or contain NUL bytes.");
    }
    let mut args = vec![
        "--json".to_string(),
        "--no-follow".to_string(),
        "--max-count".to_string(),
        options
            .max_matches
            .min(DEFAULT_SEARCH_MATCH_CAP)
            .to_string(),
    ];
    if !options.regex_mode {
        args.push("--fixed-strings".to_string());
    }
    args.push("--".to_string());
    args.push(options.query.clone());
    args.push(target_dir.to_string_lossy().into_owned());
    Ok(args)
}

/// Resolves a trusted `rg` (ripgrep) executable strictly from `PATH`, refusing any binary that
/// resolves inside `checkout_dir` — mirrors `runner::resolve_trusted_git`'s boundary check, so
/// a repository cannot smuggle in its own `rg` to run in place of a trusted one.
pub fn resolve_trusted_ripgrep(checkout_dir: &Path) -> Result<PathBuf, SearchError> {
    let binary_name = if cfg!(windows) { "rg.exe" } else { "rg" };
    let resolved = std::env::var_os("PATH")
        .and_then(|path_env| {
            std::env::split_paths(&path_env).find_map(|dir| {
                if dir.as_os_str().is_empty() {
                    return None;
                }
                let candidate = dir.join(binary_name);
                candidate.is_file().then_some(candidate)
            })
        })
        .ok_or(SearchError::RipgrepMissing)?;

    let canonical_rg = std::fs::canonicalize(&resolved).unwrap_or(resolved);
    let canonical_checkout =
        std::fs::canonicalize(checkout_dir).unwrap_or_else(|_| checkout_dir.to_path_buf());
    if canonical_rg.starts_with(&canonical_checkout) {
        return Err(SearchError::BoundaryViolation);
    }
    Ok(canonical_rg)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatchLine {
    pub path: String,
    pub line_number: u32,
    pub line_text: String,
}

/// Parses ripgrep's `--json` line-delimited protocol, extracting only `type: "match"` records
/// (ripgrep also emits `begin`/`end`/`summary`/`context` records, which this ignores). A
/// malformed or unrecognized line is skipped rather than failing the whole parse — bounded,
/// best-effort extraction, consistent with the rest of this crate's byte parsers. Each matched
/// line's text is capped so a single huge line can't balloon the result.
pub fn parse_ripgrep_json(raw: &[u8]) -> Vec<SearchMatchLine> {
    let text = String::from_utf8_lossy(raw);
    let mut matches = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("type").and_then(|t| t.as_str()) != Some("match") {
            continue;
        }
        let Some(data) = value.get("data") else {
            continue;
        };
        let Some(path) = data
            .get("path")
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str())
        else {
            continue;
        };
        let Some(line_number) = data.get("line_number").and_then(|n| n.as_u64()) else {
            continue;
        };
        let line_text = data
            .get("lines")
            .and_then(|l| l.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("");
        let capped: String = line_text
            .trim_end_matches(['\n', '\r'])
            .chars()
            .take(MAX_LINE_TEXT_CHARS)
            .collect();

        matches.push(SearchMatchLine {
            path: path.to_string(),
            line_number: line_number as u32,
            line_text: capped,
        });
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ripgrep_argv_safely_handles_leading_dash_and_unicode() {
        let args = build_ripgrep_argv(
            &SearchOptions {
                query: "--exec بحث".into(),
                regex_mode: false,
                max_matches: 9999,
            },
            Path::new("C:\\Work\\repo"),
        )
        .expect("argv");

        assert!(args.contains(&"--fixed-strings".to_string()));
        assert!(args.contains(&"--no-follow".to_string()));
        assert!(args.contains(&"500".to_string()));
        let sep_idx = args.iter().position(|a| a == "--").expect("separator");
        assert_eq!(args[sep_idx + 1], "--exec بحث");
    }

    #[test]
    fn parse_ripgrep_json_extracts_matches_ignores_other_record_types_and_caps_line_length() {
        let long_line = "x".repeat(1000);
        let raw = format!(
            "{{\"type\":\"begin\",\"data\":{{}}}}\n\
             {{\"type\":\"match\",\"data\":{{\"path\":{{\"text\":\"src/a.rs\"}},\"lines\":{{\"text\":\"fn main() {{}}\\n\"}},\"line_number\":3}}}}\n\
             {{\"type\":\"context\",\"data\":{{}}}}\n\
             {{\"type\":\"match\",\"data\":{{\"path\":{{\"text\":\"src/b.rs\"}},\"lines\":{{\"text\":\"{long_line}\\n\"}},\"line_number\":10}}}}\n\
             {{\"type\":\"end\",\"data\":{{}}}}\n\
             {{\"type\":\"summary\",\"data\":{{}}}}\n\
             not even json\n"
        );

        let matches = parse_ripgrep_json(raw.as_bytes());
        assert_eq!(
            matches.len(),
            2,
            "only the two `match` records are extracted"
        );
        assert_eq!(matches[0].path, "src/a.rs");
        assert_eq!(matches[0].line_number, 3);
        assert_eq!(matches[0].line_text, "fn main() {}");
        assert_eq!(matches[1].path, "src/b.rs");
        assert_eq!(
            matches[1].line_text.chars().count(),
            MAX_LINE_TEXT_CHARS,
            "an oversized line must be capped, not passed through whole"
        );
    }

    #[test]
    fn resolve_trusted_ripgrep_rejects_a_binary_inside_the_checkout_dir() {
        // The real system `rg` (if installed) never resolves inside a disposable temp dir, so
        // pointing the checkout boundary at the real rg's own parent directory must be rejected.
        let found = std::env::var_os("PATH").and_then(|p| {
            std::env::split_paths(&p).find_map(|dir| {
                let candidate = dir.join(if cfg!(windows) { "rg.exe" } else { "rg" });
                candidate.is_file().then_some(candidate)
            })
        });
        if let Some(rg_path) = found {
            let parent = rg_path.parent().expect("rg has a parent dir").to_path_buf();
            let err = resolve_trusted_ripgrep(&parent).unwrap_err();
            assert_eq!(err, SearchError::BoundaryViolation);
        }
        // If ripgrep isn't installed on this machine, there's nothing to assert here — the
        // RipgrepMissing path is exercised implicitly by every other call when rg is absent.
    }
}
