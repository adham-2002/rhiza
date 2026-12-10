use crate::auth::CredentialStore;
use crate::http::{
    HttpRequest, HttpTransport, ValidatedInstance, parse_next_link_header,
    validate_same_origin_link,
};
use crate::{
    NamespaceEntry, ProviderAdapter, ProviderCapabilities, ProviderError, ProviderPrincipal,
    RemoteRepoRecord, RepoPage,
};
use serde::Deserialize;
use spidergit_domain::ProviderKind;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
struct GhUser {
    id: u64,
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    id: u64,
    full_name: String,
    name: String,
    private: bool,
    archived: bool,
    fork: bool,
    default_branch: Option<String>,
    #[serde(default)]
    size: u64,
    updated_at: Option<String>,
    html_url: String,
    clone_url: String,
    ssh_url: String,
    parent: Option<GhParent>,
}

#[derive(Debug, Deserialize)]
struct GhParent {
    id: u64,
}

pub struct GitHubAdapter {
    instance: ValidatedInstance,
    transport: Arc<dyn HttpTransport>,
    creds: Arc<dyn CredentialStore>,
    api_version: String,
}

impl GitHubAdapter {
    pub fn new(
        instance: ValidatedInstance,
        transport: Arc<dyn HttpTransport>,
        creds: Arc<dyn CredentialStore>,
    ) -> Self {
        Self {
            instance,
            transport,
            creds,
            api_version: "2022-11-28".to_string(),
        }
    }

    fn auth_headers(&self, account_id: &str) -> Result<HashMap<String, String>, ProviderError> {
        let token = self
            .creds
            .load_secret(account_id)?
            .ok_or(ProviderError::AuthRequired)?;
        let mut h = HashMap::new();
        h.insert("Authorization".to_string(), format!("Bearer {token}"));
        h.insert(
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        );
        h.insert("X-GitHub-Api-Version".to_string(), self.api_version.clone());
        Ok(h)
    }

    fn map_error(status: u16, headers: &HashMap<String, String>, body: &str) -> ProviderError {
        match status {
            401 => ProviderError::AuthRequired,
            403 => {
                let remaining = headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("x-ratelimit-remaining"))
                    .map(|(_, v)| v.as_str());
                if remaining == Some("0") || body.to_ascii_lowercase().contains("rate limit") {
                    ProviderError::Throttled {
                        retry_after_secs: headers
                            .iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                            .and_then(|(_, v)| v.parse::<u64>().ok()),
                    }
                } else {
                    ProviderError::Forbidden(
                        "GitHub denied access (check token scope or SSO authorization)."
                            .to_string(),
                    )
                }
            }
            404 => ProviderError::NotFound,
            429 => ProviderError::Throttled {
                retry_after_secs: headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                    .and_then(|(_, v)| v.parse::<u64>().ok()),
            },
            500..=599 => ProviderError::Transient(format!("GitHub returned HTTP {status}.")),
            _ => ProviderError::Transient(format!("Unexpected GitHub HTTP status {status}.")),
        }
    }

    fn to_record(&self, repo: GhRepo) -> RemoteRepoRecord {
        RemoteRepoRecord {
            provider: ProviderKind::Github,
            instance_key: self.instance.instance_key.clone(),
            external_id: repo.id.to_string(),
            full_path: repo.full_name,
            display_name: repo.name,
            visibility: if repo.private {
                "private".to_string()
            } else {
                "public".to_string()
            },
            archived: repo.archived,
            is_fork: repo.fork,
            parent_external_id: repo.parent.map(|p| p.id.to_string()),
            default_branch: repo.default_branch,
            size_kb: repo.size,
            updated_at: repo.updated_at,
            web_url: repo.html_url,
            https_clone_url: repo.clone_url,
            ssh_clone_url: repo.ssh_url,
        }
    }
}

