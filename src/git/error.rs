//! Errors of the git layer and the reasons why Tak refuses an action.

use std::fmt;

#[derive(Debug)]
pub enum GitError {
    /// `git` could not be started (not installed or not in PATH).
    Spawn(std::io::Error),
    /// `git` ran, but returned a non-zero exit code.
    Failed {
        args: Vec<String>,
        code: Option<i32>,
        stderr: String,
        /// What git wrote to standard output; sometimes the actual answer is there.
        stdout: String,
    },
    /// The output of `git` had an unexpected shape.
    Parse(String),
    /// Tak does not perform the action, for example committing without staged files.
    Refused(Refusal),
}

/// Why Tak refuses an action. Each reason has a fixed code, so the
/// UI can show the message in the user's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoRemote,
    DetachedHead,
    NoUpstream,
    EmptyMessage,
    NothingStaged,
    UnresolvedConflicts,
    UnknownBranch(String),
    /// The directory name for a clone is empty or contains characters that are not allowed.
    CloneName(String),
    /// Something already exists at the clone location.
    CloneTarget(String),
    /// The address to clone is not an https or ssh address.
    CloneUrl,
    /// Not a valid commit id.
    BadCommit(String),
    /// Not a path inside the working tree.
    BadPath(String),
    /// The file is not in the repository, so there is nothing to keep local.
    NotTracked(String),
    /// The file has staged changes; those would be committed.
    StagedChanges(String),
    /// An empty or too long search query.
    BadQuery,
    /// Not a valid branch name.
    BadBranchName(String),
    /// A branch with this name already exists.
    BranchExists(String),
    /// The checked-out branch cannot be deleted.
    CurrentBranch(String),
    /// Not a valid remote name.
    BadRemoteName(String),
    /// A remote with this name already exists.
    RemoteExists(String),
    /// This remote does not exist.
    UnknownRemote(String),
    /// No merge, rebase, cherry-pick or revert is in progress.
    NoOperation,
    /// A merge, rebase, cherry-pick or revert is already in progress.
    OperationInProgress,
    /// Staging by line is not possible for this file (binary, renamed or too large).
    PartialNotPossible(String),
    /// The selected lines do not belong to a change.
    NothingSelected,
    /// The list of stashed changes has changed since it was shown.
    StashMoved,
    /// There is nothing to save or discard.
    NothingToSave,
    /// The choices do not match the conflicts in the file.
    ConflictChoices,
    /// The upstream has changed since the check; look again first.
    LeaseChanged,
    /// There is a merge commit among the commits being cleaned up.
    MergeInRange,
    /// The first commit of the repository cannot be included.
    RootCommit,
    /// The branch has changed since the plan was made.
    PlanStale,
    /// The plan is invalid: squashing without a commit below it, or missing commits.
    BadPlan,
    /// There are local changes; commit or stash them first.
    LocalChanges,
    /// The upstream has another name than the branch, for example `feature/x` that tracks
    /// `origin/main`. Tak does not change such a remote branch.
    OtherUpstream(String),
    /// The default branch of a remote is not renamed or deleted along with a local branch.
    DefaultBranch(String),
    /// The last commit is not the one the user chose to amend.
    AmendMoved,
    /// The versions of this file have different text encodings, or the text contains a
    /// character that the encoding of the file does not have.
    Encoding(String),
    /// A copy of this kept file could not be saved, so nothing was changed.
    KeepCopy(String),
}

