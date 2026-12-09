use crate::LocalItemKind;
use serde::{Deserialize, Serialize};

pub const DEFAULT_SCAN_DEPTH: u32 = 3;

pub const DEFAULT_EXCLUSIONS: &[&str] = &[
    ".git",
    "node_modules",
    "dist",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    "bin",
    "obj",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum ManifestKind {
    Node,
    Python,
    DotNet,
    Rust,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct DiscoveredEntry {
    pub display_path: String,
    pub canonical_key: String,
    pub common_git_dir_key: Option<String>,
    pub volume_file_id: Option<String>,
    pub kind: LocalItemKind,
    pub manifest: Option<ManifestKind>,
    pub linked_worktree: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct DiscoveryIssue {
    pub display_path: String,
    pub code: String,
    pub safe_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct DiscoveryReport {
    pub root_canonical: String,
    pub entries: Vec<DiscoveredEntry>,
    pub issues: Vec<DiscoveryIssue>,
    pub excluded_count: u32,
}

/// Normalizes a path string for stable case-insensitive comparison on Windows.
pub fn normalize_canonical_key(raw: &str) -> String {
    let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(raw).replace('\\', "/");
    let no_trailing = if trimmed.len() > 3 && trimmed.ends_with('/') {
        trimmed.trim_end_matches('/')
    } else {
        trimmed.as_str()
    };

    #[cfg(windows)]
    {
        no_trailing.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        no_trailing.to_string()
    }
}

/// Returns true if `candidate` equals or is nested inside `existing`, or vice versa.
pub fn paths_overlap(a: &str, b: &str) -> bool {
    let na = normalize_canonical_key(a);
    let nb = normalize_canonical_key(b);
    if na == nb {
        return true;
    }
    let a_prefix = format!("{na}/");
    let b_prefix = format!("{nb}/");
    nb.starts_with(&a_prefix) || na.starts_with(&b_prefix)
}
