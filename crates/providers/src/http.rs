use crate::ProviderError;
use std::collections::HashMap;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedInstance {
    pub base_url: Url,
    pub instance_key: String,
}

/// Validates HTTPS, explicit host, optional base path, and rejects embedded credentials.
pub fn validate_https_instance(raw_url: &str) -> Result<ValidatedInstance, ProviderError> {
    let parsed = Url::parse(raw_url.trim())
        .map_err(|_| ProviderError::InvalidHost("Malformed instance URL.".to_string()))?;

    if parsed.scheme() != "https" {
        return Err(ProviderError::InvalidHost(
            "Provider instance must use HTTPS.".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ProviderError::InvalidHost(
            "Embedded credentials in instance URL are rejected.".to_string(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ProviderError::InvalidHost("Missing host in instance URL.".to_string()))?;

    let port_suffix = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
    let path_trimmed = parsed.path().trim_end_matches('/');
    let instance_key = format!(
        "{}{}{}",
        host.to_ascii_lowercase(),
        port_suffix,
        path_trimmed
    );

    Ok(ValidatedInstance {
        base_url: parsed,
        instance_key,
    })
}

/// Ensures pagination links never cross origins (preventing credential leakage).
pub fn validate_same_origin_link(
    instance: &ValidatedInstance,
    next_url: &str,
) -> Result<Url, ProviderError> {
    let parsed = Url::parse(next_url.trim())
        .map_err(|_| ProviderError::InvalidHost("Malformed pagination URL.".to_string()))?;
    if parsed.origin() != instance.base_url.origin() {
        return Err(ProviderError::InvalidHost(
            "Cross-origin pagination redirect rejected.".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ProviderError::InvalidHost(
            "Embedded credentials in pagination URL rejected.".to_string(),
        ));
    }
    Ok(parsed)
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub trait HttpTransport: Send + Sync {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, ProviderError>;
}

/// Redacts authorization headers before any diagnostic logging.
pub fn redact_headers(headers: &HashMap<String, String>) -> HashMap<String, String> {
    headers
        .iter()
        .map(|(k, v)| {
            let lower = k.to_ascii_lowercase();
            if lower == "authorization" || lower == "private-token" || lower.contains("token") {
                (k.clone(), "[REDACTED]".to_string())
            } else {
                (k.clone(), v.clone())
            }
        })
        .collect()
}

/// Parses RFC 5988 `Link: <https://...>; rel="next"` header.
pub fn parse_next_link_header(link_header: &str) -> Option<String> {
    for part in link_header.split(',') {
        let segments: Vec<&str> = part.split(';').map(str::trim).collect();
        if segments.len() >= 2 && segments[1..].contains(&r#"rel="next""#) {
            let url_part = segments[0].trim();
            if let Some(inner) = url_part.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
                return Some(inner.to_string());
            }
        }
    }
    None
}
