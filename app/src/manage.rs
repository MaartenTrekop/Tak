//! Commands that change the repository: branches, remotes, stash, discard,
//! staging by line, amend, force push with lease, reset, cherry-pick, revert, merge,
//! rebase, conflicts and removing a repository. Every risky action has its
//! own check that the UI shows first.

use serde::Serialize;
use tak::git::{
    Commit, ConflictSegment, Operation, OperationKind, Origin, Outcome, Repo, ResetMode, Side,
    StashEntry, StashScope, ThreeWayPart,
};

use super::{diff_dto, notice, open, CmdResult, CommitDto, DiffDto, Notice};

fn flat(c: Commit) -> CommitDto {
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

/// How an action ended: empty means done, otherwise the files with conflicts.
#[derive(Serialize)]
pub struct OutcomeDto {
    conflicts: Vec<String>,
}

impl From<Outcome> for OutcomeDto {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Done => OutcomeDto {
                conflicts: Vec::new(),
            },
            Outcome::Conflicts(conflicts) => OutcomeDto { conflicts },
        }
    }
}

// ------------------------------------------------------------- For the snapshot

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationDto {
    /// "merge", "rebase", "cherrypick" or "revert"
    kind: &'static str,
    conflicts: Vec<String>,
    step: Option<u32>,
    steps: Option<u32>,
    message: String,
}

impl From<Operation> for OperationDto {
    fn from(op: Operation) -> Self {
        OperationDto {
            kind: match op.kind {
                OperationKind::Merge => "merge",
                OperationKind::Rebase => "rebase",
                OperationKind::CherryPick => "cherrypick",
                OperationKind::Revert => "revert",
            },
            conflicts: op.conflicts,
            step: op.step.map(|s| s.0),
            steps: op.step.map(|s| s.1),
            message: op.message,
        }
    }
}

#[derive(Serialize)]
pub struct StashDto {
    index: usize,
    id: String,
    time: i64,
    message: String,
}

impl From<StashEntry> for StashDto {
    fn from(s: StashEntry) -> Self {
        StashDto {
            index: s.index,
            id: s.id,
            time: s.time,
            message: s.message,
        }
    }
}

/// The action in progress and the stashed changes, for the snapshot.
pub fn extras(repo: &Repo) -> CmdResult<(Option<OperationDto>, Vec<StashDto>)> {
    let op = repo.operation()?.map(OperationDto::from);
    let stashes = repo.stashes()?.into_iter().map(StashDto::from).collect();
    Ok((op, stashes))
}

// ------------------------------------------------------------- Branches

/// Creates a branch; with `publish` also on the remote. Returns the upstream if there is one.
#[tauri::command(async)]
pub fn branch_create(
    app: tauri::AppHandle,
    path: String,
    name: String,
    start: String,
    checkout: bool,
    publish: bool,
) -> CmdResult<Option<String>> {
    crate::progress::with_progress(&app, || {
        let repo = open(&path)?;
        repo.create_branch(&name, &start, checkout)?;
        Ok(if publish {
            Some(repo.publish_branch(&name)?)
        } else {
            None
        })
    })
}

/// Publishes an existing local branch to the remote and sets the upstream.
#[tauri::command(async)]
pub fn branch_publish(app: tauri::AppHandle, path: String, name: String) -> CmdResult<String> {
    crate::progress::with_progress(&app, || Ok(open(&path)?.publish_branch(&name)?))
}

