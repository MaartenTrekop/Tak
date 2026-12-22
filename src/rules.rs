//! Rules: update branches automatically, with a pre-check that changes nothing.
//!
//! Principles:
//! - a rule never does anything that requires a force push;
//! - on a conflict or a diverged branch the rule stops for that branch
//!   and nothing changes;
//! - a branch that is not checked out is updated without touching the working tree.
//!
//! Rules belong to a repository and live in `.git/tak-rules`, in git-config format.
//! So they never end up in a commit.

use std::fmt;
use std::path::PathBuf;

use crate::git::progress;
use crate::git::{
    absent_on, run_plain, Branch, BranchKind, GitError, Refusal, Repo, Tracking, TrialMerge,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Fast-forwards branches to their upstream.
    FastForward,
    /// Merges the base branch into the branches. No force push is needed for that.
    MergeBase,
    /// Deletes local branches whose upstream is gone and that are contained in the base.
    DeleteMerged,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::FastForward => "fast-forward",
            Action::MergeBase => "merge-base",
            Action::DeleteMerged => "delete-merged",
        }
    }

    pub fn parse(text: &str) -> Option<Action> {
        match text {
            "fast-forward" => Some(Action::FastForward),
            "merge-base" => Some(Action::MergeBase),
            "delete-merged" => Some(Action::DeleteMerged),
            _ => None,
        }
    }

    fn needs_base(self) -> bool {
        self != Action::FastForward
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Only when the user starts the rule.
    Manual,
    /// Every time after a fetch.
    AfterFetch,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::Manual => "manual",
            Trigger::AfterFetch => "after-fetch",
        }
    }

    pub fn parse(text: &str) -> Option<Trigger> {
        match text {
            "manual" => Some(Trigger::Manual),
            "after-fetch" => Some(Trigger::AfterFetch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Short name: lowercase letters, digits and dashes.
    pub id: String,
    pub name: String,
    pub action: Action,
    /// Which local branches the rule applies to; `*` matches any text, for example `feature/*`.
    pub pattern: String,
    /// The base branch for merging and cleanup, for example `main` or `origin/main`.
    pub base: Option<String>,
    pub trigger: Trigger,
    pub enabled: bool,
}

#[derive(Debug)]
pub enum RuleError {
    Git(GitError),
    Io(std::io::Error),
    /// A field of the rule is invalid; the text is the fixed code.
    Invalid(&'static str),
    Unknown(String),
}

impl RuleError {
    pub fn code(&self) -> &'static str {
        match self {
            RuleError::Git(e) => e.code(),
            RuleError::Io(_) => "rule_file",
            RuleError::Invalid(code) => code,
            RuleError::Unknown(_) => "rule_unknown",
        }
    }

    pub fn arg(&self) -> Option<String> {
        match self {
            RuleError::Git(e) => e.arg(),
            RuleError::Unknown(id) => Some(id.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::Git(e) => write!(f, "{e}"),
            RuleError::Io(e) => write!(f, "cannot reach the rules file: {e}"),
            RuleError::Invalid(code) => write!(
                f,
                "invalid rule: {}",
                match *code {
                    "rule_id" =>
                        "the short name may only contain lowercase letters, digits and dashes",
                    "rule_name" => "the name is empty or contains characters that are not allowed",
                    "rule_pattern" =>
                        "the branch pattern is empty or contains characters that are not allowed",
                    "rule_base" => "this action needs a base branch",
                    _ => "a field is invalid",
                }
            ),
            RuleError::Unknown(id) => write!(f, "unknown rule: {id}"),
        }
    }
}

impl std::error::Error for RuleError {}

impl From<GitError> for RuleError {
    fn from(e: GitError) -> Self {
        RuleError::Git(e)
    }
}

impl From<std::io::Error> for RuleError {
    fn from(e: std::io::Error) -> Self {
        RuleError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, RuleError>;

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Characters allowed in a branch name or pattern. A leading dash is not allowed,
/// so the value is never read as a git option.
fn valid_ref(text: &str, allow_star: bool) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c) || (allow_star && c == '*'))
}

impl Rule {
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.id) {
            return Err(RuleError::Invalid("rule_id"));
        }
        if self.name.trim().is_empty()
            || self.name.starts_with('-')
            || self.name.contains(['\n', '\r', '\0'])
        {
            return Err(RuleError::Invalid("rule_name"));
        }
        if !valid_ref(&self.pattern, true) {
            return Err(RuleError::Invalid("rule_pattern"));
        }
        match &self.base {
            Some(base) if valid_ref(base, false) => Ok(()),
            None if !self.action.needs_base() => Ok(()),
            _ => Err(RuleError::Invalid("rule_base")),
        }
    }
}

