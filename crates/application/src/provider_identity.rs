//! Who a connected provider account actually is.
//!
//! The account row shows the handle, the display name and the avatar, so two accounts that share a
//! display name are still distinguishable. Everything here runs against the provider's own `/user`
//! endpoint with the stored token; the token is never logged, returned or written anywhere.

use crate::dashboard::provider_error_to_ipc;
use base64::Engine;
use spidergit_domain::{IpcError, IpcErrorCode, ProviderAccountIdentity, ProviderKind};
use spidergit_providers::ProviderAdapter;
use spidergit_providers::ProviderPrincipal;
use spidergit_providers::auth::{CredentialStore, InMemoryCredentialStore};
use spidergit_providers::github::GitHubAdapter;
use spidergit_providers::gitlab::GitLabAdapter;
use spidergit_providers::http::{HttpTransport, validate_https_instance};
use spidergit_providers::transport::ReqwestTransport;
use std::sync::Arc;

/// Accounts store their endpoint as a bare host (`api.github.com`), so the probe URL is rebuilt
/// from it rather than trusting a stored scheme.
pub fn instance_url(instance_key: &str) -> String {
    let trimmed = instance_key.trim().trim_end_matches('/');
    if trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

/// The identity of the account the token belongs to.
pub fn account_identity(
    kind: ProviderKind,
    instance_key: &str,
    token: &str,
) -> Result<ProviderAccountIdentity, IpcError> {
    let principal = probe(kind, &instance_url(instance_key), token)?;
    Ok(identity_from_principal(&principal, avatar_data_url))
}

/// Builds the row's identity from what the provider returned. Split out so the shape can be tested
/// without a network call.
pub fn identity_from_principal(
    principal: &ProviderPrincipal,
    avatar: impl FnOnce(&str) -> Option<String>,
) -> ProviderAccountIdentity {
    ProviderAccountIdentity {
        login: principal.login.clone(),
        display_name: principal.display_name.clone(),
        // A missing avatar is not a failure: the row falls back to initials.
        avatar_data_url: principal.avatar_url.as_deref().and_then(avatar),
    }
}

/// The avatar bytes as a data URL. The webview's CSP allows `self` and `data:` images only, so a
/// remote URL would render as a broken image.
pub fn avatar_data_url(url: &str) -> Option<String> {
    let image = crate::github_public::fetch_avatar(url).ok()?;
    Some(format!(
        "data:{};base64,{}",
        image.mime,
        base64::engine::general_purpose::STANDARD.encode(image.bytes)
    ))
}

/// Lists up to 5 pages of repositories visible to a connected account's token.
pub fn list_account_repositories(
    kind: ProviderKind,
    instance_key: &str,
    token: &str,
) -> Result<Vec<spidergit_providers::RemoteRepoRecord>, IpcError> {
    if matches!(kind, ProviderKind::Other) {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Unsupported provider type.",
            false,
        ));
    }
    let base_url = instance_url(instance_key);
    let instance = validate_https_instance(&base_url).map_err(|e| provider_error_to_ipc(&e))?;
    let transport: Arc<dyn HttpTransport> =
        Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
    let creds: Arc<dyn CredentialStore> = Arc::new(InMemoryCredentialStore::default());
    const LIST_ACCOUNT: &str = "list";
    creds
        .store_secret(LIST_ACCOUNT, token)
        .map_err(|e| provider_error_to_ipc(&e))?;

    let mut all = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..5 {
        let page = match kind {
            ProviderKind::Github => {
                GitHubAdapter::new(instance.clone(), Arc::clone(&transport), Arc::clone(&creds))
                    .list_page(LIST_ACCOUNT, cursor.as_deref())
            }
            ProviderKind::Gitlab => {
                GitLabAdapter::new(instance.clone(), Arc::clone(&transport), Arc::clone(&creds))
                    .list_page(LIST_ACCOUNT, cursor.as_deref())
            }
            ProviderKind::Other => unreachable!("rejected above"),
        }
        .map_err(|e| provider_error_to_ipc(&e))?;
        all.extend(page.items);
        match page.next_cursor {
            Some(next) if cursor.as_deref() != Some(next.as_str()) => cursor = Some(next),
            _ => break,
        }
    }
    Ok(all)
}

fn probe(kind: ProviderKind, base_url: &str, token: &str) -> Result<ProviderPrincipal, IpcError> {
    if matches!(kind, ProviderKind::Other) {
        return Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Unsupported provider type.",
            false,
        ));
    }
    let instance = validate_https_instance(base_url).map_err(|e| provider_error_to_ipc(&e))?;
    let transport: Arc<dyn HttpTransport> =
        Arc::new(ReqwestTransport::new().map_err(|e| provider_error_to_ipc(&e))?);
    let creds: Arc<dyn CredentialStore> = Arc::new(InMemoryCredentialStore::default());
    const PROBE_ACCOUNT: &str = "probe";
    creds
        .store_secret(PROBE_ACCOUNT, token)
        .map_err(|e| provider_error_to_ipc(&e))?;
    match kind {
        ProviderKind::Github => GitHubAdapter::new(instance, transport, creds).probe(PROBE_ACCOUNT),
        ProviderKind::Gitlab => GitLabAdapter::new(instance, transport, creds).probe(PROBE_ACCOUNT),
        ProviderKind::Other => unreachable!("rejected above"),
    }
    .map_err(|e| provider_error_to_ipc(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_providers::ProviderCapabilities;

    fn principal(avatar: Option<&str>) -> ProviderPrincipal {
        ProviderPrincipal {
            principal_id: "42".to_string(),
            display_name: "Adham A. Elganzouary".to_string(),
            login: "adham-2002".to_string(),
            avatar_url: avatar.map(|value| value.to_string()),
            capabilities: ProviderCapabilities {
                can_list: true,
                can_create_private: false,
                supports_nested_namespaces: false,
                limitations: Vec::new(),
            },
        }
    }

    #[test]
    fn instance_url_accepts_a_bare_host_and_a_full_url() {
        assert_eq!(instance_url("api.github.com"), "https://api.github.com");
        assert_eq!(instance_url("https://gitlab.com/"), "https://gitlab.com");
        assert_eq!(
            instance_url(" https://api.github.com "),
            "https://api.github.com"
        );
    }

    #[test]
    fn identity_keeps_the_handle_and_the_avatar() {
        let identity =
            identity_from_principal(&principal(Some("https://avatars.example/u/42")), |url| {
                Some(format!("data:image/png;base64,{url}"))
            });
        assert_eq!(identity.login, "adham-2002");
        assert_eq!(identity.display_name, "Adham A. Elganzouary");
        assert_eq!(
            identity.avatar_data_url.as_deref(),
            Some("data:image/png;base64,https://avatars.example/u/42")
        );
    }

    #[test]
    fn a_failed_avatar_leaves_the_row_without_one() {
        let identity =
            identity_from_principal(&principal(Some("https://avatars.example/u/42")), |_| None);
        assert!(identity.avatar_data_url.is_none());
        assert_eq!(identity.login, "adham-2002");
    }

    #[test]
    fn no_avatar_url_never_calls_the_fetcher() {
        let identity = identity_from_principal(&principal(None), |_| panic!("should not fetch"));
        assert!(identity.avatar_data_url.is_none());
    }
}
