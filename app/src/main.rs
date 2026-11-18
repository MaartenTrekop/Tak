//! Tak met een venster. Deze laag is bewust dun: elk commando roept de
//! `tak`-bibliotheek aan en zet het resultaat om naar gegevens voor het scherm.

// Geen consolevenster naast het programma in een release-build op Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tak::accounts::{
    link_target, suggested_ids, Account, AccountError, AccountStore, Provider, Warning,
};
use tak::git::{graph, BranchKind, ChangeKind, GitError, LineKind, PullOutcome, Repo, Tracking};
use tak::rules::{self, Action, Rule, RuleError, RuleStore, Trigger};
use tak::terminal::{self, Terminal, TerminalError};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

mod cleanup;
mod inspect;
mod manage;
mod pipelines;

/// Aantal commits dat de historie in één keer laadt.
const HISTORY_LIMIT: usize = 300;

/// Een fout of waarschuwing voor het scherm: een vaste code om te vertalen,
/// de Engelse tekst als terugval en het veranderlijke deel van de melding.
#[derive(Clone, Debug, Serialize)]
struct Notice {
    code: String,
    message: String,
    arg: Option<String>,
}

fn notice(code: &str, message: &str) -> Notice {
    Notice {
        code: code.to_string(),
        message: message.to_string(),
        arg: None,
    }
}

