//! Building blocks for work on branches that do not need to be checked out: counting,
//! trial merges in the object database and moving a branch with a check on
//! where it was. The rules (`crate::rules`) use these instead of calling
//! git themselves.

use std::path::PathBuf;

use super::{ChangeKind, GitError, Repo, Result};

/// The outcome of a merge that was only simulated in the object database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialMerge {
    /// No conflicts; `tree` is the tree of the result.
    Clean { tree: String },
    /// These files would conflict.
    Conflicts(Vec<String>),
}

impl Repo {
    /// The shared `.git` directory, also from a worktree.
    pub fn common_dir(&self) -> Result<PathBuf> {
        let dir = self.run(&["rev-parse", "--git-common-dir"])?;
        let dir = PathBuf::from(dir.trim_end_matches(['\n', '\r']));
        Ok(if dir.is_absolute() {
            dir
        } else {
            self.root().join(dir)
        })
    }

    /// The number of commits in `range`, for example `main..feature`.
    pub fn count_commits(&self, range: &str) -> Result<u32> {
        let out = self.run(&["rev-list", "--count", range, "--"])?;
        out.trim()
            .parse()
            .map_err(|_| GitError::Parse(format!("unreadable count: {out:?}")))
    }

    /// The commit id `rev` points to.
    pub fn commit_id(&self, rev: &str) -> Result<String> {
        let spec = format!("{rev}^{{commit}}");
        Ok(self
            .run(&["rev-parse", "--verify", "--quiet", &spec])?
            .trim()
            .to_string())
    }

    /// Is `ancestor` already in the history of `of`?
    pub fn is_ancestor(&self, ancestor: &str, of: &str) -> Result<bool> {
        let (code, _) = self.run_status(&["merge-base", "--is-ancestor", ancestor, of])?;
        match code {
            0 => Ok(true),
            1 => Ok(false),
            _ => Err(GitError::Parse(format!(
                "merge-base --is-ancestor gave code {code}"
            ))),
        }
    }

    /// Does the working tree have changes in files git knows (new files do not count)?
    pub fn has_tracked_changes(&self) -> Result<bool> {
        Ok(self.status()?.changes.iter().any(|c| {
            c.conflicted
                || c.staged.is_some()
                || c.unstaged.is_some_and(|k| k != ChangeKind::Untracked)
        }))
    }

    /// Simulates merging `theirs` into `ours` without touching a branch or the working tree.
    pub fn trial_merge(&self, ours: &str, theirs: &str) -> Result<TrialMerge> {
        self.trial_merge_with(&[ours, theirs])
    }

    /// Whether everything `branch` changed is already in `base`, although its commits are not:
    /// the branch was squashed or rebased into it. Merging it would then change nothing.
    /// When `base` has changed the same lines since, this says no: rather too careful.
    pub fn is_squashed_into(&self, branch: &str, base: &str) -> Result<bool> {
        let (code, fork) = self.run_status(&["merge-base", branch, base])?;
        // Without a common history, or without changes of its own, there is nothing to say.
        if code != 0 || self.tree_of(fork.trim())? == self.tree_of(branch)? {
            return Ok(false);
        }
        Ok(match self.trial_merge(base, branch)? {
            TrialMerge::Clean { tree } => tree == self.tree_of(base)?,
            TrialMerge::Conflicts(_) => false,
        })
    }

    /// Like [`Repo::trial_merge`], with custom arguments for `git merge-tree` (for example `--merge-base`).
    pub(crate) fn trial_merge_with(&self, args: &[&str]) -> Result<TrialMerge> {
        let mut all = vec!["merge-tree", "--write-tree", "--name-only", "--no-messages"];
        all.extend_from_slice(args);
        let (code, out) = self.run_status(&all)?;
        let mut lines = out.lines();
        let tree = lines.next().unwrap_or("").to_string();
        match code {
            0 if !tree.is_empty() => Ok(TrialMerge::Clean { tree }),
            1 => Ok(TrialMerge::Conflicts(
                lines
                    .take_while(|l| !l.is_empty())
                    .map(String::from)
                    .collect(),
            )),
            _ => Err(GitError::Failed {
                args: all.iter().map(|a| a.to_string()).collect(),
                code: Some(code),
                stderr: String::new(),
                stdout: out,
            }),
        }
    }

    /// Creates a commit from `tree` with these parents, without moving a branch.
    pub fn commit_tree(&self, tree: &str, parents: &[&str], message: &str) -> Result<String> {
        let mut args = vec!["commit-tree", tree];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        args.extend(["-m", message]);
        Ok(self.run(&args)?.trim().to_string())
    }

    /// Sets branch `name` to `new`, only if it still points to `expected`.
    pub fn move_branch(&self, name: &str, new: &str, expected: &str, reason: &str) -> Result<()> {
        let reference = format!("refs/heads/{name}");
        self.run(&["update-ref", "-m", reason, &reference, new, expected])?;
        Ok(())
    }

    /// Fast-forwards the checked-out branch to `target`. `false` if git refuses,
    /// for example because a local change is in the way; then nothing has changed.
    pub fn fast_forward_head(&self, target: &str) -> Result<bool> {
        Ok(self
            .keeping_local(|| self.run(&["merge", "--ff-only", "--quiet", target]))
            .is_ok())
    }

    /// Merges `other` into the checked-out branch with this message. If it fails,
    /// the merge is aborted so the working tree stays as it was.
    pub fn merge_into_head(&self, other: &str, message: &str) -> Result<()> {
        self.keeping_local(|| {
            if let Err(e) = self.run(&["merge", "--no-edit", "--quiet", "-m", message, other]) {
                let _ = self.run(&["merge", "--abort"]);
                return Err(e);
            }
            Ok(())
        })
    }
}
