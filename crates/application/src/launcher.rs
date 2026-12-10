use std::path::Path;

/// The exact commands this app used before launcher templates became configurable — kept as the
/// fallback when a user has never set a preference.
pub const DEFAULT_IDE_TEMPLATE: &str = "code.cmd {path}";
pub const DEFAULT_TERMINAL_TEMPLATE: &str = "wt.exe -d {path}";
pub const DEFAULT_EXPLORER_TEMPLATE: &str = "explorer.exe {path}";

/// Splits a user-provided command template into argv tokens (whitespace-separated, double-quote
/// grouping for tokens containing spaces — no shell metacharacters are interpreted: no `$`,
/// backticks, pipes or redirection), then substitutes the literal `{path}` placeholder with
/// `path` inside each token. Never invoked through a shell; the returned argv is passed straight
/// to `Command::new(argv[0]).args(&argv[1..])`.
pub fn build_launcher_argv(template: &str, path: &Path) -> Result<Vec<String>, &'static str> {
    let trimmed = template.trim();
    if trimmed.is_empty() {
        return Err("Command template cannot be empty.");
    }
    if trimmed.contains('\0') {
        return Err("Command template cannot contain NUL bytes.");
    }

    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err("Command template cannot be empty.");
    }
    if !tokens.iter().any(|t| t.contains("{path}")) {
        return Err("Command template must include {path}.");
    }

    let path_str = path.to_string_lossy();
    Ok(tokens
        .into_iter()
        .map(|t| t.replace("{path}", &path_str))
        .collect())
}

/// Validates a template without needing a real path — used before persisting a user's setting.
pub fn validate_launcher_template(template: &str) -> Result<(), &'static str> {
    build_launcher_argv(template, Path::new(".")).map(|_| ())
}

fn tokenize(input: &str) -> Result<Vec<String>, &'static str> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if in_quotes {
        return Err("Command template has an unterminated quote.");
    }
    if has_token {
        tokens.push(current);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_argv_substituting_path_and_honors_quoted_tokens() {
        let argv = build_launcher_argv(
            r#"cursor --new-window "{path}""#,
            Path::new("C:\\Work\\app"),
        )
        .expect("argv");
        assert_eq!(argv, vec!["cursor", "--new-window", "C:\\Work\\app"]);
    }

    #[test]
    fn substitutes_path_inside_a_flag_style_token() {
        let argv = build_launcher_argv("wt.exe -d {path}", Path::new("C:\\Dev")).expect("argv");
        assert_eq!(argv, vec!["wt.exe", "-d", "C:\\Dev"]);
    }

    #[test]
    fn rejects_empty_template() {
        assert!(build_launcher_argv("   ", Path::new("C:\\x")).is_err());
    }

    #[test]
    fn rejects_template_missing_path_placeholder() {
        assert!(build_launcher_argv("code.cmd", Path::new("C:\\x")).is_err());
    }

    #[test]
    fn rejects_unterminated_quote() {
        assert!(build_launcher_argv("code \"{path}", Path::new("C:\\x")).is_err());
    }

    #[test]
    fn default_templates_are_valid() {
        assert!(validate_launcher_template(DEFAULT_IDE_TEMPLATE).is_ok());
        assert!(validate_launcher_template(DEFAULT_TERMINAL_TEMPLATE).is_ok());
        assert!(validate_launcher_template(DEFAULT_EXPLORER_TEMPLATE).is_ok());
    }
}
