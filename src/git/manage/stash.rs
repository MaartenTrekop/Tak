//! Opzijzetten (stash) en weggooien.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Opzijzetten en weggooien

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

    /// `stash@{n}`, maar alleen als die nog naar `id` wijst.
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

    /// Zet wijzigingen opzij. Geeft `false` als er niets was.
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

    /// Zet opzijgezette wijzigingen terug en haalt ze uit de lijst. Bij conflicten
    /// blijven ze in de lijst staan.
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

    /// Gooit de wijzigingen in deze bestanden weg (gestaged en niet gestaged, ook nieuwe
    /// bestanden). Ze gaan eerst naar de opzijgezette wijzigingen, zodat ze terug te halen zijn.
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

    /// Gooit alle lokale wijzigingen weg, met een kopie bij de opzijgezette wijzigingen.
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

    /// Bewaart de huidige werkmap als opzijgezette wijzigingen zonder iets te veranderen.
    pub(in crate::git) fn backup(&self, message: &str) -> Result<()> {
        let id = self.run(&["stash", "create", message])?;
        let id = id.trim();
        if !id.is_empty() {
            self.run(&["stash", "store", "--quiet", "--message", message, id])?;
        }
        Ok(())
    }
}
