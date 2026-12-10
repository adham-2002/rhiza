use base64::Engine;
use spidergit_application::github_public::{self, GithubPublicAccount, GithubPublicRepoPage};
use spidergit_domain::IpcError;

/// Resolves a GitHub username with no token. Public repositories only, by construction.
#[tauri::command]
pub fn probe_github_public(username: String) -> Result<GithubPublicAccount, IpcError> {
    github_public::public_account(&username)
}

#[tauri::command]
pub fn list_github_public_repos(
    username: String,
    cursor: Option<String>,
) -> Result<GithubPublicRepoPage, IpcError> {
    github_public::public_repos(&username, cursor.as_deref())
}

/// The account's avatar as a data URL the webview can paint under the app's CSP. `None` means the
/// account has no avatar and the UI should fall back to initials.
#[tauri::command]
pub fn get_github_public_avatar(username: String) -> Result<Option<String>, IpcError> {
    let account = github_public::public_account(&username)?;
    let Some(url) = account.avatar_url else {
        return Ok(None);
    };
    let image = github_public::fetch_avatar(&url)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(image.bytes);
    Ok(Some(format!("data:{};base64,{}", image.mime, encoded)))
}
