use std::path::Path;

/// The exact commands this app used before launcher templates became configurable — kept as the
/// fallback when a user has never set a preference.
pub const DEFAULT_IDE_TEMPLATE: &str = "code.cmd {path}";
pub const DEFAULT_TERMINAL_TEMPLATE: &str = "wt.exe -d {path}";
pub const DEFAULT_EXPLORER_TEMPLATE: &str = "explorer.exe {path}";
/// Opens one file at one line. Separate from `DEFAULT_IDE_TEMPLATE` because the "goto" form is
/// editor-specific and cannot share the folder template without breaking "open this project".
pub const DEFAULT_IDE_GOTO_TEMPLATE: &str = "code.cmd --goto {file}:{line}";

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

/// Builds argv for "open this file at this line" from an open-at-line template. Requires both
/// `{file}` and `{line}`; `{path}` (the checkout folder) is substituted too when the template
/// uses it. Same tokenizer as every other template: no shell, no metacharacters.
pub fn build_launcher_goto_argv(
    template: &str,
    checkout: &Path,
    file: &Path,
    line: u32,
) -> Result<Vec<String>, &'static str> {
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
    if !tokens.iter().any(|t| t.contains("{file}")) {
        return Err("Open-at-line template must include {file}.");
    }
    if !tokens.iter().any(|t| t.contains("{line}")) {
        return Err("Open-at-line template must include {line}.");
    }

    let checkout_str = checkout.to_string_lossy();
    let file_str = file.to_string_lossy();
    let line_str = line.to_string();
    Ok(tokens
        .into_iter()
        .map(|t| {
            t.replace("{path}", &checkout_str)
                .replace("{file}", &file_str)
                .replace("{line}", &line_str)
        })
        .collect())
}

/// Validates an open-at-line template without needing a real file.
pub fn validate_launcher_goto_template(template: &str) -> Result<(), &'static str> {
    build_launcher_goto_argv(template, Path::new("."), Path::new("./file"), 1).map(|_| ())
}

/// Resolves a bare launcher program name (such as `cursor` or `code`) against `PATH` using
/// Windows `PATHEXT` (`.exe`, `.cmd`, `.bat`, `.com`) so users do not have to remember `.cmd`
/// extensions when configuring editor templates. Paths that already include a directory separator
/// or extension are returned as-is.
pub fn resolve_launcher_program(program: &str) -> std::path::PathBuf {
    let candidate = std::path::PathBuf::from(program);
    #[cfg(windows)]
    {
        if candidate.components().count() == 1 && candidate.extension().is_none() {
            let exts: Vec<String> = std::env::var("PATHEXT")
                .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase())
                .collect();
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    for ext in &exts {
                        let with_ext = dir.join(format!("{program}{ext}"));
                        if with_ext.is_file() {
                            return with_ext;
                        }
                    }
                }
            }
        }
    }
    candidate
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
        assert!(validate_launcher_goto_template(DEFAULT_IDE_GOTO_TEMPLATE).is_ok());
    }

    #[test]
    fn builds_goto_argv_with_file_and_line() {
        let argv = build_launcher_goto_argv(
            "code.cmd --goto {file}:{line}",
            Path::new("C:\\Work\\app"),
            Path::new("C:\\Work\\app\\src\\main.rs"),
            42,
        )
        .expect("argv");
        assert_eq!(
            argv,
            vec!["code.cmd", "--goto", "C:\\Work\\app\\src\\main.rs:42"]
        );
    }

    #[test]
    fn goto_template_requires_both_file_and_line() {
        assert!(validate_launcher_goto_template("code.cmd --goto {file}").is_err());
        assert!(validate_launcher_goto_template("code.cmd --goto {line}").is_err());
        assert!(validate_launcher_goto_template("code.cmd {path}").is_err());
        assert!(validate_launcher_goto_template("subl {file}:{line}").is_ok());
    }
}
