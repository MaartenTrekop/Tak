//! Azure DevOps for the clone dialog: the organization and personal access token of an
//! account, and the Git repositories they give access to.
//!
//! Both live together in the system's secret store, next to the GitHub tokens. The UI
//! sends a new token once to be stored and never gets it back; it only learns the
//! organization.

use serde::{Deserialize, Serialize};
use tak::accounts::{clone_as_with_env, Provider};
use tak::azure::{self, ApiError, AzureRepo, Client};

use crate::clone::{clone_parent, CloneDto};
use crate::pipelines::{store_error, SERVICE};

use super::{notice, store, CmdResult, Notice};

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
    Ok((organization, count))
}

/// Removes the organization and token of an account from the secret store.
#[tauri::command(async)]
pub fn azure_disconnect(account: String) -> CmdResult<()> {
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
            .ok_or_else(|| ApiError::NotFound)?;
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
    fn errors_have_codes_for_the_ui() {
        let n = Notice::from(ApiError::Unauthorized);
        assert_eq!(n.code, "az_unauthorized");
        assert!(!n.message.is_empty());
    }
}
