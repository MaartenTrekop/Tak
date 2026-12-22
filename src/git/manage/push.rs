//! Force push with lease and amending the last commit.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Force push

    /// How the current branch relates to its upstream, and what a force push would overwrite.
    pub fn push_state(&self) -> Result<PushState> {
        let status = self.status()?;
        let Some(branch) = status.branch else {
            return Err(refused(Refusal::DetachedHead));
        };
        if let Some(other) = self.other_upstream(&branch) {
            return Ok(PushState {
                ahead: status.ahead,
                behind: status.behind,
                needs_force: false,
                overwritten: Vec::new(),
                expected: None,
                upstream: Some(other),
                publish_as: Some(format!("{}/{branch}", self.publish_remote(&branch)?)),
            });
        }
        let Some(upstream) = status.upstream else {
            return Ok(PushState {
                ahead: status.ahead,
                behind: 0,
                needs_force: false,
                overwritten: Vec::new(),
                expected: None,
                upstream: None,
                publish_as: None,
            });
        };
        let expected = self.run(&["rev-parse", &upstream])?.trim().to_string();
        let needs_force = status.ahead > 0 && status.behind > 0;
        let overwritten = if needs_force {
            self.log_of(&[&expected, "--not", "HEAD"])?
        } else {
            Vec::new()
        };
        Ok(PushState {
            ahead: status.ahead,
            behind: status.behind,
            needs_force,
            overwritten,
            expected: Some(expected),
            upstream: Some(upstream),
            publish_as: None,
        })
    }

    /// Pushes with force, but only if the remote still points to `expected` (the state the
    /// user saw). If someone else pushed in the meantime, git refuses and nothing changes.
    /// Only to the branch's own remote branch: the lease does not protect another branch the
    /// local one happens to follow, such as `origin/main`.
    pub fn push_force_with_lease(&self, expected: &str) -> Result<()> {
        check_rev(expected)?;
        let branch = self.current_branch()?;
        if let Some(other) = self.other_upstream(&branch) {
            return Err(refused(Refusal::OtherUpstream(other)));
        }
        let (remote, remote_name) = self
            .own_upstream(&branch)
            .ok_or_else(|| refused(Refusal::NoUpstream))?;
        let lease = format!("--force-with-lease=refs/heads/{remote_name}:{expected}");
        let target = format!("HEAD:refs/heads/{remote_name}");
        match self.run(&["push", "--quiet", &lease, &remote, &target]) {
            Err(GitError::Failed { stderr, .. }) if stderr.contains("stale info") => {
                Err(refused(Refusal::LeaseChanged))
            }
            other => other.map(drop),
        }
    }

    // ------------------------------------------------------------- Amend

    /// The last commit, its message and whether it has been pushed.
    pub fn last_commit(&self) -> Result<LastCommit> {
        let out = self.run(&["log", "-1", "--format=%H%n%B"])?;
        let (id, message) = out.split_once('\n').unwrap_or((out.as_str(), ""));
        let pushed = self
            .run(&["merge-base", "--is-ancestor", "HEAD", "@{upstream}"])
            .is_ok();
        Ok(LastCommit {
            id: id.trim().to_string(),
            message: message.trim_end().to_string(),
            pushed,
        })
    }

    /// Amends the last commit: new message and whatever is staged now. `expected` is the
    /// commit the user chose to amend; if another one is checked out by now, nothing changes.
    pub fn amend(&self, message: &str, expected: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(refused(Refusal::EmptyMessage));
        }
        if self.status()?.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        if self.run(&["rev-parse", "HEAD"])?.trim() != expected {
            return Err(refused(Refusal::AmendMoved));
        }
        self.run(&["commit", "--quiet", "--amend", "-m", message])?;
        Ok(self.run(&["rev-parse", "HEAD"])?.trim().to_string())
    }
}
