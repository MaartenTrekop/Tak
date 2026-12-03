//! Cloning: what all ways of cloning share, and cloning from an address the user pastes.

use std::path::PathBuf;

use serde::Serialize;
use tak::accounts::{clone_as_with_env, Provider, Warning};
use tak::azure;
use tak::git::Repo;

use super::{notice, store, CmdResult, Notice};

#[derive(Serialize)]
pub struct CloneDto {
    path: String,
    warnings: Vec<Notice>,
}

impl From<(Repo, Vec<Warning>)> for CloneDto {
    fn from((repo, warnings): (Repo, Vec<Warning>)) -> Self {
        CloneDto {
            path: repo.root().display().to_string(),
            warnings: warnings.iter().map(Notice::from).collect(),
        }
    }
}

/// The folder to clone into: it must be an absolute path to an existing folder.
pub fn clone_parent(parent: &str) -> CmdResult<PathBuf> {
    let parent = PathBuf::from(parent);
    if !parent.is_absolute() || !parent.is_dir() {
        return Err(notice(
            "clone_parent",
            "choose an existing folder to clone into",
        ));
    }
    Ok(parent)
}

/// The environment for cloning `url` as `account`: for an HTTPS address on Azure DevOps
/// the account's Azure DevOps token, if it has one. Otherwise nothing, and git's own
/// credential manager or SSH key does the work.
fn auth_env(account: &str, url: &str) -> CmdResult<Vec<(&'static str, String)>> {
    if !url.starts_with("https://") || Provider::from_url(url) != Provider::AzureDevOps {
        return Ok(Vec::new());
    }
    Ok(crate::azure::read_secret(account)?
        .map(|s| azure::git_auth_env(&s.token))
        .unwrap_or_default())
}

/// Clones from an address the user typed or pasted, with the key and username of
/// `account`, and links the clone to that account. Works for every provider.
#[tauri::command(async)]
pub fn clone_from_url(
    app: tauri::AppHandle,
    account: String,
    url: String,
    parent: String,
    name: String,
) -> CmdResult<CloneDto> {
    crate::progress::with_progress(&app, || {
        let profile = store()?.get(&account)?;
        let parent = clone_parent(&parent)?;
        let url = url.trim();
        let env = auth_env(&account, url)?;
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut dto = CloneDto::from(clone_as_with_env(&profile, url, &parent, &name, &env)?);
        let provider = Provider::from_url(url);
        if provider != Provider::Other
            && profile.provider != Provider::Other
            && provider != profile.provider
        {
            let service = match provider {
                Provider::GitHub => "GitHub",
                _ => "Azure DevOps",
            };
            dto.warnings.push(Notice {
                code: "clone_other_provider".into(),
                message: format!("this address is on {service}, not on the service of the account"),
                arg: Some(service.into()),
            });
        }
        Ok(dto)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_token_for_other_addresses() {
        // No secret store needed: these never look there.
        for url in [
            "https://github.com/o/r.git",
            "git@ssh.dev.azure.com:v3/org/p/r",
            "ssh://git@ssh.dev.azure.com/v3/org/p/r",
        ] {
            assert!(auth_env("nobody", url).ok().unwrap().is_empty(), "{url}");
        }
    }

    #[test]
    fn parent_must_be_an_existing_absolute_folder() {
        assert!(clone_parent("relative/folder").is_err());
        assert!(clone_parent("/does/not/exist/tak").is_err());
        let tmp = std::env::temp_dir();
        assert_eq!(clone_parent(tmp.to_str().unwrap()).ok(), Some(tmp));
    }
}
