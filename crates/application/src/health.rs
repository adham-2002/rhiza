use spidergit_domain::{HEALTH_SCHEMA_VERSION, HealthResponse};
use spidergit_git::detect_git_with_path;
use std::ffi::OsStr;
use std::time::{SystemTime, UNIX_EPOCH};

fn current_timestamp_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("epoch:{secs}")
}

pub fn collect_health(app_version: &str, path_override: Option<&OsStr>) -> HealthResponse {
    HealthResponse {
        schema_version: HEALTH_SCHEMA_VERSION,
        app_version: app_version.to_string(),
        platform: std::env::consts::OS.to_string(),
        git: detect_git_with_path(path_override),
        checked_at: current_timestamp_utc(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_health_serializes_expected_contract_keys() {
        let response = collect_health("0.1.0", Some(OsStr::new("")));
        let json = serde_json::to_value(&response).expect("serialize health");
        assert_eq!(json["schemaVersion"], HEALTH_SCHEMA_VERSION);
        assert_eq!(json["appVersion"], "0.1.0");
        assert_eq!(json["platform"], std::env::consts::OS);
        assert_eq!(json["git"]["available"], false);
        assert!(json["checkedAt"].as_str().is_some());
    }
}
