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
struct GlUser {
    id: u64,
    username: String,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GlProject {
    id: u64,
    path_with_namespace: String,
    name: String,
    visibility: Option<String>,
    archived: bool,
    default_branch: Option<String>,
    web_url: String,
    http_url_to_repo: String,
    ssh_url_to_repo: String,
    forked_from_project: Option<GlForkParent>,
}

#[derive(Debug, Deserialize)]
struct GlForkParent {
    id: u64,
}

pub struct GitLabAdapter {
    instance: ValidatedInstance,
    transport: Arc<dyn HttpTransport>,
    creds: Arc<dyn CredentialStore>,
}

impl GitLabAdapter {
    pub fn new(
        instance: ValidatedInstance,
        transport: Arc<dyn HttpTransport>,
        creds: Arc<dyn CredentialStore>,
    ) -> Self {
        Self {
            instance,
            transport,
            creds,
        }
    }

    fn api_base(&self) -> String {
        format!(
            "{}/api/v4",
            self.instance.base_url.as_str().trim_end_matches('/')
        )
    }

    fn auth_headers(&self, account_id: &str) -> Result<HashMap<String, String>, ProviderError> {
        let token = self
            .creds
            .load_secret(account_id)?
            .ok_or(ProviderError::AuthRequired)?;
        let mut h = HashMap::new();
        h.insert("PRIVATE-TOKEN".to_string(), token);
        Ok(h)
    }

    fn map_error(status: u16, headers: &HashMap<String, String>) -> ProviderError {
        match status {
            401 => ProviderError::AuthRequired,
            403 => ProviderError::Forbidden(
                "GitLab denied access (check membership or token scope).".to_string(),
            ),
            404 => ProviderError::NotFound,
            429 => ProviderError::Throttled {
                retry_after_secs: headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                    .and_then(|(_, v)| v.parse::<u64>().ok()),
            },
            500..=599 => ProviderError::Transient(format!("GitLab returned HTTP {status}.")),
            _ => ProviderError::Transient(format!("Unexpected GitLab HTTP status {status}.")),
        }
    }

    fn to_record(&self, project: GlProject) -> RemoteRepoRecord {
        RemoteRepoRecord {
            provider: ProviderKind::Gitlab,
            instance_key: self.instance.instance_key.clone(),
            external_id: project.id.to_string(),
            full_path: project.path_with_namespace,
            display_name: project.name,
            visibility: project.visibility.unwrap_or_else(|| "unknown".to_string()),
            archived: project.archived,
            is_fork: project.forked_from_project.is_some(),
            parent_external_id: project.forked_from_project.map(|p| p.id.to_string()),
            default_branch: project.default_branch,
            size_kb: 0,
            updated_at: None,
            web_url: project.web_url,
            https_clone_url: project.http_url_to_repo,
            ssh_clone_url: project.ssh_url_to_repo,
        }
    }
}

impl ProviderAdapter for GitLabAdapter {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            can_list: true,
            can_create_private: true,
            supports_nested_namespaces: true,
            limitations: vec![
                "Membership-scoped listing excludes non-member public projects.".to_string(),
            ],
        }
    }

    fn probe(&self, account_id: &str) -> Result<ProviderPrincipal, ProviderError> {
        let url = format!("{}/user", self.api_base());
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url,
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers));
        }
        let user: GlUser = serde_json::from_str(&resp.body)
            .map_err(|_| ProviderError::Transient("Invalid GitLab /user payload.".to_string()))?;
        Ok(ProviderPrincipal {
            principal_id: user.id.to_string(),
            display_name: user.name.unwrap_or_else(|| user.username.clone()),
            login: user.username,
            avatar_url: None,
            capabilities: self.capabilities(),
        })
    }

    fn list_page(&self, account_id: &str, cursor: Option<&str>) -> Result<RepoPage, ProviderError> {
        let url = match cursor {
            Some(next) if next.starts_with("https://") => {
                validate_same_origin_link(&self.instance, next)?.to_string()
            }
            Some(page_num) => format!(
                "{}/projects?membership=true&per_page=100&page={page_num}",
                self.api_base()
            ),
            None => format!("{}/projects?membership=true&per_page=100", self.api_base()),
        };
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url,
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers));
        }
        let projects: Vec<GlProject> = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitLab /projects payload.".to_string())
        })?;

        let next_cursor = resp
            .header("link")
            .and_then(parse_next_link_header)
            .or_else(|| {
                resp.header("x-next-page")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        Ok(RepoPage {
            items: projects.into_iter().map(|p| self.to_record(p)).collect(),
            next_cursor,
            complete: true,
        })
    }

    fn list_namespaces(&self, account_id: &str) -> Result<Vec<NamespaceEntry>, ProviderError> {
        let principal = self.probe(account_id)?;
        Ok(vec![NamespaceEntry {
            id: principal.principal_id,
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
        // GitLab resolves a project by its `namespace/path`; a numeric namespace id cannot be
        // turned back into that path without another call, so an id-shaped owner is reported as
        // "could not answer" by returning None only when the path form is available.
        if owner_id.parse::<u64>().is_ok() {
            return Ok(None);
        }
        let encoded = format!("{owner_id}/{slug}").replace('/', "%2F");
        let resp = self.transport.execute(HttpRequest {
            method: "GET",
            url: format!("{}/projects/{encoded}", self.api_base()),
            headers: self.auth_headers(account_id)?,
            body: None,
        })?;
        if resp.status == 404 {
            return Ok(None);
        }
        if resp.status != 200 {
            return Err(Self::map_error(resp.status, &resp.headers));
        }
        let project: GlProject = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitLab project lookup response.".to_string())
        })?;
        Ok(Some(self.to_record(project)))
    }

    fn create_private(
        &self,
        account_id: &str,
        owner_id: &str,
        slug: &str,
    ) -> Result<RemoteRepoRecord, ProviderError> {
        let url = format!("{}/projects", self.api_base());
        let mut payload = serde_json::json!({
            "name": slug,
            "path": slug,
            "visibility": "private",
            "initialize_with_readme": false
        });
        if let Ok(ns_id) = owner_id.parse::<u64>() {
            payload["namespace_id"] = serde_json::json!(ns_id);
        }
        let resp = self.transport.execute(HttpRequest {
            method: "POST",
            url,
            headers: self.auth_headers(account_id)?,
            body: Some(payload.to_string()),
        })?;
        if resp.status != 201 {
            return Err(Self::map_error(resp.status, &resp.headers));
        }
        let project: GlProject = serde_json::from_str(&resp.body).map_err(|_| {
            ProviderError::Transient("Invalid GitLab create project response.".to_string())
        })?;
        if project.visibility.as_deref() != Some("private") {
            return Err(ProviderError::Forbidden(
                "GitLab did not confirm private visibility; aborting.".to_string(),
            ));
        }
        Ok(self.to_record(project))
    }

    fn disconnect(&self, account_id: &str) -> Result<(), ProviderError> {
        self.creds.delete_secret(account_id)
    }
}
