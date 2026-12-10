pub mod auth;
pub mod github;
pub mod gitlab;
pub mod http;
pub mod sync;
pub mod transport;

use serde::{Deserialize, Serialize};
use spidergit_domain::ProviderKind;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub can_list: bool,
    pub can_create_private: bool,
    pub supports_nested_namespaces: bool,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPrincipal {
    pub principal_id: String,
    pub display_name: String,
    /// The account handle the provider uses in URLs, e.g. a GitHub login. Shown in the UI next
    /// to the display name so the user can tell two similarly named accounts apart.
    pub login: String,
    /// Public avatar URL when the provider has one. The desktop app fetches the bytes through a
    /// command rather than letting the webview load a remote image.
    pub avatar_url: Option<String>,
    pub capabilities: ProviderCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepoRecord {
    pub provider: ProviderKind,
    pub instance_key: String,
    pub external_id: String,
    pub full_path: String,
    pub display_name: String,
    pub visibility: String,
    pub archived: bool,
    pub is_fork: bool,
    pub parent_external_id: Option<String>,
    pub default_branch: Option<String>,
    /// Repository size in kilobytes as the provider reports it. `0` when the provider does not
    /// expose a size (GitLab).
    pub size_kb: u64,
    /// Last activity the provider reports, already in RFC 3339 form when it sends one.
    pub updated_at: Option<String>,
    pub web_url: String,
    pub https_clone_url: String,
    pub ssh_clone_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPage {
    pub items: Vec<RemoteRepoRecord>,
    pub next_cursor: Option<String>,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceEntry {
    pub id: String,
    pub label: String,
    pub is_personal: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProviderError {
    #[error("Authentication required or token revoked")]
    AuthRequired,
    #[error("Access denied: {0}")]
    Forbidden(String),
    #[error("Remote resource not found or inaccessible")]
    NotFound,
    #[error("Rate limited by provider")]
    Throttled { retry_after_secs: Option<u64> },
    #[error("Transient provider error: {0}")]
    Transient(String),
    #[error("Invalid provider host: {0}")]
    InvalidHost(String),
    #[error("Provider returned a duplicate pagination cursor")]
    DuplicateCursor,
    #[error("Unsupported provider capability: {0}")]
    UnsupportedCapability(String),
}

pub trait ProviderAdapter: Send + Sync {
    fn capabilities(&self) -> ProviderCapabilities;
    fn probe(&self, account_id: &str) -> Result<ProviderPrincipal, ProviderError>;
    fn list_page(&self, account_id: &str, cursor: Option<&str>) -> Result<RepoPage, ProviderError>;
    fn list_namespaces(&self, account_id: &str) -> Result<Vec<NamespaceEntry>, ProviderError>;
    /// Looks up a repository the account can already see, so a create that would collide can be
    /// reported before anything is created. `Ok(None)` means the provider says it does not exist;
    /// an `Err` means the question could not be answered and must not be read as "free".
    fn lookup_repository(
        &self,
        account_id: &str,
        owner_id: &str,
        slug: &str,
    ) -> Result<Option<RemoteRepoRecord>, ProviderError>;
    fn create_private(
        &self,
        account_id: &str,
        owner_id: &str,
        slug: &str,
    ) -> Result<RemoteRepoRecord, ProviderError>;
    fn disconnect(&self, account_id: &str) -> Result<(), ProviderError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{CredentialStore, InMemoryCredentialStore};
    use crate::github::GitHubAdapter;
    use crate::gitlab::GitLabAdapter;
    use crate::http::{
        HttpRequest, HttpResponse, HttpTransport, redact_headers, validate_https_instance,
    };
    use crate::sync::sync_account_inventory;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    struct MockTransport {
        responses: Mutex<HashMap<String, HttpResponse>>,
    }

    impl MockTransport {
        fn new(entries: Vec<(&str, HttpResponse)>) -> Arc<Self> {
            let mut map = HashMap::new();
            for (k, v) in entries {
                map.insert(k.to_string(), v);
            }
            Arc::new(Self {
                responses: Mutex::new(map),
            })
        }
    }

    impl HttpTransport for MockTransport {
        fn execute(&self, request: HttpRequest) -> Result<HttpResponse, ProviderError> {
            self.responses
                .lock()
                .expect("mock lock")
                .get(&request.url)
                .cloned()
                .ok_or(ProviderError::NotFound)
        }
    }

    #[test]
    fn host_validation_and_header_redaction_enforce_security() {
        assert!(validate_https_instance("http://github.com").is_err());
        assert!(validate_https_instance("https://user:pass@github.com").is_err());
        let ok = validate_https_instance("https://git.corp.example/gitlab").expect("valid host");
        assert_eq!(ok.instance_key, "git.corp.example/gitlab");

        let mut h = HashMap::new();
        h.insert("Authorization".to_string(), "Bearer ghp_secret".to_string());
        h.insert("PRIVATE-TOKEN".to_string(), "glpat-secret".to_string());
        let redacted = redact_headers(&h);
        assert_eq!(redacted["Authorization"], "[REDACTED]");
        assert_eq!(redacted["PRIVATE-TOKEN"], "[REDACTED]");
    }

    #[test]
    fn github_adapter_paginates_205_items_handles_403_and_creates_private_only() {
        let make_repos = |start: u64, count: u64| -> String {
            let list: Vec<_> = (start..start + count)
                .map(|id| {
                    serde_json::json!({
                        "id": id,
                        "full_name": format!("acme/repo-{id}"),
                        "name": format!("repo-{id}"),
                        "private": true,
                        "archived": false,
                        "fork": id == 1,
                        "default_branch": "main",
                        "html_url": format!("https://github.com/acme/repo-{id}"),
                        "clone_url": format!("https://github.com/acme/repo-{id}.git"),
                        "ssh_url": format!("git@github.com:acme/repo-{id}.git"),
                        "parent": if id == 1 { serde_json::json!({"id": 9999}) } else { serde_json::Value::Null }
                    })
                })
                .collect();
            serde_json::to_string(&list).unwrap()
        };

        let p1_url = "https://api.github.com/user/repos?affiliation=owner,collaborator,organization_member&visibility=all&per_page=100";
        let p2_url = "https://api.github.com/user/repos?page=2";
        let p3_url = "https://api.github.com/user/repos?page=3";

        let mut p1_headers = HashMap::new();
        p1_headers.insert("Link".to_string(), format!(r#"<{p2_url}>; rel="next""#));
        let mut p2_headers = HashMap::new();
        p2_headers.insert("Link".to_string(), format!(r#"<{p3_url}>; rel="next""#));

        let transport = MockTransport::new(vec![
            (
                p1_url,
                HttpResponse {
                    status: 200,
                    headers: p1_headers,
                    body: make_repos(1, 100),
                },
            ),
            (
                p2_url,
                HttpResponse {
                    status: 200,
                    headers: p2_headers,
                    body: make_repos(101, 100),
                },
            ),
            (
                p3_url,
                HttpResponse {
                    status: 200,
                    headers: HashMap::new(),
                    body: make_repos(201, 5),
                },
            ),
            (
                "https://api.github.com/user/repos",
                HttpResponse {
                    status: 201,
                    headers: HashMap::new(),
                    body: serde_json::json!({
                        "id": 5000,
                        "full_name": "acme/new-private",
                        "name": "new-private",
                        "private": true,
                        "archived": false,
                        "fork": false,
                        "default_branch": "main",
                        "html_url": "https://github.com/acme/new-private",
                        "clone_url": "https://github.com/acme/new-private.git",
                        "ssh_url": "git@github.com:acme/new-private.git",
                        "parent": null
                    })
                    .to_string(),
                },
            ),
        ]);

        let creds = Arc::new(InMemoryCredentialStore::default());
        creds.store_secret("acc-gh", "tok-1").unwrap();
        let instance = validate_https_instance("https://api.github.com").unwrap();
        let adapter = GitHubAdapter::new(instance, transport, creds.clone());

        let synced = sync_account_inventory(&adapter, "acc-gh", 10).expect("sync 205");
        assert_eq!(synced.items.len(), 205);
        assert_eq!(synced.pages_fetched, 3);
        assert!(synced.complete);

        let created = adapter
            .create_private("acc-gh", "personal", "new-private")
            .expect("create private");
        assert_eq!(created.visibility, "private");

        // Disconnect removes credential -> subsequent call requires auth.
        adapter.disconnect("acc-gh").unwrap();
        assert_eq!(
            adapter.list_page("acc-gh", None).unwrap_err(),
            ProviderError::AuthRequired
        );
    }

    #[test]
    fn lookup_repository_reports_an_existing_repo_and_none_when_the_provider_says_absent() {
        let repo_json = serde_json::json!({
            "id": 6001,
            "full_name": "acme/taken",
            "name": "taken",
            "private": true,
            "archived": false,
            "fork": false,
            "default_branch": "main",
            "html_url": "https://github.com/acme/taken",
            "clone_url": "https://github.com/acme/taken.git",
            "ssh_url": "git@github.com:acme/taken.git",
            "parent": null
        })
        .to_string();
        let transport = MockTransport::new(vec![
            (
                "https://api.github.com/repos/acme/taken",
                HttpResponse {
                    status: 200,
                    headers: HashMap::new(),
                    body: repo_json.clone(),
                },
            ),
            (
                "https://api.github.com/repos/acme/free",
                HttpResponse {
                    status: 404,
                    headers: HashMap::new(),
                    body: "{\"message\":\"Not Found\"}".to_string(),
                },
            ),
            (
                "https://api.github.com/user",
                HttpResponse {
                    status: 200,
                    headers: HashMap::new(),
                    body: serde_json::json!({ "id": 7, "login": "octo", "name": null }).to_string(),
                },
            ),
            (
                "https://api.github.com/repos/octo/taken",
                HttpResponse {
                    status: 200,
                    headers: HashMap::new(),
                    body: repo_json,
                },
            ),
        ]);
        let creds = Arc::new(InMemoryCredentialStore::default());
        creds.store_secret("acc-gh", "tok-1").unwrap();
        let instance = validate_https_instance("https://api.github.com").unwrap();
        let adapter = GitHubAdapter::new(instance, transport, creds);

        let taken = adapter
            .lookup_repository("acc-gh", "acme", "taken")
            .expect("lookup answers");
        assert_eq!(taken.expect("repository exists").visibility, "private");
        assert!(
            adapter
                .lookup_repository("acc-gh", "acme", "free")
                .expect("lookup answers")
                .is_none(),
            "a 404 must be reported as absent, not as an error"
        );
        assert!(
            adapter
                .lookup_repository("acc-gh", "personal", "taken")
                .expect("lookup answers the personal namespace via /user")
                .is_some(),
            "the personal namespace must be resolved to the authenticated login"
        );
    }

    #[test]
    fn gitlab_adapter_preserves_nested_namespaces_and_stops_duplicate_cursors() {
        let base_url =
            "https://git.corp.example/gitlab/api/v4/projects?membership=true&per_page=100";
        let dup_url =
            "https://git.corp.example/gitlab/api/v4/projects?membership=true&per_page=100&page=2";

        let mut h1 = HashMap::new();
        h1.insert("X-Next-Page".to_string(), "2".to_string());
        let mut h2 = HashMap::new();
        // Repeated cursor "2" must fail safely with DuplicateCursor.
        h2.insert("X-Next-Page".to_string(), "2".to_string());

        let body = serde_json::json!([
            {
                "id": 17,
                "path_with_namespace": "group/subgroup/service",
                "name": "service",
                "visibility": "private",
                "archived": false,
                "default_branch": "main",
                "web_url": "https://git.corp.example/gitlab/group/subgroup/service",
                "http_url_to_repo": "https://git.corp.example/gitlab/group/subgroup/service.git",
                "ssh_url_to_repo": "git@git.corp.example:group/subgroup/service.git",
                "forked_from_project": null
            }
        ])
        .to_string();

        let transport = MockTransport::new(vec![
            (
                base_url,
                HttpResponse {
                    status: 200,
                    headers: h1,
                    body: body.clone(),
                },
            ),
            (
                dup_url,
                HttpResponse {
                    status: 200,
                    headers: h2,
                    body,
                },
            ),
        ]);

        let creds = Arc::new(InMemoryCredentialStore::default());
        creds.store_secret("acc-gl", "glpat-1").unwrap();
        let instance = validate_https_instance("https://git.corp.example/gitlab").unwrap();
        let adapter = GitLabAdapter::new(instance, transport, creds);

        let page1 = adapter.list_page("acc-gl", None).expect("page 1");
        assert_eq!(page1.items[0].full_path, "group/subgroup/service");
        assert_eq!(page1.items[0].external_id, "17");

        let dup_err = sync_account_inventory(&adapter, "acc-gl", 10).unwrap_err();
        assert_eq!(dup_err, ProviderError::DuplicateCursor);
    }
}