impl Refusal {
    /// The variable part of the message, for example the name of the branch.
    /// Deliberately without `_`: a new reason must get an explicit choice here.
    pub fn arg(&self) -> Option<String> {
        match self {
            Refusal::UnknownBranch(value)
            | Refusal::CloneName(value)
            | Refusal::CloneTarget(value)
            | Refusal::BadCommit(value)
            | Refusal::BadPath(value)
            | Refusal::NotTracked(value)
            | Refusal::StagedChanges(value)
            | Refusal::BadBranchName(value)
            | Refusal::BranchExists(value)
            | Refusal::CurrentBranch(value)
            | Refusal::BadRemoteName(value)
            | Refusal::RemoteExists(value)
            | Refusal::UnknownRemote(value)
            | Refusal::PartialNotPossible(value)
            | Refusal::OtherUpstream(value)
            | Refusal::DefaultBranch(value)
            | Refusal::Encoding(value)
            | Refusal::KeepCopy(value) => Some(value.clone()),
            Refusal::NoRemote
            | Refusal::DetachedHead
            | Refusal::NoUpstream
            | Refusal::EmptyMessage
            | Refusal::NothingStaged
            | Refusal::UnresolvedConflicts
            | Refusal::CloneUrl
            | Refusal::BadQuery
            | Refusal::NoOperation
            | Refusal::OperationInProgress
            | Refusal::NothingSelected
            | Refusal::StashMoved
            | Refusal::NothingToSave
            | Refusal::ConflictChoices
            | Refusal::LeaseChanged
            | Refusal::MergeInRange
            | Refusal::RootCommit
            | Refusal::PlanStale
            | Refusal::BadPlan
            | Refusal::LocalChanges
            | Refusal::AmendMoved => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Refusal::NoRemote => "no_remote",
            Refusal::DetachedHead => "detached_head",
            Refusal::NoUpstream => "no_upstream",
            Refusal::EmptyMessage => "empty_message",
            Refusal::NothingStaged => "nothing_staged",
            Refusal::UnresolvedConflicts => "unresolved_conflicts",
            Refusal::UnknownBranch(_) => "unknown_branch",
            Refusal::CloneName(_) => "clone_name",
            Refusal::CloneTarget(_) => "clone_target",
            Refusal::CloneUrl => "clone_url",
            Refusal::BadCommit(_) => "bad_commit",
            Refusal::BadPath(_) => "bad_path",
            Refusal::NotTracked(_) => "not_tracked",
            Refusal::StagedChanges(_) => "staged_changes",
            Refusal::BadQuery => "bad_query",
            Refusal::BadBranchName(_) => "bad_branch_name",
            Refusal::BranchExists(_) => "branch_exists",
            Refusal::CurrentBranch(_) => "current_branch",
            Refusal::BadRemoteName(_) => "bad_remote_name",
            Refusal::RemoteExists(_) => "remote_exists",
            Refusal::UnknownRemote(_) => "unknown_remote",
            Refusal::NoOperation => "no_operation",
            Refusal::OperationInProgress => "operation_in_progress",
            Refusal::PartialNotPossible(_) => "partial_not_possible",
            Refusal::NothingSelected => "nothing_selected",
            Refusal::StashMoved => "stash_moved",
            Refusal::NothingToSave => "nothing_to_save",
            Refusal::ConflictChoices => "conflict_choices",
            Refusal::LeaseChanged => "lease_changed",
            Refusal::MergeInRange => "merge_in_range",
            Refusal::RootCommit => "root_commit",
            Refusal::PlanStale => "plan_stale",
            Refusal::BadPlan => "bad_plan",
            Refusal::LocalChanges => "local_changes",
            Refusal::OtherUpstream(_) => "other_upstream",
            Refusal::DefaultBranch(_) => "default_branch",
            Refusal::AmendMoved => "amend_moved",
            Refusal::Encoding(_) => "encoding",
            Refusal::KeepCopy(_) => "keep_copy",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoRemote => write!(f, "this repository has no remote"),
            Refusal::DetachedHead => write!(f, "HEAD is detached; switch to a branch first"),
            Refusal::NoUpstream => write!(f, "this branch has no upstream; push it first"),
            Refusal::EmptyMessage => write!(f, "the commit message is empty"),
            Refusal::NothingStaged => write!(f, "nothing is staged"),
            Refusal::UnresolvedConflicts => {
                write!(f, "there are unresolved conflicts; resolve them first")
            }
            Refusal::UnknownBranch(name) => write!(f, "branch does not exist: {name}"),
            Refusal::CloneName(name) => write!(f, "not a usable folder name: {name}"),
            Refusal::CloneTarget(path) => write!(f, "something already exists at {path}"),
            Refusal::CloneUrl => write!(f, "only https and ssh addresses can be cloned"),
            Refusal::BadCommit(rev) => write!(f, "not a commit id: {rev}"),
            Refusal::BadPath(path) => write!(f, "not a path inside the working tree: {path}"),
            Refusal::NotTracked(path) => write!(f, "this file is not in the repository: {path}"),
            Refusal::StagedChanges(path) => {
                write!(f, "unstage the changes in this file first: {path}")
            }
            Refusal::BadQuery => write!(f, "the search text is empty or too long"),
            Refusal::BadBranchName(n) => write!(f, "not a valid branch name: {n}"),
            Refusal::BranchExists(n) => write!(f, "a branch with this name already exists: {n}"),
            Refusal::CurrentBranch(n) => {
                write!(f, "{n} is checked out; switch to another branch first")
            }
            Refusal::BadRemoteName(n) => write!(f, "not a valid remote name: {n}"),
            Refusal::RemoteExists(n) => write!(f, "a remote with this name already exists: {n}"),
            Refusal::UnknownRemote(n) => write!(f, "unknown remote: {n}"),
            Refusal::NoOperation => {
                write!(f, "no merge, rebase, cherry-pick or revert is in progress")
            }
            Refusal::OperationInProgress => write!(
                f,
                "a merge, rebase, cherry-pick or revert is in progress; finish or abort it first"
            ),
            Refusal::PartialNotPossible(p) => {
                write!(f, "this file can only be staged as a whole: {p}")
            }
            Refusal::NothingSelected => write!(f, "no changed lines are selected"),
            Refusal::StashMoved => write!(f, "the list of stashes changed; look again"),
            Refusal::NothingToSave => write!(f, "there is nothing to save"),
            Refusal::ConflictChoices => {
                write!(f, "the choices do not match the conflicts in the file")
            }
            Refusal::LeaseChanged => write!(
                f,
                "the branch on the remote changed since the check; look again"
            ),
            Refusal::MergeInRange => write!(f, "there is a merge commit among these commits"),
            Refusal::RootCommit => {
                write!(f, "the first commit of the repository cannot be included")
            }
            Refusal::PlanStale => {
                write!(f, "the branch changed since the plan was made; look again")
            }
            Refusal::BadPlan => write!(f, "the plan does not match the commits"),
            Refusal::LocalChanges => {
                write!(f, "there are local changes; commit or stash them first")
            }
            Refusal::OtherUpstream(up) => write!(
                f,
                "the upstream {up} has another name than this branch, so Tak does not change it; publish the branch under its own name first"
            ),
            Refusal::DefaultBranch(up) => write!(
                f,
                "{up} is the default branch of the remote; Tak does not rename or delete it along with a local branch"
            ),
            Refusal::AmendMoved => write!(
                f,
                "the last commit is no longer the one you chose to amend; look again"
            ),
            Refusal::Encoding(p) => write!(
                f,
                "the text of {p} does not fit one encoding; take the whole file from one side"
            ),
            Refusal::KeepCopy(p) => write!(
                f,
                "no copy could be saved of {p}, which you keep local, so nothing was changed"
            ),
        }
    }
}

impl GitError {
    /// Fixed code of the error, for translation in the UI.
    pub fn code(&self) -> &'static str {
        match self {
            GitError::Spawn(_) => "git_missing",
            GitError::Failed { .. } => "git_failed",
            GitError::Parse(_) => "git_parse",
            GitError::Refused(r) => r.code(),
        }
    }

    /// The variable part of the message, for example the name of the branch.
    pub fn arg(&self) -> Option<String> {
        match self {
            GitError::Refused(reason) => reason.arg(),
            GitError::Spawn(_) | GitError::Failed { .. } | GitError::Parse(_) => None,
        }
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::Spawn(e) => write!(f, "could not start git: {e}"),
            GitError::Failed {
                args, code, stderr, ..
            } => {
                let code = code.map_or("none".to_string(), |c| c.to_string());
                write!(
                    f,
                    "git {} failed (exit code {code}): {}",
                    args.join(" "),
                    stderr.trim()
                )
            }
            GitError::Parse(msg) => write!(f, "unexpected output from git: {msg}"),
            GitError::Refused(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for GitError {}

pub type Result<T> = std::result::Result<T, GitError>;