#[tauri::command(async)]
pub fn branch_rename(
    app: tauri::AppHandle,
    path: String,
    old: String,
    new: String,
    on_remote: bool,
) -> CmdResult<()> {
    crate::progress::with_progress(&app, || {
        Ok(open(&path)?.rename_branch(&old, &new, on_remote)?)
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteCheckDto {
    only_here: Vec<CommitDto>,
    is_current: bool,
    upstream: Option<String>,
}

#[tauri::command(async)]
pub fn branch_delete_check(path: String, name: String) -> CmdResult<DeleteCheckDto> {
    let c = open(&path)?.delete_check(&name)?;
    Ok(DeleteCheckDto {
        only_here: c.only_here.into_iter().map(flat).collect(),
        is_current: c.is_current,
        upstream: c.upstream,
    })
}

/// Deletes a branch and returns the commit it pointed to (to restore it).
#[tauri::command(async)]
pub fn branch_delete(
    app: tauri::AppHandle,
    path: String,
    name: String,
    on_remote: bool,
) -> CmdResult<String> {
    crate::progress::with_progress(&app, || Ok(open(&path)?.delete_branch(&name, on_remote)?))
}

#[tauri::command(async)]
pub fn remote_branch_delete(app: tauri::AppHandle, path: String, name: String) -> CmdResult<()> {
    crate::progress::with_progress(&app, || Ok(open(&path)?.delete_remote_branch(&name)?))
}

// ------------------------------------------------------------- Remotes

#[derive(Serialize)]
pub struct RemoteDto {
    name: String,
    url: String,
}

#[tauri::command(async)]
pub fn remotes_list(path: String) -> CmdResult<Vec<RemoteDto>> {
    Ok(open(&path)?
        .remote_urls()?
        .into_iter()
        .map(|(name, url)| RemoteDto { name, url })
        .collect())
}

#[tauri::command(async)]
pub fn remote_add(path: String, name: String, url: String) -> CmdResult<()> {
    Ok(open(&path)?.add_remote(name.trim(), url.trim())?)
}

#[tauri::command(async)]
pub fn remote_set_url(path: String, name: String, url: String) -> CmdResult<()> {
    Ok(open(&path)?.set_remote_url(&name, url.trim())?)
}

#[tauri::command(async)]
pub fn remote_rename(path: String, old: String, new: String) -> CmdResult<()> {
    Ok(open(&path)?.rename_remote(&old, new.trim())?)
}

#[tauri::command(async)]
pub fn remote_remove(path: String, name: String) -> CmdResult<()> {
    Ok(open(&path)?.remove_remote(&name)?)
}

// ------------------------------------------------------------- Force push and amend

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushStateDto {
    ahead: u32,
    behind: u32,
    needs_force: bool,
    overwritten: Vec<CommitDto>,
    expected: Option<String>,
    upstream: Option<String>,
    /// Set if the upstream has another name: where the branch goes under its own name.
    publish_as: Option<String>,
}

#[tauri::command(async)]
pub fn push_state(path: String) -> CmdResult<PushStateDto> {
    let s = open(&path)?.push_state()?;
    Ok(PushStateDto {
        ahead: s.ahead,
        behind: s.behind,
        needs_force: s.needs_force,
        overwritten: s.overwritten.into_iter().map(flat).collect(),
        expected: s.expected,
        upstream: s.upstream,
        publish_as: s.publish_as,
    })
}

#[tauri::command(async)]
pub fn push_force(app: tauri::AppHandle, path: String, expected: String) -> CmdResult<()> {
    crate::progress::with_progress(&app, || Ok(open(&path)?.push_force_with_lease(&expected)?))
}

#[derive(Serialize)]
pub struct LastCommitDto {
    id: String,
    message: String,
    pushed: bool,
}

#[tauri::command(async)]
pub fn last_commit(path: String) -> CmdResult<LastCommitDto> {
    let last = open(&path)?.last_commit()?;
    Ok(LastCommitDto {
        id: last.id,
        message: last.message,
        pushed: last.pushed,
    })
}

/// Amends the last commit, if that is still `expected`; returns the new short hash.
#[tauri::command(async)]
pub fn amend(path: String, message: String, expected: String) -> CmdResult<String> {
    let id = open(&path)?.amend(&message, &expected)?;
    Ok(id.chars().take(7).collect())
}

// ------------------------------------------------------------- Stash and discard

#[tauri::command(async)]
pub fn stash_push(
    path: String,
    message: String,
    include_untracked: bool,
    keep_index: bool,
    staged_only: Option<bool>,
) -> CmdResult<bool> {
    let scope = if staged_only.unwrap_or(false) {
        StashScope::Staged
    } else {
        StashScope::All {
            include_untracked,
            keep_index,
        }
    };
    Ok(open(&path)?.stash_push(&message, scope)?)
}

#[tauri::command(async)]
pub fn stash_pop(path: String, index: usize, id: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.stash_pop(index, &id)?.into())
}

#[tauri::command(async)]
pub fn stash_drop(path: String, index: usize, id: String) -> CmdResult<()> {
    Ok(open(&path)?.stash_drop(index, &id)?)
}

/// Keeps the local changes of a file out of every commit.
#[tauri::command(async)]
pub fn keep_local(path: String, file: String) -> CmdResult<()> {
    Ok(open(&path)?.keep_local(&file)?)
}

/// Lets a kept file take part in commits again.
#[tauri::command(async)]
pub fn stop_keeping_local(path: String, file: String) -> CmdResult<()> {
    Ok(open(&path)?.stop_keeping_local(&file)?)
}

/// Shows the saved local version of a kept file in the file manager.
#[tauri::command(async)]
pub fn kept_copy_show(app: tauri::AppHandle, path: String, file: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let copy = open(&path)?.kept_copy(&file)?;
    app.opener()
        .reveal_item_in_dir(copy)
        .map_err(|e| notice("open_failed", &e.to_string()))
}

/// Throws the saved local version of a kept file away.
#[tauri::command(async)]
pub fn kept_copy_drop(path: String, file: String) -> CmdResult<()> {
    Ok(open(&path)?.drop_kept_copy(&file)?)
}

#[tauri::command(async)]
pub fn discard(path: String, files: Vec<String>) -> CmdResult<()> {
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    Ok(open(&path)?.discard(&files)?)
}

#[tauri::command(async)]
pub fn discard_all(path: String) -> CmdResult<()> {
    Ok(open(&path)?.discard_all()?)
}

// ------------------------------------------------------------- By line

#[tauri::command(async)]
pub fn diff_view(path: String, file: String, staged: bool) -> CmdResult<DiffDto> {
    Ok(diff_dto(open(&path)?.diff_view(&file, staged)?))
}

#[tauri::command(async)]
pub fn stage_lines(path: String, file: String, lines: Vec<usize>) -> CmdResult<()> {
    Ok(open(&path)?.stage_lines(&file, &lines)?)
}

#[tauri::command(async)]
pub fn unstage_lines(path: String, file: String, lines: Vec<usize>) -> CmdResult<()> {
    Ok(open(&path)?.unstage_lines(&file, &lines)?)
}

#[tauri::command(async)]
pub fn discard_lines(path: String, file: String, lines: Vec<usize>) -> CmdResult<()> {
    Ok(open(&path)?.discard_lines(&file, &lines)?)
}

// ------------------------------------------------------------- Reset, cherry-pick and revert

#[derive(Serialize)]
pub struct ResetCheckDto {
    removed: Vec<CommitDto>,
    pushed: u32,
    dirty: bool,
}

#[tauri::command(async)]
pub fn reset_check(path: String, target: String) -> CmdResult<ResetCheckDto> {
    let c = open(&path)?.reset_check(&target)?;
    Ok(ResetCheckDto {
        removed: c.removed.into_iter().map(flat).collect(),
        pushed: c.pushed,
        dirty: c.dirty,
    })
}

/// `mode` is "soft", "mixed" or "hard".
#[tauri::command(async)]
pub fn reset(path: String, target: String, mode: String) -> CmdResult<()> {
    let mode = match mode.as_str() {
        "soft" => ResetMode::Soft,
        "hard" => ResetMode::Hard,
        "mixed" => ResetMode::Mixed,
        _ => return Err(notice("bad_mode", "unknown reset mode")),
    };
    Ok(open(&path)?.reset(&target, mode)?)
}

#[tauri::command(async)]
pub fn pick_check(path: String, id: String, revert: bool) -> CmdResult<Vec<String>> {
    Ok(open(&path)?.pick_check(&id, revert)?)
}

#[tauri::command(async)]
pub fn cherry_pick(path: String, id: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.cherry_pick(&id)?.into())
}

#[tauri::command(async)]
pub fn revert(path: String, id: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.revert(&id)?.into())
}

