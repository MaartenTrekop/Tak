//! Commando's voor accounts en de koppeling van een repository aan een account.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tak::accounts::{suggested_ids, Account, Provider};

use super::{filled, notice, open, store, CmdResult, Notice};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountDto {
    id: String,
    name: String,
    email: String,
    provider: String,
    ssh_key: Option<String>,
    username: Option<String>,
}

impl From<&Account> for AccountDto {
    fn from(a: &Account) -> Self {
        AccountDto {
            id: a.id.clone(),
            name: a.name.clone(),
            email: a.email.clone(),
            provider: a.provider.as_str().to_string(),
            ssh_key: a.ssh_key.as_ref().map(|k| k.display().to_string()),
            username: a.username.clone(),
        }
    }
}

impl AccountDto {
    fn into_account(self) -> CmdResult<Account> {
        Ok(Account {
            id: self.id.trim().to_string(),
            name: self.name.trim().to_string(),
            email: self.email.trim().to_string(),
            provider: Provider::parse(&self.provider)
                .ok_or_else(|| notice("unknown_provider", "unknown provider"))?,
            ssh_key: filled(self.ssh_key).map(PathBuf::from),
            username: filled(self.username),
        })
    }
}

/// Koppelt de repository aan een account; geeft waarschuwingen terug.
#[tauri::command(async)]
pub fn use_account(path: String, id: String) -> CmdResult<Vec<Notice>> {
    let account = store()?.get(&id).map_err(Notice::from)?;
    let warnings = open(&path)?.apply_account(&account).map_err(Notice::from)?;
    Ok(warnings.iter().map(Notice::from).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RepoAccountDto {
    root: String,
    account_id: Option<String>,
    suggested: Vec<String>,
}

/// Bij welk account een repository hoort, zonder de hele stand op te halen.
#[tauri::command(async)]
pub fn repo_account(path: String) -> CmdResult<RepoAccountDto> {
    let repo = open(&path)?;
    let account_id = repo.account_id().map_err(Notice::from)?;
    let suggested = if account_id.is_none() {
        let accounts = store()?.list().map_err(Notice::from)?;
        let remotes = repo.remote_urls().map_err(Notice::from)?;
        suggested_ids(&accounts, None, &remotes)
    } else {
        Vec::new()
    };
    Ok(RepoAccountDto {
        root: repo.root().display().to_string(),
        account_id,
        suggested,
    })
}

#[tauri::command(async)]
pub fn list_accounts() -> CmdResult<Vec<AccountDto>> {
    Ok(store()?
        .list()
        .map_err(Notice::from)?
        .iter()
        .map(AccountDto::from)
        .collect())
}

/// Slaat een account op; geeft waarschuwingen terug.
#[tauri::command(async)]
pub fn save_account(account: AccountDto) -> CmdResult<Vec<Notice>> {
    let account = account.into_account()?;
    store()?.save(&account).map_err(Notice::from)?;
    Ok(account.warnings().iter().map(Notice::from).collect())
}

#[tauri::command(async)]
pub fn remove_account(id: String) -> CmdResult<()> {
    store()?.remove(&id).map_err(Notice::from)
}