impl From<GitError> for Notice {
    fn from(e: GitError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<AccountError> for Notice {
    fn from(e: AccountError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<RuleError> for Notice {
    fn from(e: RuleError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<TerminalError> for Notice {
    fn from(e: TerminalError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<&Warning> for Notice {
    fn from(w: &Warning) -> Self {
        Notice {
            code: w.code().to_string(),
            message: w.to_string(),
            arg: Some(w.arg()),
        }
    }
}

type CmdResult<T> = Result<T, Notice>;

fn open(path: &str) -> CmdResult<Repo> {
    Ok(Repo::open(path)?)
}

fn store() -> CmdResult<AccountStore> {
    AccountStore::default_path()
        .map(AccountStore::at)
        .ok_or_else(|| {
            notice(
                "no_config_dir",
                "no configuration folder found for the accounts",
            )
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChangeDto {
    path: String,
    original_path: Option<String>,
    staged: Option<&'static str>,
    unstaged: Option<&'static str>,
    conflicted: bool,
}

fn kind(kind: Option<ChangeKind>) -> Option<&'static str> {
    Some(match kind? {
        ChangeKind::Added => "added",
        ChangeKind::Modified => "modified",
        ChangeKind::Deleted => "deleted",
        ChangeKind::Renamed => "renamed",
        ChangeKind::Copied => "copied",
        ChangeKind::TypeChanged => "typechanged",
        ChangeKind::Untracked => "untracked",
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BranchDto {
    name: String,
    remote: bool,
    upstream: Option<String>,
    /// "none", "gone" of "counts"
    tracking: &'static str,
    ahead: u32,
    behind: u32,
    is_head: bool,
    time: i64,
    subject: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommitDto {
    id: String,
    short_id: String,
    author: String,
    time: i64,
    branches: Vec<String>,
    tags: Vec<String>,
    is_head: bool,
    subject: String,
    lane: usize,
    joins: Vec<usize>,
    through: Vec<usize>,
    parent_lanes: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountDto {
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

fn filled(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    root: String,
    name: String,
    branch: Option<String>,
    upstream: Option<String>,
    ahead: u32,
    behind: u32,
    has_remote: bool,
    changes: Vec<ChangeDto>,
    branches: Vec<BranchDto>,
    commits: Vec<CommitDto>,
    /// Het account waaraan deze repository gekoppeld is.
    account_id: Option<String>,
    identity_name: Option<String>,
    identity_email: Option<String>,
    accounts: Vec<AccountDto>,
    /// Accounts die bij de remote passen, voor een niet-gekoppelde repository.
    suggested: Vec<String>,
    /// Een merge, rebase, cherry-pick of revert die op conflicten wacht.
    operation: Option<manage::OperationDto>,
    stashes: Vec<manage::StashDto>,
}

/// Alles wat het scherm nodig heeft, in één keer gelezen.
#[tauri::command(async)]
fn snapshot(path: String) -> CmdResult<Snapshot> {
    let repo = open(&path)?;
    let accounts = store()?.list().map_err(Notice::from)?;
    build_snapshot(&repo, accounts)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    snapshot: Snapshot,
    /// Het account waaraan de repository bij het openen gekoppeld is, als dat nodig was.
    linked: Option<String>,
}

/// Opent een repository. Een repository hoort altijd bij een account: is hij nog niet
/// (of aan een verdwenen account) gekoppeld, dan koppelt Tak hem eerst, zie
/// [`link_target`]. `requested` is het account waar de gebruiker om vroeg, `active` het
/// account dat nu in de bovenbalk staat.
#[tauri::command(async)]
fn open_repo(path: String, requested: Option<String>, active: Option<String>) -> CmdResult<Opened> {
    let repo = open(&path)?;
    let accounts = store()?.list().map_err(Notice::from)?;
    let current = repo.account_id().map_err(Notice::from)?;
    let remotes = repo.remote_urls().map_err(Notice::from)?;
    let target = link_target(
        &accounts,
        current.as_deref(),
        &remotes,
        requested.as_deref(),
        active.as_deref(),
    );
    let linked = match target {
        Some(account) => {
            repo.apply_account(account).map_err(Notice::from)?;
            Some(account.id.clone())
        }
        None => None,
    };
    Ok(Opened {
        snapshot: build_snapshot(&repo, accounts)?,
        linked,
    })
}

fn build_snapshot(repo: &Repo, accounts: Vec<Account>) -> CmdResult<Snapshot> {
    let status = repo.status().map_err(Notice::from)?;
    let branches = repo.branches().map_err(Notice::from)?;
    let commits = repo.log(HISTORY_LIMIT).map_err(Notice::from)?;
    let rows = graph::layout(&commits);
    let remotes = repo.remote_urls().map_err(Notice::from)?;
    let account_id = repo.account_id().map_err(Notice::from)?;
    let identity = repo.identity().map_err(Notice::from)?;
    let suggested = suggested_ids(&accounts, account_id.as_deref(), &remotes);
    let (operation, stashes) = manage::extras(repo)?;
    let root = repo.root().display().to_string();
    let name = repo
        .root()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.clone());

    Ok(Snapshot {
        operation,
        stashes,
        root,
        name,
        branch: status.branch,
        upstream: status.upstream,
        ahead: status.ahead,
        behind: status.behind,
        has_remote: !remotes.is_empty(),
        changes: status
            .changes
            .into_iter()
            .map(|c| ChangeDto {
                path: c.path,
                original_path: c.original_path,
                staged: kind(c.staged),
                unstaged: kind(c.unstaged),
                conflicted: c.conflicted,
            })
            .collect(),
        branches: branches
            .into_iter()
            .map(|b| {
                let (tracking, ahead, behind) = match b.tracking {
                    Tracking::None => ("none", 0, 0),
                    Tracking::Gone => ("gone", 0, 0),
                    Tracking::Counts { ahead, behind } => ("counts", ahead, behind),
                };
                BranchDto {
                    name: b.name,
                    remote: b.kind == BranchKind::Remote,
                    upstream: b.upstream,
                    tracking,
                    ahead,
                    behind,
                    is_head: b.is_head,
                    time: b.last_commit_time,
                    subject: b.last_commit_subject,
                }
            })
            .collect(),
        commits: commits
            .into_iter()
            .zip(rows)
            .map(|(c, row)| CommitDto {
                short_id: c.short_id().to_string(),
                id: c.id,
                author: c.author,
                time: c.time,
                branches: c.branches,
                tags: c.tags,
                is_head: c.is_head,
                subject: c.subject,
                lane: row.lane,
                joins: row.joins,
                through: row.through,
                parent_lanes: row.parents,
            })
            .collect(),
        account_id,
        identity_name: identity.name,
        identity_email: identity.email,
        accounts: accounts.iter().map(AccountDto::from).collect(),
        suggested,
    })
}

/// Laat de gebruiker een map kiezen. `None` als het venster is gesloten zonder keuze.
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .map(|p| p.to_string())
}

#[derive(Serialize)]
struct FoundRepoDto {
    path: String,
    name: String,
}

/// De repositories in een map: de submappen met een `.git`, tot twee niveaus diep.
/// Verborgen mappen en bekende bouwmappen slaat Tak over; in een repository zoekt Tak niet verder.
#[tauri::command(async)]
fn scan_repos(folder: String) -> CmdResult<Vec<FoundRepoDto>> {
    const SKIP: [&str; 4] = ["node_modules", "target", "bin", "obj"];
    const MAX: usize = 500;
    let root = std::path::PathBuf::from(&folder);
    if !root.is_dir() {
        return Err(Notice {
            code: "folder_missing".into(),
            message: format!("folder not found: {folder}"),
            arg: Some(folder),
        });
    }
    let mut found = Vec::new();
    let mut queue = vec![(root, 0usize)];
    while let Some((dir, depth)) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut subdirs: Vec<std::path::PathBuf> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|e| e.path())
            .filter(|p| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                !name.starts_with('.') && !SKIP.contains(&name.as_str())
            })
            .collect();
        subdirs.sort();
        for sub in subdirs {
            if sub.join(".git").exists() {
                found.push(FoundRepoDto {
                    name: sub
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    path: sub.display().to_string(),
                });
                if found.len() >= MAX {
                    queue.clear();
                    break;
                }
            } else if depth + 1 < 2 {
                queue.push((sub, depth + 1));
            }
        }
    }
    found.sort_by_key(|a| a.name.to_lowercase());
    Ok(found)
}

#[tauri::command(async)]
fn stage(path: String, files: Vec<String>) -> CmdResult<()> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    open(&path)?.stage(&files).map_err(Notice::from)
}

#[tauri::command(async)]
fn unstage(path: String, files: Vec<String>) -> CmdResult<()> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    open(&path)?.unstage(&files).map_err(Notice::from)
}

#[tauri::command(async)]
fn stage_all(path: String) -> CmdResult<()> {
    open(&path)?.stage_all().map_err(Notice::from)
}

#[tauri::command(async)]
fn unstage_all(path: String) -> CmdResult<()> {
    open(&path)?.unstage_all().map_err(Notice::from)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommitResult {
    short_id: String,
    pushed: bool,
    /// Gevuld als het pushen na een geslaagde commit mislukte.
    push_error: Option<Notice>,
}

#[tauri::command(async)]
fn commit(path: String, message: String, push: bool) -> CmdResult<CommitResult> {
    let repo = open(&path)?;
    let id = repo.commit(&message).map_err(Notice::from)?;
    let short_id = id.chars().take(7).collect();
    // De commit staat er al; een mislukte push mag die melding niet verbergen.
    let (pushed, push_error) = match push.then(|| repo.push()) {
        None => (false, None),
        Some(Ok(_)) => (true, None),
        Some(Err(e)) => (false, Some(Notice::from(e))),
    };
    Ok(CommitResult {
        short_id,
        pushed,
        push_error,
    })
}

#[tauri::command(async)]
fn fetch(path: String) -> CmdResult<()> {
    open(&path)?.fetch().map_err(Notice::from)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PullResult {
    /// "uptodate", "fastforwarded" of "diverged"
    outcome: &'static str,
    commits: u32,
    ahead: u32,
    behind: u32,
}

#[tauri::command(async)]
fn pull(path: String) -> CmdResult<PullResult> {
    Ok(match open(&path)?.pull().map_err(Notice::from)? {
        PullOutcome::UpToDate => PullResult {
            outcome: "uptodate",
            commits: 0,
            ahead: 0,
            behind: 0,
        },
        PullOutcome::FastForwarded { commits } => PullResult {
            outcome: "fastforwarded",
            commits,
            ahead: 0,
            behind: 0,
        },
        PullOutcome::Diverged { ahead, behind } => PullResult {
            outcome: "diverged",
            commits: 0,
            ahead,
            behind,
        },
    })
}

/// Geeft de naam van de upstream terug als die bij deze push is ingesteld.
#[tauri::command(async)]
fn push(path: String) -> CmdResult<Option<String>> {
    open(&path)?.push().map_err(Notice::from)
}

#[tauri::command(async)]
fn switch_branch(path: String, name: String) -> CmdResult<String> {
    open(&path)?.switch(&name).map_err(Notice::from)
}

/// Koppelt de repository aan een account; geeft waarschuwingen terug.
#[tauri::command(async)]
fn use_account(path: String, id: String) -> CmdResult<Vec<Notice>> {
    let account = store()?.get(&id).map_err(Notice::from)?;
    let warnings = open(&path)?.apply_account(&account).map_err(Notice::from)?;
    Ok(warnings.iter().map(Notice::from).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RepoAccountDto {
    root: String,
    account_id: Option<String>,
    suggested: Vec<String>,
}

/// Bij welk account een repository hoort, zonder de hele stand op te halen.
#[tauri::command(async)]
fn repo_account(path: String) -> CmdResult<RepoAccountDto> {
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
fn list_accounts() -> CmdResult<Vec<AccountDto>> {
    Ok(store()?
        .list()
        .map_err(Notice::from)?
        .iter()
        .map(AccountDto::from)
        .collect())
}

/// Slaat een account op; geeft waarschuwingen terug.
#[tauri::command(async)]
fn save_account(account: AccountDto) -> CmdResult<Vec<Notice>> {
    let account = account.into_account()?;
    store()?.save(&account).map_err(Notice::from)?;
    Ok(account.warnings().iter().map(Notice::from).collect())
}

#[tauri::command(async)]
fn remove_account(id: String) -> CmdResult<()> {
    store()?.remove(&id).map_err(Notice::from)
}

#[derive(Serialize)]
struct DiffLineDto {
    /// "hunk", "added", "removed" of "context"
    kind: &'static str,
    text: String,
}

#[derive(Serialize)]
struct DiffDto {
    lines: Vec<DiffLineDto>,
    added: u32,
    removed: u32,
    binary: bool,
    truncated: bool,
}

/// De wijzigingen in één bestand, voor het voorbeeld naast de bestandenlijst.
#[tauri::command(async)]
fn file_diff(path: String, file: String) -> CmdResult<DiffDto> {
    Ok(diff_dto(open(&path)?.diff(&file)?))
}

fn diff_dto(diff: tak::git::FileDiff) -> DiffDto {
    DiffDto {
        lines: diff
            .lines
            .into_iter()
            .map(|l| DiffLineDto {
                kind: match l.kind {
                    LineKind::Hunk => "hunk",
                    LineKind::Added => "added",
                    LineKind::Removed => "removed",
                    LineKind::Context => "context",
                },
                text: l.text,
            })
            .collect(),
        added: diff.added,
        removed: diff.removed,
        binary: diff.binary,
        truncated: diff.truncated,
    }
}

#[derive(Serialize, Deserialize)]
struct RuleDto {
    id: String,
    name: String,
    action: String,
    pattern: String,
    base: Option<String>,
    trigger: String,
    enabled: bool,
}

impl From<Rule> for RuleDto {
    fn from(r: Rule) -> Self {
        RuleDto {
            id: r.id,
            name: r.name,
            action: r.action.as_str().to_string(),
            pattern: r.pattern,
            base: r.base,
            trigger: r.trigger.as_str().to_string(),
            enabled: r.enabled,
        }
    }
}

impl RuleDto {
    fn into_rule(self) -> CmdResult<Rule> {
        Ok(Rule {
            id: self.id.trim().to_string(),
            name: self.name.trim().to_string(),
            action: Action::parse(&self.action)
                .ok_or_else(|| notice("rule_action", "unknown rule action"))?,
            pattern: self.pattern.trim().to_string(),
            base: filled(self.base),
            trigger: Trigger::parse(&self.trigger)
                .ok_or_else(|| notice("rule_trigger", "unknown rule trigger"))?,
            enabled: self.enabled,
        })
    }
}

#[derive(Serialize)]
struct StepDto {
    branch: String,
    code: &'static str,
    count: u32,
    files: Vec<String>,
    changed: bool,
    blocked: bool,
}

#[tauri::command(async)]
fn rules_list(path: String) -> CmdResult<Vec<RuleDto>> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.list()?.into_iter().map(RuleDto::from).collect())
}

#[tauri::command(async)]
fn rule_save(path: String, rule: RuleDto) -> CmdResult<()> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.save(&rule.into_rule()?)?)
}

#[tauri::command(async)]
fn rule_remove(path: String, id: String) -> CmdResult<()> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.remove(&id)?)
}

/// Voert een regel uit. Met `apply = false` is het een droogloop die niets wijzigt.
#[tauri::command(async)]
fn rule_run(path: String, id: String, apply: bool) -> CmdResult<Vec<StepDto>> {
    let repo = open(&path)?;
    let rule = RuleStore::for_repo(&repo)?.get(&id)?;
    let steps = rules::evaluate(&repo, &rule, apply)?;
    Ok(steps
        .into_iter()
        .map(|s| StepDto {
            branch: s.branch,
            code: s.code,
            count: s.count,
            files: s.files,
            changed: s.changed,
            blocked: s.blocked,
        })
        .collect())
}

/// De open terminals van het venster.
#[derive(Default)]
struct Terminals {
    next: AtomicU32,
    open: Mutex<HashMap<u32, Terminal>>,
}

impl Terminals {
    fn with<T>(&self, id: u32, f: impl FnOnce(&mut Terminal) -> T) -> Option<T> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        open.get_mut(&id).map(f)
    }

    fn remove(&self, id: u32) -> Option<Terminal> {
        self.open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id)
    }
}

#[derive(Clone, Serialize)]
struct TermData {
    id: u32,
    /// De uitvoer als base64, omdat een stuk kan eindigen midden in een teken.
    data: String,
}

#[derive(Clone, Serialize)]
struct TermExit {
    id: u32,
}

/// Start lazygit of een shell in de map van de repository en geeft het nummer van de terminal terug.
/// De uitvoer komt als gebeurtenis `term-data`; het einde als `term-exit`.
#[tauri::command(async)]
fn term_open(
    app: tauri::AppHandle,
    path: String,
    program: String,
    cols: u16,
    rows: u16,
) -> CmdResult<u32> {
    let repo = open(&path)?;
    let program = match program.as_str() {
        "lazygit" => "lazygit".to_string(),
        "shell" => terminal::default_shell(),
        _ => return Err(notice("unknown_program", "unknown terminal program")),
    };
    let session = terminal::spawn(&program, &[], repo.root(), cols, rows)?;
    let terminals = app.state::<Terminals>();
    let id = terminals.next.fetch_add(1, Ordering::Relaxed) + 1;
    terminals
        .open
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, session.terminal);

    let mut output = session.output;
    let reader = app.clone();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        while let Ok(n) = output.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let data = base64::engine::general_purpose::STANDARD.encode(&buffer[..n]);
            let _ = reader.emit("term-data", TermData { id, data });
        }
    });

    let mut child = session.child;
    std::thread::spawn(move || {
        let _ = child.wait();
        // Even wachten zodat de laatste uitvoer nog gelezen wordt; daarna de terminal
        // sluiten, waardoor ook het lezen stopt.
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.state::<Terminals>().remove(id);
        let _ = app.emit("term-exit", TermExit { id });
    });
    Ok(id)
}

#[tauri::command(async)]
fn term_write(app: tauri::AppHandle, id: u32, data: String) -> CmdResult<()> {
    match app
        .state::<Terminals>()
        .with(id, |t| t.write(data.as_bytes()))
    {
        Some(result) => Ok(result?),
        None => Ok(()),
    }
}

#[tauri::command(async)]
fn term_resize(app: tauri::AppHandle, id: u32, cols: u16, rows: u16) -> CmdResult<()> {
    match app.state::<Terminals>().with(id, |t| t.resize(cols, rows)) {
        Some(result) => Ok(result?),
        None => Ok(()),
    }
}

#[tauri::command(async)]
fn term_close(app: tauri::AppHandle, id: u32) {
    if let Some(mut terminal) = app.state::<Terminals>().remove(id) {
        terminal.kill();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Terminals::default())
        .manage(pipelines::Clients::default())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            open_repo,
            pick_folder,
            stage,
            unstage,
            stage_all,
            unstage_all,
            commit,
            fetch,
            pull,
            push,
            switch_branch,
            use_account,
            repo_account,
            scan_repos,
            list_accounts,
            save_account,
            remove_account,
            term_open,
            term_write,
            term_resize,
            term_close,
            file_diff,
            rules_list,
            rule_save,
            rule_remove,
            rule_run,
            pipelines::pipelines_info,
            pipelines::pipelines_token_save,
            pipelines::pipelines_token_remove,
            pipelines::pipelines_runs,
            pipelines::pipelines_jobs,
            pipelines::pipelines_log,
            pipelines::pipelines_workflows,
            pipelines::pipelines_inputs,
            pipelines::pipelines_dispatch,
            pipelines::pipelines_rerun,
            pipelines::pipelines_cancel,
            pipelines::open_github,
            pipelines::account_has_token,
            pipelines::account_repos,
            pipelines::clone_repo,
            inspect::commit_details,
            inspect::commit_diff,
            inspect::history_search,
            inspect::file_history,
            inspect::blame,
            manage::branch_create,
            manage::branch_publish,
            manage::branch_rename,
            manage::branch_delete_check,
            manage::branch_delete,
            manage::remote_branch_delete,
            manage::remotes_list,
            manage::remote_add,
            manage::remote_set_url,
            manage::remote_rename,
            manage::remote_remove,
            manage::push_state,
            manage::push_force,
            manage::last_commit,
            manage::amend,
            manage::stash_push,
            manage::stash_pop,
            manage::stash_drop,
            manage::discard,
            manage::discard_all,
            manage::diff_view,
            manage::stage_lines,
            manage::unstage_lines,
            manage::discard_lines,
            manage::reset_check,
            manage::reset,
            manage::pick_check,
            cleanup::cleanup_default,
            cleanup::cleanup_info,
            cleanup::cleanup_preview,
            cleanup::cleanup_apply,
            cleanup::cleanup_undo,
            cleanup::commit_fixup,
            manage::cherry_pick,
            manage::revert,
            manage::merge_check,
            manage::merge,
            manage::rebase,
            manage::op_continue,
            manage::op_abort,
            manage::conflict_file,
            manage::resolve_blocks,
            manage::resolve_text,
            manage::resolve_side,
            manage::repo_remove_check,
            manage::repo_trash
        ])
        .run(tauri::generate_context!())
        .expect("Tak could not start");
}

#[cfg(test)]
mod tests {
    use super::scan_repos;

    #[test]
    fn repositories_in_een_map_vinden() {
        let root = std::env::temp_dir().join(format!("tak-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in [
            "beta/.git",
            "Alfa/.git",
            "groep/gamma/.git",
            "groep/gamma/binnen/.git",
            ".verborgen/delta/.git",
            "node_modules/epsilon/.git",
            "diep/a/b/.git",
            "leeg",
        ] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let found = scan_repos(root.display().to_string()).unwrap();
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Alfa", "beta", "gamma"]);
        assert!(scan_repos(root.join("bestaat-niet").display().to_string()).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