// ------------------------------------------------------------- Merge, rebase and conflicts

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeCheckDto {
    incoming: u32,
    outgoing: u32,
    outgoing_pushed: u32,
    conflicts: Vec<String>,
    dirty: bool,
    fast_forward: bool,
}

#[tauri::command(async)]
pub fn merge_check(path: String, other: String) -> CmdResult<MergeCheckDto> {
    let c = open(&path)?.merge_check(&other)?;
    Ok(MergeCheckDto {
        incoming: c.incoming,
        outgoing: c.outgoing,
        outgoing_pushed: c.outgoing_pushed,
        conflicts: c.conflicts,
        dirty: c.dirty,
        fast_forward: c.fast_forward,
    })
}

#[tauri::command(async)]
pub fn merge(path: String, other: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.merge(&other)?.into())
}

#[tauri::command(async)]
pub fn rebase(path: String, onto: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.rebase(&onto)?.into())
}

#[tauri::command(async)]
pub fn op_continue(path: String) -> CmdResult<OutcomeDto> {
    Ok(open(&path)?.continue_operation()?.into())
}

#[tauri::command(async)]
pub fn op_abort(path: String) -> CmdResult<()> {
    Ok(open(&path)?.abort_operation()?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentDto {
    /// "text" or "conflict"
    kind: &'static str,
    text: String,
    ours: String,
    base: Option<String>,
    theirs: String,
    ours_label: String,
    theirs_label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFileDto {
    path: String,
    segments: Vec<SegmentDto>,
    /// Base (A), ours (B) and theirs (C) lined up; `None` when a side is missing or binary.
    three_way: Option<Vec<PartDto>>,
    has_ours: bool,
    has_theirs: bool,
    /// The versions have different text encodings: only a whole version can be chosen.
    mixed_encoding: bool,
}

/// A piece of the three-way view. Lines keep their line endings.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartDto {
    /// "same", "auto" or "conflict".
    kind: &'static str,
    /// For "auto": "ours", "theirs" or "both".
    from: &'static str,
    base: Vec<String>,
    ours: Vec<String>,
    theirs: Vec<String>,
}

fn part_dto(part: ThreeWayPart) -> PartDto {
    match part {
        ThreeWayPart::Same(lines) => PartDto {
            kind: "same",
            from: "",
            base: lines.clone(),
            ours: lines.clone(),
            theirs: lines,
        },
        ThreeWayPart::Auto { from, base, lines } => {
            let (from, ours, theirs) = match from {
                Origin::Ours => ("ours", lines, base.clone()),
                Origin::Theirs => ("theirs", base.clone(), lines),
                Origin::Both => ("both", lines.clone(), lines),
            };
            PartDto {
                kind: "auto",
                from,
                base,
                ours,
                theirs,
            }
        }
        ThreeWayPart::Conflict { base, ours, theirs } => PartDto {
            kind: "conflict",
            from: "",
            base,
            ours,
            theirs,
        },
    }
}

#[tauri::command(async)]
pub fn conflict_file(path: String, file: String) -> CmdResult<ConflictFileDto> {
    let f = open(&path)?.conflict_file(&file)?;
    Ok(ConflictFileDto {
        path: f.path,
        segments: f
            .segments
            .into_iter()
            .map(|s| match s {
                ConflictSegment::Text(text) => SegmentDto {
                    kind: "text",
                    text,
                    ours: String::new(),
                    base: None,
                    theirs: String::new(),
                    ours_label: String::new(),
                    theirs_label: String::new(),
                },
                ConflictSegment::Conflict {
                    ours,
                    base,
                    theirs,
                    ours_label,
                    theirs_label,
                } => SegmentDto {
                    kind: "conflict",
                    text: String::new(),
                    ours,
                    base,
                    theirs,
                    ours_label,
                    theirs_label,
                },
            })
            .collect(),
        three_way: f
            .three_way
            .map(|parts| parts.into_iter().map(part_dto).collect()),
        has_ours: f.has_ours,
        has_theirs: f.has_theirs,
        mixed_encoding: f.mixed_encoding,
    })
}

fn side(name: &str) -> CmdResult<Side> {
    match name {
        "ours" => Ok(Side::Ours),
        "theirs" => Ok(Side::Theirs),
        "both" => Ok(Side::Both),
        _ => Err(notice("conflict_choices", "unknown choice")),
    }
}

#[tauri::command(async)]
pub fn resolve_blocks(path: String, file: String, choices: Vec<String>) -> CmdResult<()> {
    let choices = choices
        .iter()
        .map(|c| side(c))
        .collect::<CmdResult<Vec<Side>>>()?;
    Ok(open(&path)?.resolve_blocks(&file, &choices)?)
}

#[tauri::command(async)]
pub fn resolve_text(path: String, file: String, content: String) -> CmdResult<()> {
    Ok(open(&path)?.resolve_text(&file, &content)?)
}

#[tauri::command(async)]
pub fn resolve_side(path: String, file: String, choice: String) -> CmdResult<()> {
    Ok(open(&path)?.resolve_side(&file, side(&choice)?)?)
}

// ------------------------------------------------------------- Removing a repository

#[derive(Serialize)]
pub struct UnpushedDto {
    branch: String,
    count: u32,
}

#[derive(Serialize)]
pub struct RemoveCheckDto {
    changes: usize,
    unpushed: Vec<UnpushedDto>,
    stashes: usize,
}

#[tauri::command(async)]
pub fn repo_remove_check(path: String) -> CmdResult<RemoveCheckDto> {
    let c = open(&path)?.remove_check()?;
    Ok(RemoveCheckDto {
        changes: c.changes,
        unpushed: c
            .unpushed
            .into_iter()
            .map(|(branch, count)| UnpushedDto { branch, count })
            .collect(),
        stashes: c.stashes,
    })
}

/// Moves the whole repository directory to the trash. Never deletes permanently.
#[tauri::command(async)]
pub fn repo_trash(path: String) -> CmdResult<()> {
    let root = open(&path)?.root().to_path_buf();
    trash::delete(&root).map_err(|e| Notice {
        code: "trash_failed".into(),
        message: format!("could not move the folder to the trash: {e}"),
        arg: Some(e.to_string()),
    })
}

#[cfg(test)]
mod tests;
