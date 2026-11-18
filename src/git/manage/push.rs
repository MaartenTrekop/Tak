//! Force-pushen met lease en de laatste commit aanpassen (amend).

use super::*;

impl Repo {
    // ------------------------------------------------------------- Pushen met force

    /// Hoe de huidige branch zich tot zijn upstream verhoudt, en wat een force-push zou overschrijven.
    pub fn push_state(&self) -> Result<PushState> {
        let status = self.status()?;
        if status.branch.is_none() {
            return Err(refused(Refusal::DetachedHead));
        }
        let Some(upstream) = status.upstream else {
            return Ok(PushState {
                ahead: status.ahead,
                behind: 0,
                needs_force: false,
                overwritten: Vec::new(),
                expected: None,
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
        })
    }

    /// Pusht met force, maar alleen als de remote nog op `expected` staat (de stand die de
    /// gebruiker zag). Heeft iemand anders intussen gepusht, dan weigert git en verandert er niets.
    pub fn push_force_with_lease(&self, expected: &str) -> Result<()> {
        check_rev(expected)?;
        let branch = self.current_branch()?;
        let (remote, remote_name) = self
            .upstream_parts(&branch)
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

    /// Het bericht van de laatste commit en of die al gepusht is.
    pub fn last_commit(&self) -> Result<(String, bool)> {
        let message = self.run(&["log", "-1", "--format=%B"])?;
        let pushed = self
            .run(&["merge-base", "--is-ancestor", "HEAD", "@{upstream}"])
            .is_ok();
        Ok((message.trim_end().to_string(), pushed))
    }

    /// Past de laatste commit aan: nieuw bericht en wat er nu gestaged is.
    pub fn amend(&self, message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(refused(Refusal::EmptyMessage));
        }
        if self.status()?.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        self.run(&["commit", "--quiet", "--amend", "-m", message])?;
        Ok(self.run(&["rev-parse", "HEAD"])?.trim().to_string())
    }
}
