//! Reset, cherry-pick en revert.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Reset

    pub fn reset_check(&self, target: &str) -> Result<ResetCheck> {
        check_rev(target)?;
        let range = format!("{target}..HEAD");
        let removed = self.log_of(&[&range])?;
        let pushed = match self.status()?.upstream {
            Some(up) => {
                let total = count(&self.run(&["rev-list", "--count", &range])?);
                let local = count(&self.run(&[
                    "rev-list",
                    "--count",
                    "HEAD",
                    &format!("^{target}"),
                    &format!("^{up}"),
                ])?);
                total.saturating_sub(local)
            }
            None => 0,
        };
        Ok(ResetCheck {
            removed,
            pushed,
            dirty: !self.status()?.changes.is_empty(),
        })
    }

    /// Zet de huidige branch op `target`. Bij een harde reset gaan lokale wijzigingen eerst
    /// naar de opzijgezette wijzigingen.
    pub fn reset(&self, target: &str, mode: ResetMode) -> Result<()> {
        check_rev(target)?;
        self.no_operation()?;
        let flag = match mode {
            ResetMode::Soft => "--soft",
            ResetMode::Mixed => "--mixed",
            ResetMode::Hard => "--hard",
        };
        if mode == ResetMode::Hard && !self.status()?.changes.is_empty() {
            let short: String = target.chars().take(7).collect();
            self.stash_push(
                &format!("Saved by Tak before reset to {short}"),
                StashScope::All {
                    include_untracked: true,
                    keep_index: false,
                },
            )?;
        }
        self.run(&["reset", "--quiet", flag, target])?;
        Ok(())
    }

    // ------------------------------------------------------------- Cherry-pick en revert

    pub(in crate::git) fn parents_of(&self, rev: &str) -> Result<Vec<String>> {
        Ok(self
            .run(&["show", "-s", "--format=%P", rev, "--"])?
            .split_whitespace()
            .map(String::from)
            .collect())
    }

    /// Bestanden met conflicten als `rev` op de huidige branch wordt overgenomen (of teruggedraaid).
    pub fn pick_check(&self, rev: &str, revert: bool) -> Result<Vec<String>> {
        check_rev(rev)?;
        let parents = self.parents_of(rev)?;
        let Some(parent) = parents.first() else {
            return Ok(Vec::new());
        };
        let (base, other) = if revert {
            (rev, parent.as_str())
        } else {
            (parent.as_str(), rev)
        };
        let merge_base = format!("--merge-base={base}");
        self.tree_conflicts(&[&merge_base, "HEAD", other])
    }

    pub(super) fn tree_conflicts(&self, args: &[&str]) -> Result<Vec<String>> {
        Ok(match self.trial_merge_with(args)? {
            crate::git::TrialMerge::Clean { .. } => Vec::new(),
            crate::git::TrialMerge::Conflicts(files) => files,
        })
    }

    pub(in crate::git) fn no_operation(&self) -> Result<()> {
        if self.operation()?.is_some() {
            return Err(refused(Refusal::OperationInProgress));
        }
        Ok(())
    }

    /// Voert een actie uit die kan stoppen op conflicten.
    pub(in crate::git) fn with_conflicts(&self, args: &[&str]) -> Result<Outcome> {
        match self.run(args) {
            Ok(_) => Ok(Outcome::Done),
            Err(e) => {
                let conflicts = self.conflicted_files()?;
                if conflicts.is_empty() {
                    Err(e)
                } else {
                    Ok(Outcome::Conflicts(conflicts))
                }
            }
        }
    }

    /// Neemt een commit over op de huidige branch. Bij een merge-commit telt de eerste ouder.
    pub fn cherry_pick(&self, rev: &str) -> Result<Outcome> {
        check_rev(rev)?;
        self.no_operation()?;
        let mut args = vec!["-c", "core.editor=true", "cherry-pick"];
        if self.parents_of(rev)?.len() > 1 {
            args.extend(["-m", "1"]);
        }
        args.push(rev);
        self.with_conflicts(&args)
    }

    /// Maakt een commit die `rev` ongedaan maakt.
    pub fn revert(&self, rev: &str) -> Result<Outcome> {
        check_rev(rev)?;
        self.no_operation()?;
        let mut args = vec!["-c", "core.editor=true", "revert", "--no-edit"];
        if self.parents_of(rev)?.len() > 1 {
            args.extend(["-m", "1"]);
        }
        args.push(rev);
        self.with_conflicts(&args)
    }
}
