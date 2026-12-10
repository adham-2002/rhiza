use crate::trust::TrustError;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationClass {
    Status,
    Probe,
    Fetch,
    Push,
    Clone,
    Search,
    LocalMutation,
}

impl OperationClass {
    /// Initial execution timeout budget from `docs/design/safety.md`.
    pub fn default_timeout(self) -> Duration {
        match self {
            Self::Status => Duration::from_secs(8),
            Self::Probe => Duration::from_secs(15),
            Self::Fetch | Self::Push => Duration::from_secs(60),
            Self::Clone => Duration::from_secs(180),
            Self::Search => Duration::from_secs(10),
            Self::LocalMutation => Duration::from_secs(30),
        }
    }
}

/// Strictly typed Git operations. No generic `run_git` or arbitrary argv is exposed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GitOperation {
    StatusPorcelainV2,
    LogRecent {
        max_count: u32,
    },
    /// `git rev-parse --is-shallow-repository` — read-only probe of whether this checkout's
    /// history stops at a fetch boundary (a shallow clone), so callers can say so instead of
    /// presenting a truncated log as a complete history.
    IsShallowRepository,
    ListRemotes,
    LsRemote {
        remote: String,
    },
    FetchRemote {
        remote: String,
    },
}

impl GitOperation {
    pub fn class(&self) -> OperationClass {
        match self {
            Self::StatusPorcelainV2
            | Self::LogRecent { .. }
            | Self::ListRemotes
            | Self::IsShallowRepository => OperationClass::Status,
            Self::LsRemote { .. } => OperationClass::Probe,
            Self::FetchRemote { .. } => OperationClass::Fetch,
        }
    }

    pub fn validate(&self) -> Result<(), TrustError> {
        match self {
            Self::StatusPorcelainV2 | Self::ListRemotes | Self::IsShallowRepository => Ok(()),
            Self::LogRecent { max_count } => {
                if *max_count == 0 || *max_count > 200 {
                    return Err(TrustError::InvalidOperand(
                        "Log page size must be between 1 and 200.".to_string(),
                    ));
                }
                Ok(())
            }
            Self::LsRemote { remote } | Self::FetchRemote { remote } => {
                validate_remote_name(remote)
            }
        }
    }

    /// Produces a safe argv array with optional integrations disabled on automatic reads.
    pub fn to_argv(&self) -> Result<Vec<String>, TrustError> {
        self.validate()?;
        let mut args = vec![
            "--no-optional-locks".to_string(),
            "-c".to_string(),
            "core.quotepath=false".to_string(),
            "-c".to_string(),
            "core.fsmonitor=false".to_string(),
        ];

        match self {
            Self::StatusPorcelainV2 => {
                args.extend([
                    "status".to_string(),
                    "--porcelain=v2".to_string(),
                    "--branch".to_string(),
                    "--show-stash".to_string(),
                    "--untracked-files=normal".to_string(),
                    "-z".to_string(),
                ]);
            }
            Self::LogRecent { max_count } => {
                args.extend([
                    "log".to_string(),
                    format!("-n{max_count}"),
                    "--format=%H%x1f%ct%x1f%an%x1f%s%x00".to_string(),
                ]);
            }
            Self::ListRemotes => {
                args.extend(["remote".to_string(), "-v".to_string()]);
            }
            Self::IsShallowRepository => {
                args.extend([
                    "rev-parse".to_string(),
                    "--is-shallow-repository".to_string(),
                ]);
            }
            Self::LsRemote { remote } => {
                args.extend(["ls-remote".to_string(), "--".to_string(), remote.clone()]);
            }
            Self::FetchRemote { remote } => {
                args.extend([
                    "fetch".to_string(),
                    "--no-tags".to_string(),
                    "--".to_string(),
                    remote.clone(),
                ]);
            }
        }

        Ok(args)
    }
}

/// Rejects empty, option-like (leading `-`), whitespace, or control-character remote names.
pub fn validate_remote_name(remote: &str) -> Result<(), TrustError> {
    if remote.is_empty() || remote.len() > 128 {
        return Err(TrustError::InvalidOperand(
            "Remote name must be 1 to 128 characters.".to_string(),
        ));
    }
    if remote.starts_with('-') {
        return Err(TrustError::InvalidOperand(
            "Option-like remote names are rejected.".to_string(),
        ));
    }
    if remote.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(TrustError::InvalidOperand(
            "Remote name contains forbidden whitespace or control characters.".to_string(),
        ));
    }
    Ok(())
}
