use spidergit_domain::GitToolStatus;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_VERSION_BYTES: usize = 128;

/// Resolves a Git executable strictly from the supplied PATH entries (never current working dir).
pub fn resolve_git_in_path(path_env: &OsStr) -> Option<PathBuf> {
    if path_env.is_empty() {
        return None;
    }

    #[cfg(windows)]
    let binary_name = "git.exe";
    #[cfg(not(windows))]
    let binary_name = "git";

    for dir in std::env::split_paths(path_env) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

pub fn detect_git_with_path(path_override: Option<&OsStr>) -> GitToolStatus {
    let resolved_path = match path_override {
        Some(custom) => resolve_git_in_path(custom),
        None => std::env::var_os("PATH").and_then(|p| resolve_git_in_path(&p)),
    };

    let Some(git_bin) = resolved_path else {
        return GitToolStatus {
            available: false,
            version: None,
            diagnostic: Some(
                "Git was not found on PATH. Install Git for Windows, then select Retry."
                    .to_string(),
            ),
        };
    };

    let mut cmd = Command::new(&git_bin);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.output() {
        Ok(output) if output.status.success() => {
            let raw = String::from_utf8_lossy(&output.stdout);
            let line = raw
                .lines()
                .next()
                .map(str::trim)
                .unwrap_or_default()
                .chars()
                .take(MAX_VERSION_BYTES)
                .collect::<String>();

            if line.is_empty() {
                GitToolStatus {
                    available: false,
                    version: None,
                    diagnostic: Some(
                        "Git returned an empty version response. Reinstall Git for Windows and select Retry."
                            .to_string(),
                    ),
                }
            } else {
                GitToolStatus {
                    available: true,
                    version: Some(line),
                    diagnostic: None,
                }
            }
        }
        Ok(_) => GitToolStatus {
            available: false,
            version: None,
            diagnostic: Some(
                "Git could not be executed cleanly. Verify your Git installation and select Retry."
                    .to_string(),
            ),
        },
        Err(_) => GitToolStatus {
            available: false,
            version: None,
            diagnostic: Some(
                "Git was not found on PATH. Install Git for Windows, then select Retry."
                    .to_string(),
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_git_missing_returns_readable_diagnostic() {
        let status = detect_git_with_path(Some(OsStr::new("")));
        assert!(!status.available);
        assert!(status.version.is_none());
        let diagnostic = status.diagnostic.expect("expected readable diagnostic");
        assert!(diagnostic.contains("Install Git"));
        assert!(!diagnostic.contains("C:\\"));
    }

    #[test]
    fn detect_git_on_system_path_succeeds() {
        let status = detect_git_with_path(None);
        assert!(
            status.available,
            "expected Git to be available on dev machine"
        );
        let version = status.version.expect("expected Git version string");
        assert!(version.starts_with("git version"));
        assert!(status.diagnostic.is_none());
    }
}
