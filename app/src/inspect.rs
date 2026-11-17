//! Alleen lezen: commitdetails, zoeken in de historie, bestandshistorie en blame.

use serde::Serialize;
use tak::git::{FileStatus, SearchField};

use super::{diff_dto, open, CmdResult, CommitDto, DiffDto};

/// Hoeveel zoekresultaten of bestandscommits er maximaal komen.
const LIMIT: usize = 300;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChangeDto {
    /// "added", "modified", "deleted", "renamed", "copied" of "typechanged"
    status: &'static str,
    path: String,
    old_path: Option<String>,
    /// `None` bij een binair bestand.
    added: Option<u32>,
    removed: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetailsDto {
    id: String,
    short_id: String,
    parents: Vec<String>,
    author: String,
    email: String,
    time: i64,
    committer: String,
    commit_time: i64,
    subject: String,
    body: String,
    branches: Vec<String>,
    tags: Vec<String>,
    is_head: bool,
    files: Vec<FileChangeDto>,
}

fn status_name(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Added => "added",
        FileStatus::Modified => "modified",
        FileStatus::Deleted => "deleted",
        FileStatus::Renamed => "renamed",
        FileStatus::Copied => "copied",
        FileStatus::TypeChanged => "typechanged",
    }
}

/// Alles over één commit, met de gewijzigde bestanden.
#[tauri::command(async)]
pub fn commit_details(path: String, id: String) -> CmdResult<CommitDetailsDto> {
    let d = open(&path)?.commit_details(&id)?;
    Ok(CommitDetailsDto {
        short_id: d.id.chars().take(7).collect(),
        id: d.id,
        parents: d.parents,
        author: d.author,
        email: d.email,
        time: d.time,
        committer: d.committer,
        commit_time: d.commit_time,
        subject: d.subject,
        body: d.body,
        branches: d.branches,
        tags: d.tags,
        is_head: d.is_head,
        files: d
            .files
            .into_iter()
            .map(|f| FileChangeDto {
                status: status_name(f.status),
                path: f.path,
                old_path: f.old_path,
                added: f.added,
                removed: f.removed,
            })
            .collect(),
    })
}

/// De wijzigingen in één bestand van een commit.
#[tauri::command(async)]
pub fn commit_diff(
    path: String,
    id: String,
    file: String,
    old_path: Option<String>,
) -> CmdResult<DiffDto> {
    Ok(diff_dto(open(&path)?.commit_diff(
        &id,
        &file,
        old_path.as_deref(),
    )?))
}

/// Een commit uit een zoekresultaat of bestandshistorie: zonder graph, één punt per rij.
fn flat(c: tak::git::Commit) -> CommitDto {
    CommitDto {
        short_id: c.short_id().to_string(),
        id: c.id,
        author: c.author,
        time: c.time,
        branches: c.branches,
        tags: c.tags,
        is_head: c.is_head,
        subject: c.subject,
        lane: 0,
        joins: Vec::new(),
        through: Vec::new(),
        parent_lanes: Vec::new(),
    }
}

/// Zoekt in de historie. `field` is "all", "message", "author" of "file".
#[tauri::command(async)]
pub fn history_search(
    path: String,
    query: String,
    field: String,
    all_branches: bool,
) -> CmdResult<Vec<CommitDto>> {
    let field = match field.as_str() {
        "message" => SearchField::Message,
        "author" => SearchField::Author,
        "file" => SearchField::File,
        _ => SearchField::All,
    };
    Ok(open(&path)?
        .search(&query, field, all_branches, LIMIT)?
        .into_iter()
        .map(flat)
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCommitDto {
    commit: CommitDto,
    path: String,
    old_path: Option<String>,
    added: Option<u32>,
    removed: Option<u32>,
}

/// De commits die een bestand veranderden, ook van voor een hernoeming.
#[tauri::command(async)]
pub fn file_history(path: String, file: String) -> CmdResult<Vec<FileCommitDto>> {
    Ok(open(&path)?
        .file_history(&file, LIMIT)?
        .into_iter()
        .map(|h| FileCommitDto {
            commit: flat(h.commit),
            path: h.path,
            old_path: h.old_path,
            added: h.added,
            removed: h.removed,
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameCommitDto {
    id: String,
    short_id: String,
    author: String,
    time: i64,
    summary: String,
    uncommitted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLineDto {
    commit: String,
    line: u32,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameDto {
    lines: Vec<BlameLineDto>,
    commits: Vec<BlameCommitDto>,
    truncated: bool,
}

/// Per regel van een bestand de commit die hem het laatst veranderde.
#[tauri::command(async)]
pub fn blame(path: String, file: String) -> CmdResult<BlameDto> {
    let b = open(&path)?.blame(&file)?;
    Ok(BlameDto {
        lines: b
            .lines
            .into_iter()
            .map(|l| BlameLineDto {
                commit: l.commit,
                line: l.line,
                text: l.text,
            })
            .collect(),
        commits: b
            .commits
            .into_iter()
            .map(|c| BlameCommitDto {
                short_id: c.id.chars().take(7).collect(),
                id: c.id,
                author: c.author,
                time: c.time,
                summary: c.summary,
                uncommitted: c.uncommitted,
            })
            .collect(),
        truncated: b.truncated,
    })
}
