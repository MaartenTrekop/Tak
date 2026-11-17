//! Pipelines: GitHub Actions van de open repository.
//!
//! Het token hoort bij een account en staat in de geheimenopslag van het systeem
//! (Windows Referentiebeheer, macOS-sleutelhanger of de Secret Service op Linux).
//! Het scherm stuurt een nieuw token één keer mee om op te slaan en krijgt het daarna
//! nooit meer terug; het hoort alleen of er een token is.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tak::accounts::{clone_as, Provider};
use tak::github::{self, ApiError, Client, InputKind, LogKind, RepoRef};

use super::{notice, open, store, CmdResult, Notice};

/// Naam waaronder Tak zijn geheimen in de opslag van het systeem bewaart.
const SERVICE: &str = "nl.tak.gitclient";

impl From<ApiError> for Notice {
    fn from(e: ApiError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

fn entry(account: &str) -> CmdResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("github:{account}")).map_err(store_error)
}

fn store_error(e: keyring::Error) -> Notice {
    Notice {
        code: "secret_store".into(),
        message: format!("the secret store of this computer is not available: {e}"),
        arg: Some(e.to_string()),
    }
}

fn read_token(account: &str) -> CmdResult<Option<String>> {
    match entry(account)?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(store_error(e)),
    }
}

/// Eén client per account, zodat de ETag-geheugens blijven bestaan tussen verzoeken.
#[derive(Default)]
pub struct Clients {
    by_account: Mutex<HashMap<String, Arc<Client>>>,
}

impl Clients {
    fn get(&self, account: &str) -> CmdResult<Arc<Client>> {
        let mut map = self.by_account.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(client) = map.get(account) {
            return Ok(client.clone());
        }
        let token = read_token(account)?
            .ok_or_else(|| notice("gh_no_token", "add a GitHub token for this account first"))?;
        let client = Arc::new(Client::new(&token));
        map.insert(account.to_string(), client.clone());
        Ok(client)
    }

    fn forget(&self, account: &str) {
        self.by_account
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(account);
    }
}

/// De GitHub-repository achter de remote; `origin` gaat voor.
fn github_repo(path: &str) -> CmdResult<Option<RepoRef>> {
    let remotes = open(path)?.remote_urls()?;
    let origin = remotes.iter().find(|(name, _)| name == "origin");
    Ok(origin
        .into_iter()
        .chain(remotes.iter())
        .find_map(|(_, url)| github::repo_from_remote(url)))
}

