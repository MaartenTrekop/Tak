//! De stand van een repository ophalen en het dagelijkse werk: openen, stagen, committen, ophalen, pullen, pushen en wisselen.

use serde::Serialize;
use tak::accounts::{link_target, suggested_ids, Account};
use tak::git::{graph, BranchKind, ChangeKind, PullOutcome, Repo, Tracking};
use tauri_plugin_dialog::DialogExt;

use super::accounts::AccountDto;
use super::{diff_dto, manage, open, store, CmdResult, CommitDto, DiffDto, Notice, HISTORY_LIMIT};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChangeDto {
    path: String,
    original_path: Option<String>,
    staged: Option<&'static str>,
    unstaged: Option<&'static str>,
    conflicted: bool,
}

pub fn kind(kind: Option<ChangeKind>) -> Option<&'static str> {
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
pub(crate) struct BranchDto {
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
pub(crate) struct Snapshot {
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
pub fn snapshot(path: String) -> CmdResult<Snapshot> {
    let repo = open(&path)?;
    let accounts = store()?.list().map_err(Notice::from)?;
    build_snapshot(&repo, accounts)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Opened {
    snapshot: Snapshot,
    /// Het account waaraan de repository bij het openen gekoppeld is, als dat nodig was.
    linked: Option<String>,
}

/// Opent een repository. Een repository hoort altijd bij een account: is hij nog niet
/// (of aan een verdwenen account) gekoppeld, dan koppelt Tak hem eerst, zie
/// [`link_target`]. `requested` is het account waar de gebruiker om vroeg, `active` het
/// account dat nu in de bovenbalk staat.
#[tauri::command(async)]
pub fn open_repo(
    path: String,
    requested: Option<String>,
    active: Option<String>,
) -> CmdResult<Opened> {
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

pub fn build_snapshot(repo: &Repo, accounts: Vec<Account>) -> CmdResult<Snapshot> {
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
pub async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .map(|p| p.to_string())
}

#[derive(Serialize)]
pub(crate) struct FoundRepoDto {
    path: String,
    name: String,
}

/// De repositories in een map: de submappen met een `.git`, tot twee niveaus diep.
/// Verborgen mappen en bekende bouwmappen slaat Tak over; in een repository zoekt Tak niet verder.
#[tauri::command(async)]
pub fn scan_repos(folder: String) -> CmdResult<Vec<FoundRepoDto>> {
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
pub fn stage(path: String, files: Vec<String>) -> CmdResult<()> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    open(&path)?.stage(&files).map_err(Notice::from)
}

#[tauri::command(async)]
pub fn unstage(path: String, files: Vec<String>) -> CmdResult<()> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    open(&path)?.unstage(&files).map_err(Notice::from)
}

#[tauri::command(async)]
pub fn stage_all(path: String) -> CmdResult<()> {
    open(&path)?.stage_all().map_err(Notice::from)
}

#[tauri::command(async)]
pub fn unstage_all(path: String) -> CmdResult<()> {
    open(&path)?.unstage_all().map_err(Notice::from)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommitResult {
    short_id: String,
    pushed: bool,
    /// Gevuld als het pushen na een geslaagde commit mislukte.
    push_error: Option<Notice>,
}

#[tauri::command(async)]
pub fn commit(path: String, message: String, push: bool) -> CmdResult<CommitResult> {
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
pub fn fetch(path: String) -> CmdResult<()> {
    open(&path)?.fetch().map_err(Notice::from)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PullResult {
    /// "uptodate", "fastforwarded" of "diverged"
    outcome: &'static str,
    commits: u32,
    ahead: u32,
    behind: u32,
}

#[tauri::command(async)]
pub fn pull(path: String) -> CmdResult<PullResult> {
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
pub fn push(path: String) -> CmdResult<Option<String>> {
    open(&path)?.push().map_err(Notice::from)
}

#[tauri::command(async)]
pub fn switch_branch(path: String, name: String) -> CmdResult<String> {
    open(&path)?.switch(&name).map_err(Notice::from)
}

/// De wijzigingen in één bestand, voor het voorbeeld naast de bestandenlijst.
#[tauri::command(async)]
pub fn file_diff(path: String, file: String) -> CmdResult<DiffDto> {
    Ok(diff_dto(open(&path)?.diff(&file)?))
}

#[cfg(test)]
mod tests;