impl ProviderAdapter for GitHubAdapter {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            can_list: true,
            can_create_private: true,
            supports_nested_namespaces: false,
            limitations: vec!["Visibility depends on token scopes and org SSO.".to_string()],
        }
    }

    fn probe(&self, account_id: &str) -> Result<ProviderPrincipal, ProviderError> {
        let url = format!(
            "{}/user",
            self.instance.base_url.as_str().trim_end_matches('/')
        );
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url,
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers, &resp.body));
        }
        let user: GhUser = serde_json::from_str(&resp.body)
            .map_err(|_| ProviderError::Transient("Invalid GitHub /user payload.".to_string()))?;
        Ok(ProviderPrincipal {
            principal_id: user.id.to_string(),
            display_name: user.name.unwrap_or_else(|| user.login.clone()),
            login: user.login,
            avatar_url: user.avatar_url,
            capabilities: self.capabilities(),
        })
    }

    fn list_page(&self, account_id: &str, cursor: Option<&str>) -> Result<RepoPage, ProviderError> {
        let url = match cursor {
            Some(next) => validate_same_origin_link(&self.instance, next)?.to_string(),
            None => format!(
                "{}/user/repos?affiliation=owner,collaborator,organization_member&visibility=all&per_page=100",
                self.instance.base_url.as_str().trim_end_matches('/')
            ),
        };
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url,
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers, &resp.body));
        }
        let repos: Vec<GhRepo> = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitHub /user/repos payload.".to_string())
        })?;
        let next_cursor = resp.header("link").and_then(parse_next_link_header);
        Ok(RepoPage {
            items: repos.into_iter().map(|r| self.to_record(r)).collect(),
            next_cursor,
            complete: true,
        })
    }

    fn list_namespaces(&self, account_id: &str) -> Result<Vec<NamespaceEntry>, ProviderError> {
        let principal = self.probe(account_id)?;
        Ok(vec![NamespaceEntry {
            id: "personal".to_string(),
            label: principal.display_name,
            is_personal: true,
        }])
    }

    fn lookup_repository(
        &self,
        account_id: &str,
        owner_id: &str,
        slug: &str,
    ) -> Result<Option<RemoteRepoRecord>, ProviderError> {
        let base = self.instance.base_url.as_str().trim_end_matches('/');
        // `personal` is this adapter's stand-in for "the authenticated user's own namespace", so
        // the login has to be resolved before the repository can be named.
        let owner = if owner_id == "personal" {
            let resp = self.transport.execute(HttpRequest {
                method: "GET",
                url: format!("{base}/user"),
                headers: self.auth_headers(account_id)?,
                body: None,
            })?;
            if resp.status != 200 {
                return Err(Self::map_error(resp.status, &resp.headers, &resp.body));
            }
            let user: GhUser = serde_json::from_str(&resp.body).map_err(|_| {
                ProviderError::Transient("Invalid GitHub /user payload.".to_string())
            })?;
            user.login
        } else {
            owner_id.to_string()
        };
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url: format!("{base}/repos/{owner}/{slug}"),
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status == 404 {
            return Ok(None);
        }
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers, &resp.body));
        }
        let repo: GhRepo = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitHub repository lookup response.".to_string())
        })?;
        Ok(Some(self.to_record(repo)))
    }

    fn create_private(
        &self,
        account_id: &str,
        owner_id: &str,
        slug: &str,
    ) -> Result<RemoteRepoRecord, ProviderError> {
        let base = self.instance.base_url.as_str().trim_end_matches('/');
        let url = if owner_id == "personal" {
            format!("{base}/user/repos")
        } else {
            format!("{base}/orgs/{owner_id}/repos")
        };
        let payload = serde_json::json!({
            "name": slug,
            "private": true,
            "auto_init": false
        });
        let resp = self.transport.execute(HttpRequest {
            method: "POST",
            url,
            headers: self.auth_headers(account_id)?,
            body: Some(payload.to_string()),
        })?;
        if resp.status != 201 {
            return Err(Self::map_error(resp.status, &resp.headers, &resp.body));
        }
        let repo: GhRepo = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitHub create repo response.".to_string())
        })?;
        if !repo.private {
            return Err(ProviderError::Forbidden(
                "Server did not confirm private visibility; aborting.".to_string(),
            ));
        }
        Ok(self.to_record(repo))
    }

    fn disconnect(&self, account_id: &str) -> Result<(), ProviderError> {
        self.creds.delete_secret(account_id)
    }
}

/// Reads public repository data for a GitHub user with no token at all.
///
/// This backs the "use a public username instead" path: the user names an account and sees its
/// public repositories. It never sends credentials, so it cannot see anything private, and it
/// drops any entry the API marks private rather than trusting the query to have filtered it.
pub struct GithubPublicClient {
    instance: ValidatedInstance,
    transport: Arc<dyn HttpTransport>,
}

