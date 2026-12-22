//! Actions that change something: fetch, pull, push, stage, commit and switch branch.
//!
//! Principles:
//! - never force-push;
//! - pull fast-forwards when it can; with diverged history it merges the upstream
//!   into the branch with a merge commit (like Fork), and stops on conflicts;
//! - file names go to git literally, without wildcards.

use super::{BranchKind, GitError, Outcome, Refusal, Repo, Result};

/// What a pull did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PullOutcome {
    /// There was nothing new on the upstream.
    UpToDate,
    /// The branch was fast-forwarded by this number of commits.
    FastForwarded { commits: u32 },
    /// Local and remote had diverged; the upstream was merged in with a merge commit.
    Merged { ahead: u32, behind: u32 },
    /// Local and remote had diverged and merging the upstream stopped on conflicts
    /// in these files. The merge waits to be resolved, continued or aborted.
    Conflicts(Vec<String>),
}

/// Whether git says it could not fetch this remote: `could not fetch old`, or
/// `could not fetch 'old' (exit code: 128)` when fetching in parallel.
fn failed_remote(stderr: &str, name: &str) -> bool {
    stderr.lines().any(|line| {
        line.to_lowercase()
            .find("could not fetch ")
            .and_then(|at| line.get(at + "could not fetch ".len()..))
            .and_then(|rest| rest.split_whitespace().next())
            .is_some_and(|word| word.trim_matches('\'') == name)
    })
}

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

/// Builds `git --literal-pathspecs <command> -- <paths>`: every path is exactly one file,
/// even if the name contains an asterisk or a colon.
fn with_paths<'a>(command: &[&'a str], paths: &'a [&'a str]) -> Vec<&'a str> {
    let mut args = vec!["--literal-pathspecs"];
    args.extend_from_slice(command);
    args.push("--");
    args.extend_from_slice(paths);
    args
}

impl Repo {
    fn default_remote(&self) -> Result<String> {
        let remotes = self.remote_urls()?;
        remotes
            .iter()
            .find(|(name, _)| name == "origin")
            .or_else(|| remotes.first())
            .map(|(name, _)| name.clone())
            .ok_or_else(|| refused(Refusal::NoRemote))
    }

    /// Fetches all remotes and prunes references to deleted remote branches.
    /// Does not change any local branch and does not touch the working tree.
    ///
    /// One remote that cannot be reached does not stop the others. Returns the names of
    /// the remotes that failed; an error only if none could be fetched.
    pub fn fetch(&self) -> Result<Vec<String>> {
        self.default_remote()?;
        match self.run(&["fetch", "--all", "--prune", "--quiet"]) {
            Ok(_) => Ok(Vec::new()),
            Err(e) => {
                let GitError::Failed { stderr, .. } = &e else {
                    return Err(e);
                };
                let remotes = self.remote_urls()?;
                let failed: Vec<String> = remotes
                    .iter()
                    .map(|(name, _)| name.clone())
                    .filter(|name| failed_remote(stderr, name))
                    .collect();
                if failed.is_empty() || failed.len() == remotes.len() {
                    Err(e)
                } else {
                    Ok(failed)
                }
            }
        }
    }

    /// Fetches only the remote the branch follows, for a pull: another remote that cannot be
    /// reached has nothing to do with it.
    fn fetch_upstream(&self, branch: &str) -> Result<()> {
        let remote = self.run(&["config", "--get", &format!("branch.{branch}.remote")])?;
        // "." means that it follows another local branch.
        if remote.trim() != "." {
            self.run(&["fetch", "--prune", "--quiet", remote.trim()])?;
        }
        Ok(())
    }

