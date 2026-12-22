//! The git layer: the only place where `git` is run.
//!
//! Every command runs without a shell (arguments are passed as separate values),
//! without interactive prompts and with a fixed language, so the output
//! can be parsed reliably.

mod branches;
mod cleanup;
mod clone;
mod diff;
mod encoding;
mod error;
pub mod graph;
mod inspect;
mod keep;
mod log;
mod manage;
mod overview;
mod patch;
pub mod progress;
mod refs;
mod run;
mod status;
mod write;

pub use branches::{Branch, BranchKind, Tracking};
pub use cleanup::{
    CleanupAction, CleanupCommit, CleanupInfo, CleanupPreview, CleanupResult, CleanupStep,
    ResultCommit,
};
pub use diff::{DiffLine, FileDiff, LineKind};
pub use inspect::{
    Blame, BlameCommit, BlameLine, CommitDetails, FileChange, FileCommit, FileStatus, SearchField,
};
pub use keep::{KeptFile, Waiting};
pub use log::Commit;
pub use manage::{
    ConflictFile, ConflictSegment, DeleteCheck, LastCommit, MergeCheck, Operation, OperationKind,
    Origin, Outcome, PushState, RemoveCheck, ResetCheck, ResetMode, Side, StashEntry, StashScope,
    ThreeWayPart,
};
pub use overview::{Overview, Settings};
pub use refs::TrialMerge;
pub use status::{Change, ChangeKind, Status};
pub use write::PullOutcome;

use std::path::{Path, PathBuf};

use clone::clone_url_allowed;
pub use clone::{clone, clone_with_env};
pub use error::{GitError, Refusal, Result};
pub(crate) use run::{absent_on, run_env_input, run_input, run_plain};
use run::{run_bytes_in, run_in};

/// An opened repository. Only keeps the path; every call reads the current state.
#[derive(Debug, Clone)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// Opens the repository that contains `path`. Fails if `path` is not a git repository.
    pub fn open(path: impl AsRef<Path>) -> Result<Repo> {
        let out = run_in(path.as_ref(), &["rev-parse", "--show-toplevel"])?;
        let root = out.trim_end_matches(['\n', '\r']);
        if root.is_empty() {
            return Err(GitError::Parse("empty path from rev-parse".into()));
        }
        Ok(Repo {
            root: PathBuf::from(root),
        })
    }

    /// The root directory of the working tree.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Local changes plus the state of the current branch.
    pub fn status(&self) -> Result<Status> {
        // --no-optional-locks: reading in the background must not get in the way
        // of a git command the user is running.
        let out = self.run(&[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--untracked-files=all",
            "--branch",
            "-z",
        ])?;
        status::parse(&out)
    }

    /// All local and remote branches.
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let out = self.run(&[
            "for-each-ref",
            branches::FORMAT,
            "refs/heads",
            "refs/remotes",
        ])?;
        let mut branches = branches::parse(&out)?;
        // A worktree whose folder is gone no longer has anything checked out.
        for b in &mut branches {
            b.worktree.take_if(|w| !Path::new(w).is_dir());
        }
        Ok(branches)
    }

    /// The last `limit` commits across all branches, newest first.
    pub fn log(&self, limit: usize) -> Result<Vec<Commit>> {
        let n = format!("-n{limit}");
        let out = self.run(&[
            "log",
            "--date-order",
            log::FORMAT,
            &n,
            "--branches",
            "--remotes",
            "HEAD",
            "--",
        ]);
        match out {
            Ok(out) => log::parse(&out),
            // A repository without commits has no HEAD yet: that is an empty history, not an error.
            Err(GitError::Failed { .. }) if self.is_unborn() => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Remotes with their URL, for example `("origin", "git@github.com:user/repo.git")`.
    pub fn remote_urls(&self) -> Result<Vec<(String, String)>> {
        let out = absent_on(
            1,
            self.run(&["config", "--local", "--get-regexp", r"^remote\..*\.url$"]),
        )?;
        let mut remotes = Vec::new();
        for line in out.unwrap_or_default().lines() {
            let Some((key, url)) = line.split_once(' ') else {
                continue;
            };
            let Some(name) = key
                .strip_prefix("remote.")
                .and_then(|k| k.strip_suffix(".url"))
            else {
                continue;
            };
            remotes.push((name.to_string(), url.to_string()));
        }
        Ok(remotes)
    }

    /// The changes in one file compared to the last commit, staged and
    /// unstaged together. A new file git does not know yet shows up as fully added.
    pub fn diff(&self, path: &str) -> Result<FileDiff> {
        // Only paths inside the working tree: no absolute path and no step up.
        let relative = Path::new(path);
        if !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Ok(FileDiff::default());
        }
        let status = self.status()?;
        let change = status.changes.iter().find(|c| c.path == path);
        let untracked =
            change.is_some_and(|c| c.staged.is_none() && c.unstaged == Some(ChangeKind::Untracked));
        if untracked {
            return Ok(std::fs::read(self.root.join(relative))
                .map(|bytes| diff::from_new_file(&bytes))
                .unwrap_or_default());
        }
        let against = if self.is_unborn() { "--cached" } else { "HEAD" };
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-M",
            against,
            "--",
        ];
        // For a rename the old path belongs to it, otherwise it looks like a new file.
        if let Some(original) = change.and_then(|c| c.original_path.as_deref()) {
            args.push(original);
        }
        args.push(path);
        Ok(diff::parse_bytes(&self.run_bytes(&args)?))
    }

    /// Runs git and also returns the output on a non-zero exit code, for commands
    /// where the code is an answer (for example "there are conflicts").
    pub(crate) fn run_status(&self, args: &[&str]) -> Result<(i32, String)> {
        match self.run(args) {
            Ok(out) => Ok((0, out)),
            Err(GitError::Failed {
                code: Some(code),
                stdout,
                ..
            }) => Ok((code, stdout)),
            Err(e) => Err(e),
        }
    }

    fn is_unborn(&self) -> bool {
        self.run(&["rev-parse", "--verify", "--quiet", "HEAD"])
            .is_err()
    }

    pub(crate) fn run(&self, args: &[&str]) -> Result<String> {
        run_in(&self.root, args)
    }

    pub(crate) fn run_bytes(&self, args: &[&str]) -> Result<Vec<u8>> {
        run_bytes_in(&self.root, args)
    }
}
