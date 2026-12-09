use spidergit_domain::TrustState;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TrustError {
    #[error("Unknown checkout target ID")]
    UnknownTarget,
    #[error("Checkout is untrusted and requires user approval")]
    UntrustedTarget,
    #[error("Checkout is quarantined due to unsupported or unsafe Git configuration: {0}")]
    QuarantinedConfig(String),
    #[error("Target escaped registered root boundary or was replaced by a reparse point")]
    BoundaryViolation,
    #[error("Invalid Git operand: {0}")]
    InvalidOperand(String),
    #[error("Target directory is missing or inaccessible")]
    MissingDirectory,
}

#[derive(Debug, Clone)]
pub struct RegisteredTarget {
    pub id: String,
    pub root_canonical: PathBuf,
    pub checkout_path: PathBuf,
    pub trust: TrustState,
}

#[derive(Debug, Default)]
pub struct TargetRegistry {
    targets: HashMap<String, RegisteredTarget>,
}

impl TargetRegistry {
    pub fn register(&mut self, target: RegisteredTarget) {
        self.targets.insert(target.id.clone(), target);
    }

    pub fn get(&self, id: &str) -> Option<&RegisteredTarget> {
        self.targets.get(id)
    }

    /// Resolves and verifies target containment, reparse points, trust state, and hostile config
    /// immediately before process launch.
    pub fn verify_for_execution(&self, id: &str) -> Result<PathBuf, TrustError> {
        let target = self.targets.get(id).ok_or(TrustError::UnknownTarget)?;

        match target.trust {
            TrustState::Untrusted => return Err(TrustError::UntrustedTarget),
            TrustState::Quarantined => {
                return Err(TrustError::QuarantinedConfig(
                    "Checkout is quarantined.".to_string(),
                ));
            }
            TrustState::Trusted => {}
        }

        if is_reparse_or_symlink(&target.checkout_path)? {
            return Err(TrustError::BoundaryViolation);
        }

        let canonical_target = std::fs::canonicalize(&target.checkout_path)
            .map_err(|_| TrustError::MissingDirectory)?;
        let canonical_root = std::fs::canonicalize(&target.root_canonical)
            .map_err(|_| TrustError::MissingDirectory)?;

        if !canonical_target.starts_with(&canonical_root) {
            return Err(TrustError::BoundaryViolation);
        }

        inspect_git_config_safety(&canonical_target)?;
        Ok(canonical_target)
    }
}

fn is_reparse_or_symlink(path: &Path) -> Result<bool, TrustError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| TrustError::MissingDirectory)?;
    if meta.file_type().is_symlink() {
        return Ok(true);
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Ok(true);
        }
    }

    Ok(false)
}

const HOSTILE_CONFIG_KEYS: &[&str] = &[
    "fsmonitor",
    "sshcommand",
    "hookspath",
    "pager",
    "textconv",
    "smudge",
    "clean",
    "askpass",
    "external",
];

/// Scans `<checkout>/.git/config` for unsafe execution-triggering directives before running reads.
pub fn inspect_git_config_safety(checkout_dir: &Path) -> Result<(), TrustError> {
    let config_path = checkout_dir.join(".git").join("config");
    if !config_path.is_file() {
        return Ok(());
    }

    let content = std::fs::read_to_string(&config_path)
        .map_err(|_| TrustError::QuarantinedConfig("Unreadable Git config".to_string()))?;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with('[')
        {
            continue;
        }
        if let Some((key, _val)) = line.split_once('=') {
            let normalized_key = key.trim().to_ascii_lowercase();
            if HOSTILE_CONFIG_KEYS.contains(&normalized_key.as_str()) {
                return Err(TrustError::QuarantinedConfig(format!(
                    "Disallowed Git config directive '{normalized_key}'"
                )));
            }
        }
    }

    Ok(())
}

/// Environment variables stripped before launching Git to prevent repository-routing overrides.
pub const STRIPPED_GIT_ENV_VARS: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_GLOBAL",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_EXTERNAL_DIFF",
];
