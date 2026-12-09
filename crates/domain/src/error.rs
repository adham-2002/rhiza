use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum IpcErrorCode {
    Denied,
    Missing,
    Corrupt,
    Unavailable,
    Timeout,
    Cancelled,
    InvalidInput,
    Authentication,
    RateLimit,
    StaleReview,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub safe_message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts-bindings", ts(optional))]
    pub diagnostic_id: Option<String>,
}

impl IpcError {
    pub fn new(code: IpcErrorCode, safe_message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            safe_message: sanitize_safe_message(&safe_message.into()),
            retryable,
            diagnostic_id: None,
        }
    }
}

/// Ensures user-facing IPC error messages never expose raw filesystem paths or stack traces.
pub fn sanitize_safe_message(raw: &str) -> String {
    let first_line = raw.lines().next().unwrap_or_default().trim();
    if first_line.is_empty() || contains_raw_path(first_line) {
        return "An unexpected native error occurred.".to_string();
    }
    first_line.chars().take(240).collect()
}

fn contains_raw_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    for window in bytes.windows(3) {
        if window[0].is_ascii_alphabetic() && window[1] == b':' && window[2] == b'\\' {
            return true;
        }
    }
    s.contains("\\\\") || s.contains("/Users/") || s.contains("/home/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_redacts_windows_paths_and_multiline_traces() {
        let msg = sanitize_safe_message("Failed reading C:\\Users\\owner\\repo\nat stack:1:1");
        assert_eq!(msg, "An unexpected native error occurred.");
    }

    #[test]
    fn sanitize_preserves_clean_single_line_message() {
        let msg = sanitize_safe_message("Git was not found on PATH.");
        assert_eq!(msg, "Git was not found on PATH.");
    }
}
