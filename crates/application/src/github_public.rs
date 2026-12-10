//! The no-token GitHub path: look up a named account and read its public repositories.
//!
//! Nothing in this module sends credentials. It exists so someone can browse and clone public
//! repositories without handing the app a token at all, which is why every row it returns is
//! public, and why it never writes to the catalog.

use crate::dashboard::provider_error_to_ipc;
use serde::{Deserialize, Serialize};
use spidergit_domain::IpcError;
use spidergit_providers::github::GithubPublicClient;
use spidergit_providers::http::{HttpTransport, validate_https_instance};
use spidergit_providers::transport::ReqwestTransport;
use std::sync::Arc;

/// The GitHub API host this path always talks to. There is no instance field to get wrong.
const GITHUB_API: &str = "https://api.github.com";
/// An avatar is a small image; this cap keeps a broken or hostile host from filling memory.
pub const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;

/// The account a public lookup resolved to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GithubPublicAccount {
    pub login: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

/// One public repository, flattened for the table.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GithubPublicRepo {
    pub external_id: String,
    pub full_path: String,
    pub name: String,
    pub owner: String,
    pub visibility: String,
    pub size_kb: u64,
    pub updated_at: Option<String>,
    pub default_branch: Option<String>,
    pub web_url: String,
    pub https_clone_url: String,
}

/// One page of public repositories.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GithubPublicRepoPage {
    pub repos: Vec<GithubPublicRepo>,
    pub next_cursor: Option<String>,
    pub complete: bool,
}

/// An avatar's bytes plus the media type the UI should paint it with.
pub struct AvatarImage {
    pub mime: String,
    pub bytes: Vec<u8>,
}

fn client() -> Result<GithubPublicClient, IpcError> {
    let instance = validate_https_instance(GITHUB_API).map_err(|e| provider_error_to_ipc(&e))?;
    let transport: Arc<dyn HttpTransport> =
        Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
    Ok(GithubPublicClient::new(instance, transport))
}

fn row(record: spidergit_providers::RemoteRepoRecord) -> GithubPublicRepo {
    let owner = record
        .full_path
        .split('/')
        .next()
        .unwrap_or_default()
        .to_string();
    GithubPublicRepo {
        external_id: record.external_id,
        full_path: record.full_path,
        name: record.display_name,
        owner,
        visibility: record.visibility,
        size_kb: record.size_kb,
        updated_at: record.updated_at,
        default_branch: record.default_branch,
        web_url: record.web_url,
        https_clone_url: record.https_clone_url,
    }
}

/// Resolves a username to the account it names. Fails with `NotFound` when GitHub has no such
/// account, so the UI can say so instead of showing an empty list.
pub fn public_account(username: &str) -> Result<GithubPublicAccount, IpcError> {
    let principal = client()?
        .probe(username)
        .map_err(|e| provider_error_to_ipc(&e))?;
    Ok(GithubPublicAccount {
        login: principal.login,
        display_name: principal.display_name,
        avatar_url: principal.avatar_url,
    })
}

/// One page of the account's public repositories. A cursor is a GitHub `Link` header value and is
/// re-checked for same-origin before it is followed.
pub fn public_repos(
    username: &str,
    cursor: Option<&str>,
) -> Result<GithubPublicRepoPage, IpcError> {
    let page = client()?
        .list_page(username, cursor)
        .map_err(|e| provider_error_to_ipc(&e))?;
    Ok(GithubPublicRepoPage {
        repos: page.items.into_iter().map(row).collect(),
        next_cursor: page.next_cursor,
        complete: page.complete,
    })
}

/// Fetches an avatar so the webview can paint it: the app's CSP allows `self` and `data:` images
/// only, so a remote URL would be blocked and the section would show a broken image.
pub fn fetch_avatar(url: &str) -> Result<AvatarImage, IpcError> {
    let (mime, bytes) = spidergit_providers::transport::fetch_public_image(url, MAX_AVATAR_BYTES)
        .map_err(|e| provider_error_to_ipc(&e))?;
    Ok(AvatarImage { mime, bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_splits_the_owner_off_the_full_path() {
        let record = spidergit_providers::RemoteRepoRecord {
            provider: spidergit_domain::ProviderKind::Github,
            instance_key: "api.github.com".to_string(),
            external_id: "7".to_string(),
            full_path: "adham-2002/SpiderGit".to_string(),
            display_name: "SpiderGit".to_string(),
            visibility: "public".to_string(),
            archived: false,
            is_fork: false,
            parent_external_id: None,
            default_branch: Some("main".to_string()),
            size_kb: 512,
            updated_at: Some("2026-12-01T10:00:00Z".to_string()),
            web_url: "https://github.com/adham-2002/SpiderGit".to_string(),
            https_clone_url: "https://github.com/adham-2002/SpiderGit.git".to_string(),
            ssh_clone_url: "git@github.com:adham-2002/SpiderGit.git".to_string(),
        };
        let row = row(record);
        assert_eq!(row.owner, "adham-2002");
        assert_eq!(row.name, "SpiderGit");
        assert_eq!(row.size_kb, 512);
        assert_eq!(row.default_branch.as_deref(), Some("main"));
    }
}
