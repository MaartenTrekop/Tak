//! Azure DevOps for the clone dialog and the Pull requests page: the organization and
//! personal access token of an account, the Git repositories they give access to, and the
//! pull requests the owner of the token created.
//!
//! Both live together in the system's secret store, next to the GitHub tokens. The UI
//! sends a new token once to be stored and never gets it back; it only learns the
//! organization.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tak::accounts::{clone_as_with_env, Provider};
use tak::azure::{self, ApiError, AzureRepo, Client, Directory, PrRole, PrState, PullRequest};

use crate::clone::{clone_parent, CloneDto};
use crate::pipelines::{store_error, SERVICE};

use super::{notice, open, store, CmdResult, Notice};

impl From<ApiError> for Notice {
    fn from(e: ApiError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

/// What is kept in the secret store for one account.
#[derive(Serialize, Deserialize)]
pub struct Secret {
    pub organization: String,
    pub token: String,
}

fn entry(account: &str) -> CmdResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("azure:{account}")).map_err(store_error)
}

/// The organization and token of an account, if it has them.
pub fn read_secret(account: &str) -> CmdResult<Option<Secret>> {
    match entry(account)?.get_password() {
        Ok(text) => Ok(serde_json::from_str(&text).ok()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(store_error(e)),
    }
}

fn client(account: &str) -> CmdResult<(Client, Secret)> {
    let secret = read_secret(account)?.ok_or_else(|| {
        notice(
            "az_no_token",
            "add an Azure DevOps organization and token for this account first",
        )
    })?;
    Ok((Client::new(&secret.organization, &secret.token), secret))
}

/// How long the projects and the user behind a token are remembered. They hardly ever
/// change, and otherwise every refresh of the pull requests asks for them again.
const DIRECTORY_AGE: Duration = Duration::from_secs(15 * 60);

struct Known {
    organization: String,
    at: Instant,
    directory: Arc<Directory>,
}

static DIRECTORIES: Mutex<Option<HashMap<String, Known>>> = Mutex::new(None);

fn forget_directory(account: &str) {
    let mut known = DIRECTORIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(map) = known.as_mut() {
        map.remove(account);
    }
}

/// The projects and user for an account, from memory unless they are old or `fresh` is set.
fn directory(
    account: &str,
    client: &Client,
    organization: &str,
    fresh: bool,
) -> CmdResult<Arc<Directory>> {
    if !fresh {
        let known = DIRECTORIES.lock().unwrap_or_else(|e| e.into_inner());
        let hit = known.as_ref().and_then(|map| map.get(account));
        if let Some(k) = hit {
            if k.organization == organization && k.at.elapsed() < DIRECTORY_AGE {
                return Ok(k.directory.clone());
            }
        }
    }
    // Without the lock, because this waits for the network.
    let directory = Arc::new(client.directory()?);
    DIRECTORIES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(
            account.to_string(),
            Known {
                organization: organization.to_string(),
                at: Instant::now(),
                directory: directory.clone(),
            },
        );
    Ok(directory)
}

fn azure_account(account: &str) -> CmdResult<tak::accounts::Account> {
    let profile = store()?.get(account)?;
    if profile.provider != Provider::AzureDevOps {
        return Err(notice(
            "az_not_azure",
            "this account is not an Azure DevOps account",
        ));
    }
    Ok(profile)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoDto {
    /// The organization, or nothing if the account has no token yet.
    organization: Option<String>,
}

/// Whether an account has an organization and token. Makes no request.
#[tauri::command(async)]
pub fn azure_info(account: String) -> CmdResult<InfoDto> {
    Ok(InfoDto {
        organization: read_secret(&account)?.map(|s| s.organization),
    })
}

/// Checks the organization and token with Azure DevOps and stores them.
/// Returns the organization as stored and the number of repositories.
#[tauri::command(async)]
pub fn azure_connect(
    account: String,
    organization: String,
    token: String,
) -> CmdResult<(String, usize)> {
    azure_account(&account)?;
    let organization = azure::organization(&organization).ok_or_else(|| {
        notice(
            "az_organization",
            "this is not an Azure DevOps organization name",
        )
    })?;
    let token = token.trim();
    if !azure::plausible_token(token) {
        return Err(notice(
            "az_token_format",
            "this does not look like an Azure DevOps token",
        ));
    }
    let count = Client::new(&organization, token).repos()?.len();
    let secret = Secret {
        organization: organization.clone(),
        token: token.to_string(),
    };
    let text = serde_json::to_string(&secret).map_err(|e| notice("az_parse", &e.to_string()))?;
    entry(&account)?.set_password(&text).map_err(store_error)?;
    forget_directory(&account);
    Ok((organization, count))
}

/// Removes the organization and token of an account from the secret store.
#[tauri::command(async)]
pub fn azure_disconnect(account: String) -> CmdResult<()> {
    forget_directory(&account);
    match entry(&account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(store_error(e)),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoDto {
    id: String,
    full_name: String,
    name: String,
    project: String,
    default_branch: String,
    size: u64,
}

impl From<AzureRepo> for RepoDto {
    fn from(r: AzureRepo) -> Self {
        RepoDto {
            full_name: r.full_name(),
            id: r.id,
            name: r.name,
            project: r.project,
            default_branch: r.default_branch,
            size: r.size,
        }
    }
}

/// The Git repositories of the account's organization.
#[tauri::command(async)]
pub fn azure_repos(account: String) -> CmdResult<Vec<RepoDto>> {
    azure_account(&account)?;
    let (client, _) = client(&account)?;
    Ok(client.repos()?.into_iter().map(RepoDto::from).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewerDto {
    name: String,
    /// `approved`, `suggestions`, `none`, `waiting` or `rejected`.
    vote: &'static str,
    required: bool,
    group: bool,
}

#[derive(Serialize)]
pub struct PullListDto {
    pulls: Vec<PullDto>,
    /// Projects that did not answer; the list is without their pull requests.
    skipped: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullDto {
    id: u64,
    title: String,
    description: String,
    project: String,
    repository: String,
    source_branch: String,
    target_branch: String,
    status: String,
    draft: bool,
    merge_status: String,
    created: String,
    closed: Option<String>,
    reviewers: Vec<ReviewerDto>,
    /// The own vote, if the user is a reviewer.
    my_vote: Option<&'static str>,
    url: String,
    /// The remote of the open repository that points at this pull request's repository,
    /// so the UI can offer to check out its branch. `None` if the open repository is another one.
    local_remote: Option<String>,
}

impl PullDto {
    fn new(pr: PullRequest, remotes: &[(String, (String, String, String))]) -> PullDto {
        let keys = [
            azure::repo_key(&pr.remote_url),
            azure::repo_key(&pr.ssh_url),
        ];
        let local_remote = remotes
            .iter()
            .find(|(_, key)| keys.iter().flatten().any(|k| k == key))
            .map(|(name, _)| name.clone());
        PullDto {
            id: pr.id,
            title: pr.title,
            description: pr.description,
            project: pr.project,
            repository: pr.repository,
            source_branch: pr.source_branch,
            target_branch: pr.target_branch,
            status: pr.status,
            draft: pr.draft,
            merge_status: pr.merge_status,
            created: pr.created,
            closed: pr.closed,
            reviewers: pr
                .reviewers
                .into_iter()
                .map(|r| ReviewerDto {
                    name: r.name,
                    vote: r.vote.code(),
                    required: r.required,
                    group: r.group,
                })
                .collect(),
            my_vote: pr.my_vote.map(|v| v.code()),
            url: pr.web_url,
            local_remote,
        }
    }
}

/// The pull requests the owner of the account's token created (`role` "mine") or has to
/// review ("review"), in every project of the organization. `fresh`: also ask again which
/// projects there are. `state`: `active`, `completed`, `abandoned` or `all`. `path`: the open
/// repository, to mark the pull requests whose branch can be checked out there.
#[tauri::command(async)]
pub fn azure_pull_requests(
    account: String,
    role: String,
    state: String,
    fresh: bool,
    path: Option<String>,
) -> CmdResult<PullListDto> {
    azure_account(&account)?;
    let state =
        PrState::parse(&state).ok_or_else(|| notice("az_state", "unknown kind of pull request"))?;
    let role =
        PrRole::parse(&role).ok_or_else(|| notice("az_state", "unknown kind of pull request"))?;
    let (client, secret) = client(&account)?;
    // The remotes of the open repository; a repository that cannot be read just offers no checkout.
    let remotes: Vec<(String, (String, String, String))> = path
        .and_then(|p| open(&p).ok())
        .and_then(|repo| repo.remote_urls().ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, url)| azure::repo_key(&url).map(|key| (name, key)))
        .collect();
    let known = directory(&account, &client, &secret.organization, fresh)?;
    let list = client.pulls(&known, role, state)?;
    Ok(PullListDto {
        pulls: list
            .pulls
            .into_iter()
            .map(|pr| PullDto::new(pr, &remotes))
            .collect(),
        skipped: list.skipped,
    })
}

/// Opens a pull request in the default browser. Only pages on Azure DevOps.
#[tauri::command]
pub fn open_azure(app: tauri::AppHandle, url: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    if !azure_link(&url) {
        return Err(notice("az_bad_link", "this is not a link to Azure DevOps"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| notice("open_failed", &e.to_string()))
}

/// `https://dev.azure.com/…` or `https://org.visualstudio.com/…`, without spaces or control characters.
fn azure_link(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host_ok = host == "dev.azure.com"
        || host.strip_suffix(".visualstudio.com").is_some_and(|org| {
            !org.is_empty() && org.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    host_ok && rest.contains('/') && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Clones a repository of the organization into `parent/name` and links it to the account.
/// Over SSH if the account has a key; otherwise over HTTPS with the stored token,
/// which git only gets for this one clone.
#[tauri::command(async)]
pub fn azure_clone(
    app: tauri::AppHandle,
    account: String,
    id: String,
    parent: String,
    name: String,
) -> CmdResult<CloneDto> {
    crate::progress::with_progress(&app, || {
        let profile = azure_account(&account)?;
        let parent = clone_parent(&parent)?;
        let (client, secret) = client(&account)?;
        // Look the repository up again, so the address comes from Azure DevOps, not from the UI.
        let repo = client
            .repos()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or(ApiError::NotFound)?;
        let ssh = profile.ssh_key.is_some();
        let url = repo
            .clone_url(ssh)
            .ok_or_else(|| notice("clone_url", "only https and ssh addresses can be cloned"))?;
        let env = if ssh {
            Vec::new()
        } else {
            azure::git_auth_env(&secret.token)
        };
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Ok(CloneDto::from(clone_as_with_env(
            &profile, &url, &parent, &name, &env,
        )?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saving, reading and deleting in the real secret store. Runs on Windows
    /// (Credential Manager); on Linux in CI there is no Secret Service.
    #[test]
    #[cfg(windows)]
    fn secret_in_the_secret_store() {
        let account = format!("tak-azure-test-{}", std::process::id());
        assert!(matches!(read_secret(&account), Ok(None)));
        let text = r#"{"organization":"contoso","token":"pat123"}"#;
        entry(&account).ok().unwrap().set_password(text).unwrap();
        let secret = read_secret(&account).ok().unwrap().unwrap();
        assert_eq!(
            (secret.organization.as_str(), secret.token.as_str()),
            ("contoso", "pat123")
        );
        azure_disconnect(account.clone()).ok().unwrap();
        assert!(matches!(read_secret(&account), Ok(None)));
    }

    #[test]
    fn only_azure_links_open() {
        assert!(azure_link(
            "https://dev.azure.com/contoso/Shop/_git/api/pullrequest/7"
        ));
        assert!(azure_link(
            "https://contoso.visualstudio.com/Shop/_git/api/pullrequest/7"
        ));
        for url in [
            "http://dev.azure.com/contoso",
            "https://dev.azure.com.evil.example/x",
            "https://evil.example/dev.azure.com/x",
            "https://dev.azure.com",
            "https://x.visualstudio.com.evil/x",
            "https://dev.azure.com/a b",
            "file:///etc/passwd",
        ] {
            assert!(!azure_link(url), "{url}");
        }
    }

    #[test]
    fn errors_have_codes_for_the_ui() {
        let n = Notice::from(ApiError::Unauthorized);
        assert_eq!(n.code, "az_unauthorized");
        assert!(!n.message.is_empty());
    }
}
