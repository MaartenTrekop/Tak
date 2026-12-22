//! Fetching the state of a repository and the daily work: open, stage, commit, fetch, pull, push and switch.

use serde::Serialize;
use tak::accounts::{link_target, suggested_ids, Account};
use tak::git::{
    graph, BranchKind, Change, ChangeKind, Overview, PullOutcome, Repo, Tracking, Waiting,
};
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

impl From<Change> for ChangeDto {
    fn from(c: Change) -> Self {
        ChangeDto {
            path: c.path,
            original_path: c.original_path,
            staged: kind(c.staged),
            unstaged: kind(c.unstaged),
            conflicted: c.conflicted,
        }
    }
}

/// A file whose local changes are never committed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeptDto {
    path: String,
    /// The local copy differs from the version in the repository.
    changed: bool,
    /// Set if the local version is saved by Tak instead of in place: "operation" (a merge or
    /// rebase waits), "nothere" (not on this branch) or "blocked" (other changes in the file).
    waiting: Option<&'static str>,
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
    /// "none", "gone" or "counts"
    tracking: &'static str,
    ahead: u32,
    behind: u32,
    is_head: bool,
    time: i64,
    subject: String,
    /// The upstream is the branch's own remote branch, so it can be renamed or deleted along.
    /// Not for an upstream with another name, or the default branch of the remote.
    own_remote: bool,
    /// The remote is on GitHub or Azure DevOps, so a pull request can be made for this branch.
    new_pr: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Snapshot {
    root: String,
    name: String,
    branch: Option<String>,
    /// The commit that is checked out.
    head: Option<String>,
    upstream: Option<String>,
    ahead: u32,
    behind: u32,
    has_remote: bool,
    changes: Vec<ChangeDto>,
    branches: Vec<BranchDto>,
    commits: Vec<CommitDto>,
    /// The account this repository is linked to.
    account_id: Option<String>,
    identity_name: Option<String>,
    identity_email: Option<String>,
    accounts: Vec<AccountDto>,
    /// Accounts that match the remote, for an unlinked repository.
    suggested: Vec<String>,
    /// A merge, rebase, cherry-pick or revert waiting on conflicts.
    operation: Option<manage::OperationDto>,
    stashes: Vec<manage::StashDto>,
    /// Files kept local (never committed).
    kept: Vec<KeptDto>,
}

/// Everything the UI needs, read in one go.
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
    /// The account the repository was linked to on opening, if that was needed.
    linked: Option<String>,
}