/// Client en repository voor een commando, met een duidelijke melding als iets ontbreekt.
fn connect(clients: &Clients, path: &str) -> CmdResult<(Arc<Client>, RepoRef)> {
    let repo = github_repo(path)?.ok_or_else(|| {
        notice(
            "gh_not_github",
            "the remote of this repository is not on GitHub",
        )
    })?;
    let account = open(path)?
        .account_id()?
        .ok_or_else(|| notice("gh_no_account", "link an account to this repository first"))?;
    Ok((clients.get(&account)?, repo))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoDto {
    /// `eigenaar/naam` op GitHub, of niets als de remote niet op GitHub staat.
    repo: Option<String>,
    account_id: Option<String>,
    has_token: bool,
}

/// Wat de Pipelines-pagina moet tonen: is dit GitHub, welk account, is er een token.
/// Doet geen verzoek naar GitHub.
#[tauri::command(async)]
pub fn pipelines_info(path: String) -> CmdResult<InfoDto> {
    let repo = github_repo(&path)?;
    let account_id = open(&path)?.account_id()?;
    let has_token = match &account_id {
        Some(id) => read_token(id)?.is_some(),
        None => false,
    };
    Ok(InfoDto {
        repo: repo.map(|r| r.to_string()),
        account_id,
        has_token,
    })
}

/// Controleert een token bij GitHub en bewaart het in de geheimenopslag.
/// Geeft de gebruikersnaam bij het token terug.
#[tauri::command(async)]
pub fn pipelines_token_save(
    clients: tauri::State<'_, Clients>,
    account: String,
    token: String,
) -> CmdResult<String> {
    let token = token.trim();
    if !plausible_token(token) {
        return Err(notice(
            "gh_token_format",
            "this does not look like a GitHub token",
        ));
    }
    let login = Client::new(token).login()?;
    entry(&account)?.set_password(token).map_err(store_error)?;
    clients.forget(&account);
    Ok(login)
}

/// Een token is één woord van zichtbare ASCII-tekens; alles anders is vast een plakfout.
fn plausible_token(token: &str) -> bool {
    !token.is_empty() && token.len() <= 1024 && token.chars().all(|c| c.is_ascii_graphic())
}

/// Haalt het token van een account uit de geheimenopslag.
#[tauri::command(async)]
pub fn pipelines_token_remove(
    clients: tauri::State<'_, Clients>,
    account: String,
) -> CmdResult<()> {
    match entry(&account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(store_error(e)),
    }
    clients.forget(&account);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    id: u64,
    workflow: String,
    workflow_id: u64,
    title: String,
    number: u64,
    event: String,
    status: String,
    conclusion: Option<String>,
    branch: String,
    sha: String,
    actor: String,
    created_at: String,
    started_at: String,
    updated_at: String,
    url: String,
}

/// De laatste runs; met `branch` alleen die van die branch.
#[tauri::command(async)]
pub fn pipelines_runs(
    clients: tauri::State<'_, Clients>,
    path: String,
    branch: Option<String>,
) -> CmdResult<Vec<RunDto>> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client
        .runs(&repo, branch.as_deref(), 25)?
        .into_iter()
        .map(|r| RunDto {
            id: r.id,
            workflow: r.workflow,
            workflow_id: r.workflow_id,
            title: r.title,
            number: r.number,
            event: r.event,
            status: r.status,
            conclusion: r.conclusion,
            branch: r.branch,
            sha: r.sha,
            actor: r.actor,
            created_at: r.created_at,
            started_at: r.started_at,
            updated_at: r.updated_at,
            url: r.url,
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepDto {
    number: u64,
    name: String,
    status: String,
    conclusion: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDto {
    id: u64,
    name: String,
    status: String,
    conclusion: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    url: String,
    steps: Vec<StepDto>,
}

#[tauri::command(async)]
pub fn pipelines_jobs(
    clients: tauri::State<'_, Clients>,
    path: String,
    run: u64,
) -> CmdResult<Vec<JobDto>> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client
        .jobs(&repo, run)?
        .into_iter()
        .map(|j| JobDto {
            id: j.id,
            name: j.name,
            status: j.status,
            conclusion: j.conclusion,
            started_at: j.started_at,
            completed_at: j.completed_at,
            url: j.url,
            steps: j
                .steps
                .into_iter()
                .map(|s| StepDto {
                    number: s.number,
                    name: s.name,
                    status: s.status,
                    conclusion: s.conclusion,
                })
                .collect(),
        })
        .collect())
}

#[derive(Serialize)]
pub struct LogLineDto {
    kind: &'static str,
    text: String,
}

#[derive(Serialize)]
pub struct LogDto {
    lines: Vec<LogLineDto>,
    truncated: bool,
}

/// Het log van een afgeronde job (de laatste regels).
#[tauri::command(async)]
pub fn pipelines_log(
    clients: tauri::State<'_, Clients>,
    path: String,
    job: u64,
) -> CmdResult<LogDto> {
    let (client, repo) = connect(&clients, &path)?;
    let log = client.job_log(&repo, job)?;
    Ok(LogDto {
        lines: log
            .lines
            .into_iter()
            .map(|l| LogLineDto {
                kind: match l.kind {
                    LogKind::Normal => "normal",
                    LogKind::Group => "group",
                    LogKind::Command => "command",
                    LogKind::Error => "error",
                    LogKind::Warning => "warning",
                },
                text: l.text,
            })
            .collect(),
        truncated: log.truncated,
    })
}

#[derive(Serialize)]
pub struct WorkflowDto {
    id: u64,
    name: String,
    path: String,
}

/// De actieve workflows van de repository.
#[tauri::command(async)]
pub fn pipelines_workflows(
    clients: tauri::State<'_, Clients>,
    path: String,
) -> CmdResult<Vec<WorkflowDto>> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client
        .workflows(&repo)?
        .into_iter()
        .filter(|w| w.state == "active")
        .map(|w| WorkflowDto {
            id: w.id,
            name: w.name,
            path: w.path,
        })
        .collect())
}

#[derive(Serialize)]
pub struct InputDto {
    name: String,
    description: String,
    required: bool,
    default: Option<String>,
    /// `string`, `boolean`, `number`, `choice` of `environment`.
    kind: &'static str,
    options: Vec<String>,
}

/// De invoervelden van een workflow op een branch; `None` als hij niet met de hand kan starten.
#[tauri::command(async)]
pub fn pipelines_inputs(
    clients: tauri::State<'_, Clients>,
    path: String,
    workflow: String,
    branch: String,
) -> CmdResult<Option<Vec<InputDto>>> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client
        .dispatch_inputs(&repo, &workflow, &branch)?
        .map(|inputs| {
            inputs
                .into_iter()
                .map(|i| {
                    let (kind, options) = match i.kind {
                        InputKind::String => ("string", vec![]),
                        InputKind::Boolean => ("boolean", vec![]),
                        InputKind::Number => ("number", vec![]),
                        InputKind::Environment => ("environment", vec![]),
                        InputKind::Choice(o) => ("choice", o),
                    };
                    InputDto {
                        name: i.name,
                        description: i.description,
                        required: i.required,
                        default: i.default,
                        kind,
                        options,
                    }
                })
                .collect()
        }))
}

/// Start een workflow op een branch met de ingevulde velden.
#[tauri::command(async)]
pub fn pipelines_dispatch(
    clients: tauri::State<'_, Clients>,
    path: String,
    workflow: u64,
    branch: String,
    inputs: HashMap<String, String>,
) -> CmdResult<()> {
    let (client, repo) = connect(&clients, &path)?;
    let mut inputs: Vec<(String, String)> = inputs.into_iter().collect();
    inputs.sort();
    Ok(client.dispatch(&repo, workflow, &branch, &inputs)?)
}

