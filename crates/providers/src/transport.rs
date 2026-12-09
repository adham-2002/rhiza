use crate::ProviderError;
use crate::http::{HttpRequest, HttpResponse, HttpTransport};
use std::time::Duration;

/// Real `HttpTransport` backed by a blocking `reqwest` client. Every caller already builds
/// requests through `validate_https_instance`/`validate_same_origin_link`, but this layer
/// re-checks HTTPS at send time too — a last line of defense against a future caller that
/// forgets to validate, since a credential-bearing request to a non-HTTPS URL must never leave
/// the process.
pub struct ReqwestTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, ProviderError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .user_agent("SpiderGit/0.1")
            .build()
            .map_err(|e| ProviderError::Transient(format!("Failed to build HTTP client: {e}")))?;
        Ok(Self { client })
    }
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new().expect("default reqwest client configuration is always valid")
    }
}

impl HttpTransport for ReqwestTransport {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, ProviderError> {
        let parsed = url::Url::parse(&request.url)
            .map_err(|_| ProviderError::InvalidHost("Malformed request URL.".to_string()))?;
        if parsed.scheme() != "https" {
            return Err(ProviderError::InvalidHost(
                "Refusing to send a credential-bearing request over a non-HTTPS URL.".to_string(),
            ));
        }

        let method = match request.method {
            "GET" => reqwest::Method::GET,
            "POST" => reqwest::Method::POST,
            "PATCH" => reqwest::Method::PATCH,
            "DELETE" => reqwest::Method::DELETE,
            other => {
                return Err(ProviderError::Transient(format!(
                    "Unsupported HTTP method '{other}'."
                )));
            }
        };

        let mut builder = self.client.request(method, parsed);
        for (key, value) in &request.headers {
            builder = builder.header(key, value);
        }
        if let Some(body) = request.body {
            builder = builder
                .header("Content-Type", "application/json")
                .body(body);
        }

        let response = builder.send().map_err(|e| {
            if e.is_timeout() {
                ProviderError::Transient("Request to provider timed out.".to_string())
            } else if e.is_connect() {
                ProviderError::Transient("Could not connect to provider host.".to_string())
            } else {
                ProviderError::Transient(format!("HTTP request failed: {e}"))
            }
        })?;

        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
            .collect();
        let body = response
            .text()
            .map_err(|_| ProviderError::Transient("Failed to read response body.".to_string()))?;

        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}
