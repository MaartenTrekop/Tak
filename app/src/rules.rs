//! Commands for the rules of a repository.

use serde::{Deserialize, Serialize};
use tak::rules::{Action, Rule, RuleStore, Trigger};

use super::{filled, notice, open, CmdResult};

#[derive(Serialize, Deserialize)]
pub(crate) struct RuleDto {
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
pub(crate) struct StepDto {
    branch: String,
    code: &'static str,
    count: u32,
    files: Vec<String>,
    changed: bool,
    blocked: bool,
    /// Where a deleted branch was, to bring it back.
    tip: Option<String>,
}

#[tauri::command(async)]
pub fn rules_list(path: String) -> CmdResult<Vec<RuleDto>> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.list()?.into_iter().map(RuleDto::from).collect())
}

#[tauri::command(async)]
pub fn rule_save(path: String, rule: RuleDto) -> CmdResult<()> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.save(&rule.into_rule()?)?)
}

#[tauri::command(async)]
pub fn rule_remove(path: String, id: String) -> CmdResult<()> {
    let store = RuleStore::for_repo(&open(&path)?)?;
    Ok(store.remove(&id)?)
}

/// Runs a rule. With `apply = false` it is a dry run that changes nothing.
#[tauri::command(async)]
pub fn rule_run(
    app: tauri::AppHandle,
    path: String,
    id: String,
    apply: bool,
) -> CmdResult<Vec<StepDto>> {
    crate::progress::with_progress(&app, || {
        let repo = open(&path)?;
        let rule = RuleStore::for_repo(&repo)?.get(&id)?;
        let steps = tak::rules::evaluate(&repo, &rule, apply)?;
        Ok(steps
            .into_iter()
            .map(|s| StepDto {
                branch: s.branch,
                code: s.code,
                count: s.count,
                files: s.files,
                changed: s.changed,
                blocked: s.blocked,
                tip: s.tip,
            })
            .collect())
    })
}

/// Brings one local branch up to date with another, for example after dragging `main`
/// onto it. With `apply = false` it only tells what would happen.
#[tauri::command(async)]
pub fn branch_update(
    app: tauri::AppHandle,
    path: String,
    name: String,
    base: String,
    apply: bool,
) -> CmdResult<StepDto> {
    crate::progress::with_progress(&app, || {
        let s = tak::rules::update_branch(&open(&path)?, &name, &base, apply)?;
        Ok(StepDto {
            branch: s.branch,
            code: s.code,
            count: s.count,
            files: s.files,
            changed: s.changed,
            blocked: s.blocked,
            tip: s.tip,
        })
    })
}
