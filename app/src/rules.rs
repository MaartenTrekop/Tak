//! Commando's voor de regels van een repository.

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

/// Voert een regel uit. Met `apply = false` is het een droogloop die niets wijzigt.
#[tauri::command(async)]
pub fn rule_run(path: String, id: String, apply: bool) -> CmdResult<Vec<StepDto>> {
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
        })
        .collect())
}