/// Opens a repository. A repository always belongs to an account: if it is not linked yet
/// (or linked to an account that no longer exists), Tak links it first, see
/// [`link_target`]. `requested` is the account the user asked for, `active` the
/// account currently shown in the top bar.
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
    // Local versions of kept files that were waiting, for example for a merge that was
    // finished in the terminal. What cannot go back stays saved and is in the list.
    let _ = repo.restore_kept();
    let Overview {
        status,
        branches,
        commits,
        settings,
        operation,
        stashes,
        kept,
    } = repo.overview(HISTORY_LIMIT)?;
    let rows = graph::layout(&commits);
    let remotes = settings.remotes;
    let account_id = settings.account_id;
    let suggested = suggested_ids(&accounts, account_id.as_deref(), &remotes);
    let operation = operation.map(manage::OperationDto::from);
    let stashes = stashes.into_iter().map(manage::StashDto::from).collect();
    let kept = kept
        .into_iter()
        .map(|k| KeptDto {
            path: k.path,
            changed: k.changed,
            waiting: k.waiting.map(|w| match w {
                Waiting::Operation => "operation",
                Waiting::NotHere => "nothere",
                Waiting::Blocked => "blocked",
            }),
        })
        .collect();
    let head = status.head.clone();
    let own_remotes: std::collections::HashSet<String> = branches
        .iter()
        .filter(|b| b.kind == BranchKind::Remote && !b.is_default)
        .map(|b| b.name.clone())
        .collect();
    let pr_remotes: std::collections::HashSet<&str> = remotes
        .iter()
        .filter(|(_, url)| tak::links::new_pull_request(url, "x", None).is_some())
        .map(|(name, _)| name.as_str())
        .collect();
    let root = repo.root().display().to_string();
    let name = repo
        .root()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.clone());

    Ok(Snapshot {
        operation,
        stashes,
        kept,
        root,
        name,
        branch: status.branch,
        head,
        upstream: status.upstream,
        ahead: status.ahead,
        behind: status.behind,
        has_remote: !remotes.is_empty(),
        changes: status.changes.into_iter().map(ChangeDto::from).collect(),
        branches: branches
            .into_iter()
            .map(|b| {
                let (tracking, ahead, behind) = match b.tracking {
                    Tracking::None => ("none", 0, 0),
                    Tracking::Gone => ("gone", 0, 0),
                    Tracking::Counts { ahead, behind } => ("counts", ahead, behind),
                };
                let own_remote = b.upstream.as_ref().is_some_and(|up| {
                    own_remotes.contains(up) && up.split_once('/').is_some_and(|(_, n)| n == b.name)
                });
                let new_pr = own_remote
                    && b.upstream
                        .as_ref()
                        .and_then(|up| up.split_once('/'))
                        .is_some_and(|(remote, _)| pr_remotes.contains(remote));
                BranchDto {
                    own_remote,
                    new_pr,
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
        identity_name: settings.user_name,
        identity_email: settings.user_email,
        accounts: accounts.iter().map(AccountDto::from).collect(),
        suggested,
    })
}

/// Only the local changes, for after staging: that leaves the branches and the history as
/// they are. With what the UI needs to see that nothing else happened in the meantime.
#[derive(Serialize)]
pub(crate) struct Changes {
    branch: Option<String>,
    head: Option<String>,
    upstream: Option<String>,
    ahead: u32,
    behind: u32,
    changes: Vec<ChangeDto>,
}

#[tauri::command(async)]
pub fn changes(path: String) -> CmdResult<Changes> {
    let status = open(&path)?.status()?;
    Ok(Changes {
        branch: status.branch,
        head: status.head,
        upstream: status.upstream,
        ahead: status.ahead,
        behind: status.behind,
        changes: status.changes.into_iter().map(ChangeDto::from).collect(),
    })
}

/// Lets the user pick a directory. `None` if the window was closed without a choice.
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

/// The repositories in a directory: the subdirectories with a `.git`, up to two levels deep.
/// Tak skips hidden directories and known build directories; inside a repository Tak does not look further.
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
    /// Set if pushing after a successful commit failed.
    push_error: Option<Notice>,
}

#[tauri::command(async)]
pub fn commit(
    app: tauri::AppHandle,
    path: String,
    message: String,
    push: bool,
) -> CmdResult<CommitResult> {
    crate::progress::with_progress(&app, || {
        let repo = open(&path)?;
        let id = repo.commit(&message).map_err(Notice::from)?;
        let short_id = id.chars().take(7).collect();
        // The commit is already there; a failed push must not hide that message.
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
    })
}

/// Fetches all remotes; returns the names of the ones that could not be reached.
#[tauri::command(async)]
pub fn fetch(app: tauri::AppHandle, path: String) -> CmdResult<Vec<String>> {
    crate::progress::with_progress(&app, || open(&path)?.fetch().map_err(Notice::from))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PullResult {
    /// "uptodate", "fastforwarded", "merged" or "conflicts"
    outcome: &'static str,
    commits: u32,
    ahead: u32,
    behind: u32,
    conflicts: Vec<String>,
}

#[tauri::command(async)]
pub fn pull(app: tauri::AppHandle, path: String) -> CmdResult<PullResult> {
    crate::progress::with_progress(&app, || {
        Ok(match open(&path)?.pull().map_err(Notice::from)? {
            PullOutcome::UpToDate => PullResult {
                outcome: "uptodate",
                commits: 0,
                ahead: 0,
                behind: 0,
                conflicts: Vec::new(),
            },
            PullOutcome::FastForwarded { commits } => PullResult {
                outcome: "fastforwarded",
                commits,
                ahead: 0,
                behind: 0,
                conflicts: Vec::new(),
            },
            PullOutcome::Merged { ahead, behind } => PullResult {
                outcome: "merged",
                commits: behind,
                ahead,
                behind,
                conflicts: Vec::new(),
            },
            PullOutcome::Conflicts(conflicts) => PullResult {
                outcome: "conflicts",
                commits: 0,
                ahead: 0,
                behind: 0,
                conflicts,
            },
        })
    })
}

/// Returns the name of the upstream if it was set by this push.
#[tauri::command(async)]
pub fn push(app: tauri::AppHandle, path: String) -> CmdResult<Option<String>> {
    crate::progress::with_progress(&app, || open(&path)?.push().map_err(Notice::from))
}

#[tauri::command(async)]
pub fn switch_branch(path: String, name: String) -> CmdResult<String> {
    open(&path)?.switch(&name).map_err(Notice::from)
}

/// The changes in one file, for the preview next to the file list.
#[tauri::command(async)]
pub fn file_diff(path: String, file: String) -> CmdResult<DiffDto> {
    Ok(diff_dto(open(&path)?.diff(&file)?))
}

/// Opens the page for a new pull request from a pushed branch into the default branch of its
/// remote. The address is made here, so the UI cannot open anything else with this.
#[tauri::command(async)]
pub fn open_new_pr(app: tauri::AppHandle, path: String, branch: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = new_pr_url(&open(&path)?, &branch)?.ok_or_else(|| {
        super::notice(
            "no_pr_page",
            "this branch is not on GitHub or Azure DevOps yet",
        )
    })?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| super::notice("open_failed", &e.to_string()))
}

fn new_pr_url(repo: &Repo, branch: &str) -> CmdResult<Option<String>> {
    let branches = repo.branches()?;
    let Some((remote, name)) = branches
        .iter()
        .find(|b| b.kind == BranchKind::Local && b.name == branch)
        .and_then(|b| b.upstream.as_deref())
        .and_then(|up| up.split_once('/'))
        .filter(|(_, name)| *name == branch)
    else {
        return Ok(None);
    };
    let prefix = format!("{remote}/");
    let mut defaults = branches
        .iter()
        .filter(|b| b.is_default)
        .filter_map(|b| b.name.strip_prefix(&prefix));
    // Only a certain default; with both main and master the page itself knows better.
    let base = defaults.next().filter(|_| defaults.next().is_none());
    Ok(repo
        .remote_urls()?
        .iter()
        .find(|(n, _)| n == remote)
        .and_then(|(_, url)| tak::links::new_pull_request(url, name, base)))
}

#[cfg(test)]
mod tests;
