//! Bouwstenen voor werk aan branches die niet uitgecheckt hoeven te zijn: tellen,
//! proefmergen in de objectdatabase en een branch verplaatsen met een controle op
//! waar hij stond. De regels (`crate::rules`) gebruiken deze in plaats van zelf
//! git aan te roepen.

use std::path::PathBuf;

use super::{ChangeKind, GitError, Repo, Result};

/// De uitkomst van een merge die alleen in de objectdatabase is nagespeeld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialMerge {
    /// Geen conflicten; `tree` is de boom van het resultaat.
    Clean { tree: String },
    /// Deze bestanden zouden conflicten geven.
    Conflicts(Vec<String>),
}

impl Repo {
    /// De gedeelde `.git`-map, ook vanuit een worktree.
    pub fn common_dir(&self) -> Result<PathBuf> {
        let dir = self.run(&["rev-parse", "--git-common-dir"])?;
        let dir = PathBuf::from(dir.trim_end_matches(['\n', '\r']));
        Ok(if dir.is_absolute() {
            dir
        } else {
            self.root().join(dir)
        })
    }

    /// Het aantal commits in `range`, bijvoorbeeld `main..feature`.
    pub fn count_commits(&self, range: &str) -> Result<u32> {
        let out = self.run(&["rev-list", "--count", range, "--"])?;
        out.trim()
            .parse()
            .map_err(|_| GitError::Parse(format!("unreadable count: {out:?}")))
    }

    /// De commit-id waar `rev` naar wijst.
    pub fn commit_id(&self, rev: &str) -> Result<String> {
        let spec = format!("{rev}^{{commit}}");
        Ok(self
            .run(&["rev-parse", "--verify", "--quiet", &spec])?
            .trim()
            .to_string())
    }

    /// Zit `ancestor` al in de geschiedenis van `of`?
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

    /// Heeft de werkmap wijzigingen in bestanden die git kent (nieuwe bestanden tellen niet)?
    pub fn has_tracked_changes(&self) -> Result<bool> {
        Ok(self.status()?.changes.iter().any(|c| {
            c.conflicted
                || c.staged.is_some()
                || c.unstaged.is_some_and(|k| k != ChangeKind::Untracked)
        }))
    }

    /// Speelt de merge van `theirs` in `ours` na zonder branch of werkmap aan te raken.
    pub fn trial_merge(&self, ours: &str, theirs: &str) -> Result<TrialMerge> {
        self.trial_merge_with(&[ours, theirs])
    }

    /// Als [`Repo::trial_merge`], met eigen argumenten voor `git merge-tree` (bijvoorbeeld `--merge-base`).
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

    /// Maakt een commit van `tree` met deze ouders, zonder een branch te verplaatsen.
    pub fn commit_tree(&self, tree: &str, parents: &[&str], message: &str) -> Result<String> {
        let mut args = vec!["commit-tree", tree];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        args.extend(["-m", message]);
        Ok(self.run(&args)?.trim().to_string())
    }

    /// Zet branch `name` op `new`, alleen als hij nog op `expected` staat.
    pub fn move_branch(&self, name: &str, new: &str, expected: &str, reason: &str) -> Result<()> {
        let reference = format!("refs/heads/{name}");
        self.run(&["update-ref", "-m", reason, &reference, new, expected])?;
        Ok(())
    }

    /// Zet de uitgecheckte branch vooruit naar `target`. `false` als git dat weigert,
    /// bijvoorbeeld omdat een lokale wijziging in de weg zit; dan is er niets veranderd.
    pub fn fast_forward_head(&self, target: &str) -> Result<bool> {
        Ok(self.run(&["merge", "--ff-only", "--quiet", target]).is_ok())
    }

    /// Merget `other` in de uitgecheckte branch met dit bericht. Gaat het mis, dan
    /// wordt de merge afgebroken zodat de werkmap blijft zoals hij was.
    pub fn merge_into_head(&self, other: &str, message: &str) -> Result<()> {
        if let Err(e) = self.run(&["merge", "--no-edit", "--quiet", "-m", message, other]) {
            let _ = self.run(&["merge", "--abort"]);
            return Err(e);
        }
        Ok(())
    }
}
