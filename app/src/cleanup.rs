//! Commits opschonen (interactieve rebase): de commits ophalen, het plan naspelen en
//! uitvoeren, en direct daarna ongedaan maken.

use serde::{Deserialize, Serialize};
use tak::git::{CleanupAction, CleanupResult, CleanupStep};

use super::{notice, open, CmdResult};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCommitDto {
    id: String,
    short_id: String,
    subject: String,
    message: String,
    author: String,
    time: i64,
    pushed: bool,
    fixup_of: Option<String>,
    squash: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupInfoDto {
    branch: String,
    base: String,
    tip: String,
    commits: Vec<CleanupCommitDto>,
    dirty: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepDto {
    id: String,
    /// "pick", "reword", "squash", "fixup" of "drop"
    action: String,
    message: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultCommitDto {
    subject: String,
    message: String,
    ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewDto {
    result: Vec<ResultCommitDto>,
    conflict_at: Option<String>,
    conflict_files: Vec<String>,
    same_files: bool,
    changed: bool,
    rewrites_pushed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyDto {
    conflicts: Vec<String>,
    old_tip: Option<String>,
    new_tip: Option<String>,
}

fn steps(list: Vec<StepDto>) -> CmdResult<Vec<CleanupStep>> {
    list.into_iter()
        .map(|s| {
            let action = match s.action.as_str() {
                "pick" => CleanupAction::Pick,
                "reword" => CleanupAction::Reword,
                "squash" => CleanupAction::Squash,
                "fixup" => CleanupAction::Fixup,
                "drop" => CleanupAction::Drop,
                _ => return Err(notice("bad_plan", "unknown action")),
            };
            Ok(CleanupStep {
                id: s.id,
                action,
                message: s.message,
            })
        })
        .collect()
}

#[tauri::command(async)]
pub fn cleanup_info(path: String, from: String) -> CmdResult<CleanupInfoDto> {
    let info = open(&path)?.cleanup_info(&from)?;
    Ok(CleanupInfoDto {
        branch: info.branch,
        base: info.base,
        tip: info.tip,
        dirty: info.dirty,
        commits: info
            .commits
            .into_iter()
            .map(|c| CleanupCommitDto {
                id: c.id,
                short_id: c.short_id,
                subject: c.subject,
                message: c.message,
                author: c.author,
                time: c.time,
                pushed: c.pushed,
                fixup_of: c.fixup_of,
                squash: c.squash,
            })
            .collect(),
    })
}

#[tauri::command(async)]
pub fn cleanup_preview(
    path: String,
    base: String,
    tip: String,
    steps: Vec<StepDto>,
) -> CmdResult<PreviewDto> {
    let p = open(&path)?.cleanup_preview(&base, &tip, &self::steps(steps)?)?;
    Ok(PreviewDto {
        result: p
            .result
            .into_iter()
            .map(|r| ResultCommitDto {
                subject: r.subject,
                message: r.message,
                ids: r.ids,
            })
            .collect(),
        conflict_at: p.conflict_at,
        conflict_files: p.conflict_files,
        same_files: p.same_files,
        changed: p.changed,
        rewrites_pushed: p.rewrites_pushed,
    })
}

#[tauri::command(async)]
pub fn cleanup_apply(
    path: String,
    base: String,
    tip: String,
    steps: Vec<StepDto>,
) -> CmdResult<ApplyDto> {
    Ok(
        match open(&path)?.cleanup_apply(&base, &tip, &self::steps(steps)?)? {
            CleanupResult::Done { old_tip, new_tip } => ApplyDto {
                conflicts: Vec::new(),
                old_tip: Some(old_tip),
                new_tip: Some(new_tip),
            },
            CleanupResult::Conflicts(conflicts) => ApplyDto {
                conflicts,
                old_tip: None,
                new_tip: None,
            },
        },
    )
}

#[tauri::command(async)]
pub fn cleanup_undo(path: String, old_tip: String, new_tip: String) -> CmdResult<()> {
    Ok(open(&path)?.cleanup_undo(&old_tip, &new_tip)?)
}

/// Waar opschonen standaard begint, of niets als er niets op te schonen is.
#[tauri::command(async)]
pub fn cleanup_default(path: String) -> CmdResult<Option<String>> {
    Ok(open(&path)?.cleanup_default_from()?)
}

/// Commit de gestagede wijzigingen als fixup voor een oudere commit.
#[tauri::command(async)]
pub fn commit_fixup(path: String, id: String) -> CmdResult<String> {
    Ok(open(&path)?.commit_fixup(&id)?)
}
