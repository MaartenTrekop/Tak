//! Actions that change the repository, with a check beforehand where possible:
//! branches, remotes, stash, discard, amend, force push with lease,
//! reset, cherry-pick, revert, merge, rebase and resolving conflicts.
//!
//! Principles:
//! - every name, commit id and path is validated before it goes to git;
//! - discard and a hard reset first keep a copy in the stashed changes;
//! - force push only with a lease on the state the user has seen;
//! - never an editor: messages are passed in or reused.

use std::path::Path;

use super::inspect::{check_path, check_rev};
use super::{clone_url_allowed, log, BranchKind, Commit, GitError, Refusal, Repo, Result};

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

/// How an action that can cause conflicts ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// There are conflicts in these files; the action waits to be resolved, continued or aborted.
    Conflicts(Vec<String>),
}

/// What happens when a branch is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteCheck {
    /// Commits that exist only on this branch (not on another branch or remote).
    pub only_here: Vec<Commit>,
    pub is_current: bool,
    /// The upstream, for example `origin/feature/x`.
    pub upstream: Option<String>,
}

/// The state of the current branch compared to its upstream, for pushing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushState {
    pub ahead: u32,
    pub behind: u32,
    /// Local and remote have diverged: pushing is only possible with force.
    pub needs_force: bool,
    /// The commits on the remote that disappear with a force push.
    pub overwritten: Vec<Commit>,
    /// The state of the upstream the user saw; the lease for force pushing.
    pub expected: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// What a reset removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetCheck {
    /// Commits that are no longer on the branch after the reset.
    pub removed: Vec<Commit>,
    /// How many of them are already pushed (then a force push is needed afterwards).
    pub pushed: u32,
    /// There are local changes.
    pub dirty: bool,
}

/// What a merge or rebase with another branch does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeCheck {
    /// Commits from the other branch that are not included yet.
    pub incoming: u32,
    /// Own commits the other branch does not have (a rebase rewrites them).
    pub outgoing: u32,
    /// How many own commits are already pushed.
    pub outgoing_pushed: u32,
    /// Files where conflicts are expected.
    pub conflicts: Vec<String>,
    pub dirty: bool,
    /// A fast-forward is enough (no own commits).
    pub fast_forward: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

/// A merge, rebase, cherry-pick or revert waiting on conflicts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub kind: OperationKind,
    /// Files that still have conflicts.
    pub conflicts: Vec<String>,
    /// For a rebase: at which commit (1-based) and how many in total.
    pub step: Option<(u32, u32)>,
    /// The first line of the message git prepares, for example "Merge branch 'main'".
    pub message: String,
}

/// A piece of a file with conflicts: plain text or a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictSegment {
    Text(String),
    Conflict {
        ours: String,
        base: Option<String>,
        theirs: String,
        ours_label: String,
        theirs_label: String,
    },
}

/// Where an automatically taken change comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Ours,
    Theirs,
    /// Both sides made the same change.
    Both,
}

/// A piece of the three-way view: base (A), ours (B) and theirs (C) lined up.
/// Lines keep their line endings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreeWayPart {
    /// The same in all three versions.
    Same(Vec<String>),
    /// Changed on one side only, or the same way on both: taken over without asking.
    Auto {
        from: Origin,
        base: Vec<String>,
        lines: Vec<String>,
    },
    /// Changed differently on both sides: the user chooses.
    Conflict {
        base: Vec<String>,
        ours: Vec<String>,
        theirs: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictFile {
    pub path: String,
    /// Empty if the file has no text conflict (for example deleted on one side).
    pub segments: Vec<ConflictSegment>,
    /// The three-way view, built from the versions in the index (base, ours,
    /// theirs). `None` when a side is missing or the file is binary.
    pub three_way: Option<Vec<ThreeWayPart>>,
    /// Which versions exist: our own (`ours`) and the incoming one (`theirs`).
    pub has_ours: bool,
    pub has_theirs: bool,
}

/// Which side of a conflict is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
    Both,
}

/// A stashed set of changes.
/// What [`Repo::stash_push`] puts aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashScope {
    /// All changes; the working tree is clean afterwards. `keep_index` also leaves the staged
    /// changes in place (and still saves them).
    All {
        include_untracked: bool,
        keep_index: bool,
    },
    /// Only what is staged (`git stash push --staged`); the rest stays.
    Staged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashEntry {
    pub index: usize,
    pub id: String,
    pub time: i64,
    /// For example "On main: WIP status" or "WIP on main: a41c9e2 …".
    pub message: String,
}

/// What could get lost if a repository disappears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveCheck {
    /// Number of files with local changes.
    pub changes: usize,
    /// Per local branch the number of commits that exist nowhere else.
    pub unpushed: Vec<(String, u32)>,
    /// Number of stashes.
    pub stashes: usize,
}

/// A name for a branch: not an option, no spaces, and approved by git itself.
fn check_branch_name(repo: &Repo, name: &str) -> Result<()> {
    let bad = name.is_empty()
        || name.len() > 200
        || name.starts_with('-')
        || name.chars().any(|c| c.is_whitespace() || c.is_control());
    if bad || repo.run(&["check-ref-format", "--branch", name]).is_err() {
        return Err(refused(Refusal::BadBranchName(name.to_string())));
    }
    Ok(())
}

fn check_remote_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name.len() <= 100
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(())
    } else {
        Err(refused(Refusal::BadRemoteName(name.to_string())))
    }
}

fn count(out: &str) -> u32 {
    out.trim().parse().unwrap_or(0)
}

mod branches;
mod conflicts;
mod history;
mod merge;
mod push;
mod stash;
#[cfg(test)]
mod tests;

#[cfg(test)]
use conflicts::{parse_conflicts, three_way};

impl Repo {
    fn log_of(&self, args: &[&str]) -> Result<Vec<Commit>> {
        let mut all = vec!["log", log::FORMAT, "-n200"];
        all.extend_from_slice(args);
        all.push("--");
        log::parse(&self.run(&all)?)
    }

    fn local_branch_exists(&self, name: &str) -> Result<bool> {
        Ok(self
            .branches()?
            .iter()
            .any(|b| b.kind == BranchKind::Local && b.name == name))
    }

    /// A starting point: an existing branch (local or remote), HEAD or a commit id.
    fn check_start(&self, start: &str) -> Result<()> {
        if start == "HEAD" || self.branches()?.iter().any(|b| b.name == start) {
            return Ok(());
        }
        check_rev(start)
    }

    fn upstream_of(&self, branch: &str) -> Option<String> {
        self.run(&[
            "rev-parse",
            "--abbrev-ref",
            &format!("{branch}@{{upstream}}"),
        ])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    }

    /// Remote and branch name on the remote for the upstream of a local branch.
    fn upstream_parts(&self, branch: &str) -> Option<(String, String)> {
        let remote = self
            .run(&["config", "--get", &format!("branch.{branch}.remote")])
            .ok()?;
        let merge = self
            .run(&["config", "--get", &format!("branch.{branch}.merge")])
            .ok()?;
        let name = merge.trim().strip_prefix("refs/heads/")?.to_string();
        Some((remote.trim().to_string(), name))
    }

    pub(super) fn current_branch(&self) -> Result<String> {
        self.status()?
            .branch
            .ok_or_else(|| refused(Refusal::DetachedHead))
    }
}