    /// Fetches and brings the current branch up to date with its upstream: a fast-forward
    /// when possible, otherwise a merge commit (`git merge --no-edit <upstream>`).
    pub fn pull(&self) -> Result<PullOutcome> {
        let before = self.status()?;
        let branch = before
            .branch
            .ok_or_else(|| refused(Refusal::DetachedHead))?;
        let upstream = before
            .upstream
            .ok_or_else(|| refused(Refusal::NoUpstream))?;
        self.no_operation()?;
        self.fetch_upstream(&branch)?;
        let status = self.status()?;
        match (status.ahead, status.behind) {
            (_, 0) => Ok(PullOutcome::UpToDate),
            (0, commits) => {
                self.keeping_local(|| self.run(&["merge", "--ff-only", "--quiet", &upstream]))?;
                Ok(PullOutcome::FastForwarded { commits })
            }
            (ahead, behind) => {
                let merge = ["-c", "core.editor=true", "merge", "--no-edit", &upstream];
                match self.keeping_local(|| self.with_conflicts(&merge))? {
                    Outcome::Done => Ok(PullOutcome::Merged { ahead, behind }),
                    Outcome::Conflicts(files) => Ok(PullOutcome::Conflicts(files)),
                }
            }
        }
    }

    /// Pushes the current branch, never with force. If the branch has no upstream yet,
    /// one is set; its name is returned. Refused if the upstream has another name: the
    /// branch is then published under its own name first ([`Repo::publish_branch`]).
    pub fn push(&self) -> Result<Option<String>> {
        let status = self.status()?;
        let branch = status
            .branch
            .ok_or_else(|| refused(Refusal::DetachedHead))?;
        if let Some(other) = self.other_upstream(&branch) {
            return Err(refused(Refusal::OtherUpstream(other)));
        }
        if status.upstream.is_some() {
            self.run(&["push", "--quiet"])?;
            return Ok(None);
        }
        let remote = self.default_remote()?;
        self.run(&["push", "--quiet", "--set-upstream", &remote, &branch])?;
        Ok(Some(format!("{remote}/{branch}")))
    }

    /// Stages exactly these files (`git add`).
    pub fn stage(&self, paths: &[&str]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        self.run(&with_paths(&["add"], paths))?;
        Ok(())
    }

    /// Stages all changes, including new and deleted files.
    pub fn stage_all(&self) -> Result<()> {
        self.run(&["add", "--all"])?;
        Ok(())
    }

    /// Removes these files from the index. The changes in the working tree stay.
    pub fn unstage(&self, paths: &[&str]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        self.run(&with_paths(&["reset", "--quiet"], paths))?;
        Ok(())
    }

    /// Removes everything from the index. The changes in the working tree stay.
    pub fn unstage_all(&self) -> Result<()> {
        self.run(&["reset", "--quiet"])?;
        Ok(())
    }

    /// Commits what is staged and returns the hash.
    pub fn commit(&self, message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(refused(Refusal::EmptyMessage));
        }
        let status = self.status()?;
        if status.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        if !status.changes.iter().any(|c| c.staged.is_some()) {
            return Err(refused(Refusal::NothingStaged));
        }
        self.run(&["commit", "--quiet", "-m", message])?;
        let id = self.run(&["rev-parse", "HEAD"])?;
        Ok(id.trim().to_string())
    }

    /// Switches to a branch. A remote branch (`origin/x`) is checked out as
    /// local branch `x` tracking the remote; if `x` already exists, it switches to that.
    /// Returns the name of the local branch.
    pub fn switch(&self, name: &str) -> Result<String> {
        let branches = self.branches()?;
        let branch = branches
            .iter()
            .find(|b| b.name == name)
            .ok_or_else(|| GitError::Refused(Refusal::UnknownBranch(name.to_string())))?;
        match branch.kind {
            BranchKind::Local => {
                self.keeping_local(|| self.run(&["switch", "--quiet", name]))?;
                Ok(name.to_string())
            }
            BranchKind::Remote => {
                let local = name.split_once('/').map_or(name, |(_, rest)| rest);
                if branches
                    .iter()
                    .any(|b| b.kind == BranchKind::Local && b.name == local)
                {
                    self.keeping_local(|| self.run(&["switch", "--quiet", local]))?;
                } else {
                    self.keeping_local(|| self.run(&["switch", "--quiet", "--track", name]))?;
                }
                Ok(local.to_string())
            }
        }
    }
}
