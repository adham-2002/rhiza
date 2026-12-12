use base64::Engine;
use spidergit_application::github_public::{self, GithubPublicAccount, GithubPublicRepoPage};
use spidergit_domain::{IpcError, IpcErrorCode};

async fn run_blocking<T, F>(label: &'static str, work: F) -> Result<T, IpcError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, IpcError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| {
            IpcError::new(
                IpcErrorCode::Internal,
                format!("{label} stopped unexpectedly: {err}"),
                false,
            )
        })?
}

/// Resolves a GitHub username with no token. Public repositories only, by construction.
#[tauri::command]
pub async fn probe_github_public(username: String) -> Result<GithubPublicAccount, IpcError> {
    run_blocking("GitHub lookup", move || {
        github_public::public_account(&username)
    })
    .await
}

#[tauri::command]
pub async fn list_github_public_repos(
    username: String,
    cursor: Option<String>,
) -> Result<GithubPublicRepoPage, IpcError> {
    run_blocking("GitHub repository list", move || {
        github_public::public_repos(&username, cursor.as_deref())
    })
    .await
}

/// The account's avatar as a data URL the webview can paint under the app's CSP. `None` means the
/// account has no avatar and the UI should fall back to initials.
#[tauri::command]
pub async fn get_github_public_avatar(username: String) -> Result<Option<String>, IpcError> {
    run_blocking("GitHub avatar fetch", move || {
        let account = github_public::public_account(&username)?;
        let Some(url) = account.avatar_url else {
            return Ok(None);
        };
        let image = github_public::fetch_avatar(&url)?;
        let encoded = base64::engine::general_purpose::STANDARD.encode(image.bytes);
        Ok(Some(format!("data:{};base64,{}", image.mime, encoded)))
    })
    .await
}