impl GithubPublicClient {
    pub fn new(instance: ValidatedInstance, transport: Arc<dyn HttpTransport>) -> Self {
        Self {
            instance,
            transport,
        }
    }

    pub fn instance_key(&self) -> &str {
        self.instance.instance_key.as_str()
    }

    /// GitHub logins are alphanumeric with single hyphens. Rejecting anything else here keeps a
    /// typed name out of the request path instead of relying on URL encoding.
    pub fn validate_login(login: &str) -> Result<&str, ProviderError> {
        let trimmed = login.trim();
        let valid = !trimmed.is_empty()
            && trimmed.len() <= 39
            && !trimmed.starts_with('-')
            && !trimmed.ends_with('-')
            && !trimmed.contains("--")
            && trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-');
        if valid {
            Ok(trimmed)
        } else {
            Err(ProviderError::Forbidden(
                "That is not a valid GitHub username.".to_string(),
            ))
        }
    }

    fn headers() -> HashMap<String, String> {
        let mut h = HashMap::new();
        h.insert(
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        );
        h.insert("X-GitHub-Api-Version".to_string(), "2022-11-28".to_string());
        h
    }

    fn to_record(&self, repo: GhRepo) -> RemoteRepoRecord {
        RemoteRepoRecord {
            provider: ProviderKind::Github,
            instance_key: self.instance.instance_key.clone(),
            external_id: repo.id.to_string(),
            full_path: repo.full_name,
            display_name: repo.name,
            visibility: if repo.private {
                "private".to_string()
            } else {
                "public".to_string()
            },
            archived: repo.archived,
            is_fork: repo.fork,
            parent_external_id: repo.parent.map(|p| p.id.to_string()),
            default_branch: repo.default_branch,
            size_kb: repo.size,
            updated_at: repo.updated_at,
            web_url: repo.html_url,
            https_clone_url: repo.clone_url,
            ssh_clone_url: repo.ssh_url,
        }
    }

    pub fn probe(&self, login: &str) -> Result<ProviderPrincipal, ProviderError> {
        let login = Self::validate_login(login)?;
        let base = self.instance.base_url.as_str().trim_end_matches('/');
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url: format!("{base}/users/{login}"),
            headers: Self::headers(),
            body: None,
        })?;
        if resp.status != 200 {
            return Err(GitHubAdapter::map_error(
                resp.status,
                &resp.headers,
                &resp.body,
            ));
        }
        let user: GhUser = serde_json::from_str(&resp.body)
            .map_err(|_| ProviderError::Transient("Invalid GitHub /users payload.".to_string()))?;
        Ok(ProviderPrincipal {
            principal_id: user.id.to_string(),
            display_name: user.name.unwrap_or_else(|| user.login.clone()),
            login: user.login,
            avatar_url: user.avatar_url,
            capabilities: ProviderCapabilities {
                can_list: true,
                can_create_private: false,
                supports_nested_namespaces: false,
                limitations: vec![
                    "Public repositories only: no token is connected for this account.".to_string(),
                ],
            },
        })
    }

    pub fn list_page(&self, login: &str, cursor: Option<&str>) -> Result<RepoPage, ProviderError> {
        let login = Self::validate_login(login)?;
        let base = self.instance.base_url.as_str().trim_end_matches('/');
        let url = match cursor {
            Some(next) => validate_same_origin_link(&self.instance, next)?.to_string(),
            None => format!("{base}/users/{login}/repos?type=owner&sort=updated&per_page=100"),
        };
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url,
            headers: Self::headers(),
            body: None,
        })?;
        if resp.status != 200 {
            return Err(GitHubAdapter::map_error(
                resp.status,
                &resp.headers,
                &resp.body,
            ));
        }
        let repos: Vec<GhRepo> = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitHub repository list payload.".to_string())
        })?;
        let next_cursor = resp.header("link").and_then(parse_next_link_header);
        let items: Vec<RemoteRepoRecord> = repos
            .into_iter()
            .filter(|repo| !repo.private)
            .map(|repo| self.to_record(repo))
            .collect();
        Ok(RepoPage {
            complete: next_cursor.is_none(),
            items,
            next_cursor,
        })
    }
}