#[tauri::command(async)]
pub fn pipelines_rerun(
    clients: tauri::State<'_, Clients>,
    path: String,
    run: u64,
    failed_only: bool,
) -> CmdResult<()> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client.rerun(&repo, run, failed_only)?)
}

#[tauri::command(async)]
pub fn pipelines_cancel(
    clients: tauri::State<'_, Clients>,
    path: String,
    run: u64,
) -> CmdResult<()> {
    let (client, repo) = connect(&clients, &path)?;
    Ok(client.cancel(&repo, run)?)
}

/// Heeft dit account een token in de geheimenopslag?
#[tauri::command(async)]
pub fn account_has_token(account: String) -> CmdResult<bool> {
    Ok(read_token(&account)?.is_some())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteRepoDto {
    full_name: String,
    name: String,
    owner: String,
    description: String,
    private: bool,
    fork: bool,
    archived: bool,
    pushed_at: String,
}

/// De repositories die het token van een GitHub-account kan zien.
#[tauri::command(async)]
pub fn account_repos(
    clients: tauri::State<'_, Clients>,
    account: String,
) -> CmdResult<Vec<RemoteRepoDto>> {
    let profile = store()?.get(&account)?;
    if profile.provider != Provider::GitHub {
        return Err(notice(
            "clone_github_only",
            "listing repositories works for GitHub accounts",
        ));
    }
    Ok(clients
        .get(&account)?
        .repos()?
        .into_iter()
        .map(|r| RemoteRepoDto {
            full_name: r.full_name,
            name: r.name,
            owner: r.owner,
            description: r.description,
            private: r.private,
            fork: r.fork,
            archived: r.archived,
            pushed_at: r.pushed_at,
        })
        .collect())
}

#[derive(Serialize)]
pub struct CloneDto {
    path: String,
    warnings: Vec<Notice>,
}

/// Het adres om te klonen: via SSH als het account een sleutel heeft, anders via HTTPS.
fn clone_url(full_name: &str, ssh: bool) -> CmdResult<String> {
    let repo = github::repo_from_remote(&format!("https://github.com/{full_name}"))
        .ok_or_else(|| notice("clone_url", "only https and ssh addresses can be cloned"))?;
    Ok(if ssh {
        format!("git@github.com:{repo}.git")
    } else {
        format!("https://github.com/{repo}.git")
    })
}

/// Kloont een repository van een account naar `parent/name`, koppelt hem aan het
/// account en geeft het pad terug om te openen.
#[tauri::command(async)]
pub fn clone_repo(
    account: String,
    full_name: String,
    parent: String,
    name: String,
) -> CmdResult<CloneDto> {
    let profile = store()?.get(&account)?;
    let parent = std::path::PathBuf::from(parent);
    if !parent.is_absolute() || !parent.is_dir() {
        return Err(notice(
            "clone_parent",
            "choose an existing folder to clone into",
        ));
    }
    let url = clone_url(&full_name, profile.ssh_key.is_some())?;
    let (repo, warnings) = clone_as(&profile, &url, &parent, &name)?;
    Ok(CloneDto {
        path: repo.root().display().to_string(),
        warnings: warnings.iter().map(Notice::from).collect(),
    })
}

/// Opent een pagina van GitHub in de standaardbrowser. Alleen adressen op github.com,
/// zodat het scherm niet zomaar iets kan laten openen.
#[tauri::command(async)]
pub fn open_github(app: tauri::AppHandle, url: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    if !url.starts_with("https://github.com/")
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(notice("gh_bad_link", "this is not a link to github.com"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| notice("open_failed", &e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opslaan, lezen en verwijderen in de echte geheimenopslag. Draait op Windows
    /// (Referentiebeheer); op Linux in CI is er geen Secret Service.
    #[test]
    #[cfg(windows)]
    fn token_in_de_geheimenopslag() {
        let account = format!("tak-test-{}", std::process::id());
        assert!(matches!(read_token(&account), Ok(None)));
        entry(&account)
            .ok()
            .unwrap()
            .set_password("ghp_test_123")
            .unwrap();
        assert!(matches!(read_token(&account), Ok(Some(t)) if t == "ghp_test_123"));
        entry(&account).ok().unwrap().delete_credential().unwrap();
        assert!(matches!(read_token(&account), Ok(None)));
    }

    #[test]
    fn kloonadres_per_account() {
        assert_eq!(
            clone_url("o/r", true).ok().unwrap(),
            "git@github.com:o/r.git"
        );
        assert_eq!(
            clone_url("o/r", false).ok().unwrap(),
            "https://github.com/o/r.git"
        );
        for bad in ["o", "o/r/x", "../r", "o/r --upload-pack=x", ""] {
            assert!(clone_url(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn een_vreemd_token_wordt_niet_bewaard() {
        assert!(plausible_token("ghp_abcDEF123"));
        assert!(plausible_token("github_pat_11AAAA_bbbb"));
        for bad in ["", "ghp_a b", "ghp_a\nb", "ghp_é", &"x".repeat(1025)] {
            assert!(!plausible_token(bad), "{bad:?}");
        }
    }
}