/// Matches `*` in the pattern against any text, including slashes.
pub fn matches(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some((b'*', rest)) => (0..=n.len()).any(|i| go(rest, &n[i..])),
            Some((c, rest)) => n
                .split_first()
                .is_some_and(|(d, tail)| c == d && go(rest, tail)),
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

/// The stored rules of one repository.
#[derive(Debug, Clone)]
pub struct RuleStore {
    file: PathBuf,
}

impl RuleStore {
    pub fn at(file: impl Into<PathBuf>) -> RuleStore {
        RuleStore { file: file.into() }
    }

    /// The rules file in the `.git` directory of this repository.
    pub fn for_repo(repo: &Repo) -> Result<RuleStore> {
        Ok(RuleStore::at(repo.common_dir()?.join("tak-rules")))
    }

    fn file_arg(&self) -> Result<&str> {
        self.file
            .to_str()
            .ok_or(RuleError::Invalid("rule_file_path"))
    }

    pub fn list(&self) -> Result<Vec<Rule>> {
        if !self.file.exists() {
            return Ok(Vec::new());
        }
        let out = run_plain(&["config", "--file", self.file_arg()?, "--null", "--list"])?;
        let mut rules: Vec<Rule> = Vec::new();
        for record in out.split('\0').filter(|r| !r.is_empty()) {
            let (key, value) = record.split_once('\n').unwrap_or((record, ""));
            let Some(rest) = key.strip_prefix("rule.") else {
                continue;
            };
            let Some((id, var)) = rest.rsplit_once('.') else {
                continue;
            };
            let index = match rules.iter().position(|r| r.id == id) {
                Some(i) => i,
                None => {
                    rules.push(Rule {
                        id: id.to_string(),
                        name: String::new(),
                        action: Action::FastForward,
                        pattern: String::new(),
                        base: None,
                        trigger: Trigger::Manual,
                        enabled: true,
                    });
                    rules.len() - 1
                }
            };
            let rule = &mut rules[index];
            match var {
                "name" => rule.name = value.to_string(),
                "action" => rule.action = Action::parse(value).unwrap_or(Action::FastForward),
                "pattern" => rule.pattern = value.to_string(),
                "base" => rule.base = Some(value.to_string()),
                "trigger" => rule.trigger = Trigger::parse(value).unwrap_or(Trigger::Manual),
                "enabled" => rule.enabled = value != "false",
                _ => {}
            }
        }
        Ok(rules)
    }

    pub fn get(&self, id: &str) -> Result<Rule> {
        self.list()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| RuleError::Unknown(id.to_string()))
    }

    /// Adds a rule or overwrites the rule with the same short name.
    pub fn save(&self, rule: &Rule) -> Result<()> {
        rule.validate()?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = self.file_arg()?;
        let key = |var: &str| format!("rule.{}.{var}", rule.id);
        let set = |var: &str, value: &str| {
            run_plain(&["config", "--file", file, &key(var), value]).map(drop)
        };
        set("name", &rule.name)?;
        set("action", rule.action.as_str())?;
        set("pattern", &rule.pattern)?;
        match &rule.base {
            Some(base) => set("base", base)?,
            None => absent_on(
                5,
                run_plain(&["config", "--file", file, "--unset", &key("base")]),
            )
            .map(drop)?,
        }
        set("trigger", rule.trigger.as_str())?;
        set("enabled", if rule.enabled { "true" } else { "false" })?;
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.get(id)?;
        let section = format!("rule.{id}");
        run_plain(&[
            "config",
            "--file",
            self.file_arg()?,
            "--remove-section",
            &section,
        ])?;
        Ok(())
    }
}

