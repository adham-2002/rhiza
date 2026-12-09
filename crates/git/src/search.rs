use std::path::Path;

pub const DEFAULT_SEARCH_MATCH_CAP: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    pub query: String,
    pub regex_mode: bool,
    pub max_matches: usize,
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
}
