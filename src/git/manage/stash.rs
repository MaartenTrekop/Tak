//! Stash and discard.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Stash and discard

    pub fn stashes(&self) -> Result<Vec<StashEntry>> {
        let out = self.run(&["stash", "list", "--format=%gd%x1f%H%x1f%ct%x1f%gs"])?;
        let mut list = Vec::new();
        for line in out.lines().filter(|l| !l.is_empty()) {
            let f: Vec<&str> = line.splitn(4, '\x1f').collect();
            if f.len() != 4 {
                continue;
            }
            let index = f[0]
                .strip_prefix("stash@{")
                .and_then(|r| r.strip_suffix('}'))
                .and_then(|n| n.parse().ok());
            if let Some(index) = index {
                list.push(StashEntry {
                    index,
                    id: f[1].to_string(),
                    time: f[2].parse().unwrap_or(0),
                    message: f[3].to_string(),
                });
            }
        }
        Ok(list)
    }

    /// `stash@{n}`, but only if it still points to `id`.
    pub(super) fn stash_ref(&self, index: usize, id: &str) -> Result<String> {
        check_rev(id)?;
        let name = format!("stash@{{{index}}}");
        let current = self
            .run(&["rev-parse", "--verify", "--quiet", &name])
            .unwrap_or_default();
        if current.trim() != id {
            return Err(refused(Refusal::StashMoved));
        }
        Ok(name)
    }

    /// Stashes changes. Returns `false` if there was nothing.
    pub fn stash_push(&self, message: &str, scope: StashScope) -> Result<bool> {
        let changes = self.status()?.changes;
        if changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let before = self.stashes()?.len();
        let mut args = vec!["stash", "push", "--quiet"];
        match scope {
            StashScope::All {
                include_untracked,
                keep_index,
            } => {
                if include_untracked {
                    args.push("--include-untracked");
                }
                if keep_index {
                    args.push("--keep-index");
                }
            }
            StashScope::Staged => {
                if !changes.iter().any(|c| c.staged.is_some()) {
                    return Ok(false);
                }
                args.push("--staged");
            }
        }
        let message = message.trim();
        if !message.is_empty() {
            args.extend(["--message", message]);
        }
        self.run(&args)?;
        Ok(self.stashes()?.len() > before)
    }

    /// Restores stashed changes and removes them from the list. On conflicts
    /// they stay in the list.
    pub fn stash_pop(&self, index: usize, id: &str) -> Result<Outcome> {
        let name = self.stash_ref(index, id)?;
        match self.run(&["stash", "pop", "--quiet", &name]) {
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

    pub fn stash_drop(&self, index: usize, id: &str) -> Result<()> {
        let name = self.stash_ref(index, id)?;
        self.run(&["stash", "drop", "--quiet", &name])?;
        Ok(())
    }

    /// Discards the changes in these files (staged and unstaged, including new
    /// files). They first go to the stashed changes, so they can be restored.
    pub fn discard(&self, paths: &[&str]) -> Result<()> {
        for p in paths {
            check_path(p)?;
        }
        if paths.is_empty() {
            return Err(refused(Refusal::NothingToSave));
        }
        let status = self.status()?;
        if status
            .changes
            .iter()
            .any(|c| c.conflicted && paths.contains(&c.path.as_str()))
        {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let names: Vec<&str> = paths.iter().take(3).copied().collect();
        let more = if paths.len() > 3 {
            format!(" +{}", paths.len() - 3)
        } else {
            String::new()
        };
        let message = format!("Discarded by Tak: {}{more}", names.join(", "));
        let before = self.stashes()?.len();
        let mut args = vec![
            "--literal-pathspecs",
            "stash",
            "push",
            "--quiet",
            "--include-untracked",
            "--message",
            &message,
            "--",
        ];
        args.extend_from_slice(paths);
        self.run(&args)?;
        if self.stashes()?.len() == before {
            return Err(refused(Refusal::NothingToSave));
        }
        Ok(())
    }

    /// Discards all local changes, with a copy in the stashed changes.
    pub fn discard_all(&self) -> Result<()> {
        if self.status()?.changes.iter().any(|c| c.conflicted) {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        if !self.stash_push(
            "Discarded by Tak: everything",
            StashScope::All {
                include_untracked: true,
                keep_index: false,
            },
        )? {
            return Err(refused(Refusal::NothingToSave));
        }
        Ok(())
    }

    /// Saves the current working tree as a stash without changing anything.
    pub(in crate::git) fn backup(&self, message: &str) -> Result<()> {
        let id = self.run(&["stash", "create", message])?;
        let id = id.trim();
        if !id.is_empty() {
            self.run(&["stash", "store", "--quiet", "--message", message, id])?;
        }
        Ok(())
    }
}