/// What a rule did or would do for one branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub branch: String,
    /// Fixed code of the outcome, for example `would_fast_forward` or `conflict`.
    pub code: &'static str,
    /// Number of commits involved.
    pub count: u32,
    /// The conflicting files in case of a conflict; for `in_worktree` that other folder.
    pub files: Vec<String>,
    /// Something actually changed.
    pub changed: bool,
    /// The rule stopped for this branch and the user has to act.
    pub blocked: bool,
    /// For a deleted branch the commit it pointed to, to bring it back.
    pub tip: Option<String>,
}

fn step(branch: &str, code: &'static str) -> Step {
    Step {
        branch: branch.to_string(),
        code,
        count: 0,
        files: Vec::new(),
        changed: false,
        blocked: false,
        tip: None,
    }
}

/// Moves a branch that is not checked out to a new commit, only if it is still where we thought.
fn move_branch(repo: &Repo, branch: &Branch, new: &str, reason: &str) -> Result<()> {
    Ok(repo.move_branch(&branch.name, new, &branch.tip, reason)?)
}

/// A branch that another worktree has checked out stays as it is: moving it would leave
/// that folder with the old files, which then look like changes that undo the update.
fn in_worktree(branch: &Branch) -> Option<Step> {
    branch.worktree.as_ref().map(|folder| Step {
        files: vec![folder.clone()],
        blocked: true,
        ..step(&branch.name, "in_worktree")
    })
}

fn fast_forward(
    repo: &Repo,
    branch: &Branch,
    target: &str,
    behind: u32,
    apply: bool,
) -> Result<Step> {
    if let Some(s) = in_worktree(branch) {
        return Ok(s);
    }
    if !apply {
        return Ok(Step {
            count: behind,
            ..step(&branch.name, "would_fast_forward")
        });
    }
    if branch.is_head {
        // git refuses this itself if a local change is in the way; then nothing changes.
        if !repo.fast_forward_head(target)? {
            return Ok(Step {
                blocked: true,
                ..step(&branch.name, "dirty_worktree")
            });
        }
    } else {
        move_branch(repo, branch, &repo.commit_id(target)?, "tak: fast-forward")?;
    }
    Ok(Step {
        count: behind,
        changed: true,
        ..step(&branch.name, "fast_forwarded")
    })
}

/// Tells the progress sink which branch the rule is working on now.
fn report_branch(name: &str, base: Option<&str>, apply: bool) {
    match (apply, base) {
        (false, _) => progress::step("Checking {name}", &[("name", name)]),
        (true, Some(base)) => progress::step(
            "Updating {name} with {base}",
            &[("name", name), ("base", base)],
        ),
        (true, None) => progress::step("Updating {name}", &[("name", name)]),
    }
}

fn run_fast_forward(repo: &Repo, branches: &[&Branch], apply: bool) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for branch in branches {
        report_branch(&branch.name, None, apply);
        let s = match (&branch.upstream, &branch.tracking) {
            (_, Tracking::None) | (None, _) => step(&branch.name, "no_upstream"),
            (_, Tracking::Gone) => step(&branch.name, "upstream_gone"),
            (_, Tracking::Counts { behind: 0, .. }) => step(&branch.name, "up_to_date"),
            (_, Tracking::Counts { ahead, behind }) if *ahead > 0 => Step {
                count: *behind,
                blocked: true,
                ..step(&branch.name, "diverged")
            },
            (Some(upstream), Tracking::Counts { behind, .. }) => {
                fast_forward(repo, branch, upstream, *behind, apply)?
            }
        };
        steps.push(s);
    }
    Ok(steps)
}

fn run_merge_base(repo: &Repo, branches: &[&Branch], base: &str, apply: bool) -> Result<Vec<Step>> {
    let base_tip = repo.commit_id(base)?;
    let mut steps = Vec::new();
    for branch in branches.iter().filter(|b| b.name != base) {
        let name = branch.name.as_str();
        report_branch(name, Some(base), apply);
        let behind = repo.count_commits(&format!("{name}..{base}"))?;
        if behind == 0 {
            steps.push(step(name, "up_to_date"));
            continue;
        }
        // The branch has nothing of its own: a fast-forward is enough, no merge commit needed.
        if repo.count_commits(&format!("{base}..{name}"))? == 0 {
            steps.push(fast_forward(repo, branch, base, behind, apply)?);
            continue;
        }
        if let Some(s) = in_worktree(branch) {
            steps.push(s);
            continue;
        }
        // Trial merge in memory: does not touch the branch or the working tree.
        let tree = match repo.trial_merge(name, base)? {
            TrialMerge::Clean { tree } => tree,
            TrialMerge::Conflicts(files) => {
                steps.push(Step {
                    count: behind,
                    files,
                    blocked: true,
                    ..step(name, "conflict")
                });
                continue;
            }
        };
        if !apply {
            steps.push(Step {
                count: behind,
                ..step(name, "would_merge")
            });
            continue;
        }
        let message = format!("Merge {base} into {name}");
        if branch.is_head {
            if repo.has_tracked_changes()? {
                steps.push(Step {
                    blocked: true,
                    ..step(name, "dirty_worktree")
                });
                continue;
            }
            repo.merge_into_head(base, &message)?;
        } else {
            let commit = repo.commit_tree(&tree, &[&branch.tip, &base_tip], &message)?;
            move_branch(repo, branch, &commit, "tak: merge base")?;
        }
        steps.push(Step {
            count: behind,
            changed: true,
            ..step(name, "merged")
        });
    }
    Ok(steps)
}

fn run_delete_merged(
    repo: &Repo,
    branches: &[&Branch],
    base: &str,
    apply: bool,
) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for branch in branches
        .iter()
        .filter(|b| b.name != base && b.tracking == Tracking::Gone)
    {
        let name = branch.name.as_str();
        report_branch(name, None, apply);
        if branch.is_head {
            steps.push(step(name, "is_current"));
            continue;
        }
        let squashed = if repo.is_ancestor(name, base)? {
            false
        } else if repo.is_squashed_into(name, base)? {
            true
        } else {
            steps.push(step(name, "not_merged"));
            continue;
        };
        if let Some(s) = in_worktree(branch) {
            steps.push(s);
        } else if !apply {
            let code = if squashed {
                "would_delete_squashed"
            } else {
                "would_delete"
            };
            steps.push(step(name, code));
        } else {
            // Via the git layer, with the same checks as deleting in the UI.
            let tip = repo.delete_branch(name, false)?;
            steps.push(Step {
                changed: true,
                tip: Some(tip),
                ..step(
                    name,
                    if squashed {
                        "deleted_squashed"
                    } else {
                        "deleted"
                    },
                )
            });
        }
    }
    Ok(steps)
}

/// Runs a rule. With `apply = false` it is a dry run: the outcome says what
/// would happen and nothing changes.
pub fn evaluate(repo: &Repo, rule: &Rule, apply: bool) -> Result<Vec<Step>> {
    rule.validate()?;
    let all = repo.branches()?;
    let branches: Vec<&Branch> = all
        .iter()
        .filter(|b| b.kind == BranchKind::Local && matches(&rule.pattern, &b.name))
        .collect();
    let base = rule.base.as_deref().unwrap_or("");
    if rule.action.needs_base() && !all.iter().any(|b| b.name == base) {
        return Ok(vec![Step {
            blocked: true,
            ..step(base, "base_missing")
        }]);
    }
    match rule.action {
        Action::FastForward => run_fast_forward(repo, &branches, apply),
        Action::MergeBase => run_merge_base(repo, &branches, base, apply),
        Action::DeleteMerged => run_delete_merged(repo, &branches, base, apply),
    }
}

/// Brings one local branch up to date with `base`, the way the "merge base" rule does it:
/// a fast-forward when the branch has nothing of its own, otherwise a merge commit.
/// It never stops halfway: with expected conflicts nothing changes and the step says
/// which files. A branch that is not checked out is updated without touching the
/// working tree. With `apply = false` it only tells what would happen.
pub fn update_branch(repo: &Repo, name: &str, base: &str, apply: bool) -> Result<Step> {
    let all = repo.branches()?;
    let branch = all
        .iter()
        .find(|b| b.kind == BranchKind::Local && b.name == name)
        .ok_or_else(|| GitError::Refused(Refusal::UnknownBranch(name.to_string())))?;
    if !all.iter().any(|b| b.name == base) {
        return Err(GitError::Refused(Refusal::UnknownBranch(base.to_string())).into());
    }
    if base == name {
        return Ok(step(name, "up_to_date"));
    }
    Ok(run_merge_base(repo, &[branch], base, apply)?
        .pop()
        .unwrap_or_else(|| step(name, "up_to_date")))
}

#[cfg(test)]
mod tests;
