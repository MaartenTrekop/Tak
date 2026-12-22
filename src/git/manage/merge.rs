//! Merge and rebase, and the operation in progress.

use super::*;

fn conflicted(status: &Status) -> Vec<String> {
    status
        .changes
        .iter()
        .filter(|c| c.conflicted)
        .map(|c| c.path.clone())
        .collect()
}

impl Repo {
    // ------------------------------------------------------------- Merge and rebase

    pub(super) fn check_branch_ref(&self, name: &str) -> Result<()> {
        if self.branches()?.iter().any(|b| b.name == name) {
            Ok(())
        } else {
            Err(refused(Refusal::UnknownBranch(name.to_string())))
        }
    }

    /// What merging or rebasing with `other` would do.
    pub fn merge_check(&self, other: &str) -> Result<MergeCheck> {
        self.check_branch_ref(other)?;
        let incoming = count(&self.run(&["rev-list", "--count", &format!("HEAD..{other}")])?);
        let outgoing = count(&self.run(&["rev-list", "--count", &format!("{other}..HEAD")])?);
        let outgoing_pushed = match self.status()?.upstream {
            Some(up) => {
                let local = count(&self.run(&[
                    "rev-list",
                    "--count",
                    "HEAD",
                    &format!("^{other}"),
                    &format!("^{up}"),
                ])?);
                outgoing.saturating_sub(local)
            }
            None => 0,
        };
        let conflicts = if incoming > 0 && outgoing > 0 {
            self.tree_conflicts(&["HEAD", other])?
        } else {
            Vec::new()
        };
        Ok(MergeCheck {
            incoming,
            outgoing,
            outgoing_pushed,
            conflicts,
            dirty: !self.status()?.changes.is_empty(),
            fast_forward: outgoing == 0,
        })
    }

    pub fn merge(&self, other: &str) -> Result<Outcome> {
        self.check_branch_ref(other)?;
        self.no_operation()?;
        self.keeping_local(|| {
            self.with_conflicts(&["-c", "core.editor=true", "merge", "--no-edit", other])
        })
    }

    pub fn rebase(&self, onto: &str) -> Result<Outcome> {
        self.check_branch_ref(onto)?;
        self.no_operation()?;
        self.keeping_local(|| self.with_conflicts(&["-c", "core.editor=true", "rebase", onto]))
    }

    /// The `.git` folder. In a worktree or submodule `.git` is a file; only then git is asked.
    pub(in crate::git) fn git_dir(&self) -> Result<std::path::PathBuf> {
        let plain = self.root().join(".git");
        if plain.is_dir() {
            return Ok(plain);
        }
        Ok(std::path::PathBuf::from(
            self.run(&["rev-parse", "--absolute-git-dir"])?.trim(),
        ))
    }

    /// The merge, rebase, cherry-pick or revert in progress, if any.
    pub fn operation(&self) -> Result<Option<Operation>> {
        self.operation_in(|| self.conflicted_files())
    }

    /// Like [`Repo::operation`], with the conflicts from a status that was already read.
    pub(in crate::git) fn operation_with(&self, status: &Status) -> Result<Option<Operation>> {
        self.operation_in(|| Ok(conflicted(status)))
    }

    fn operation_in(
        &self,
        conflicts: impl FnOnce() -> Result<Vec<String>>,
    ) -> Result<Option<Operation>> {
        let dir = self.git_dir()?;
        let first_line = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .ok()
                .and_then(|t| t.lines().next().map(str::to_string))
                .unwrap_or_default()
        };
        let number = |p: &Path| {
            std::fs::read_to_string(p)
                .ok()
                .and_then(|t| t.trim().parse().ok())
        };
        let kind = if dir.join("rebase-merge").is_dir() || dir.join("rebase-apply").is_dir() {
            OperationKind::Rebase
        } else if dir.join("MERGE_HEAD").is_file() {
            OperationKind::Merge
        } else if dir.join("CHERRY_PICK_HEAD").is_file() {
            OperationKind::CherryPick
        } else if dir.join("REVERT_HEAD").is_file() {
            OperationKind::Revert
        } else {
            return Ok(None);
        };
        let step = if kind == OperationKind::Rebase {
            let base = if dir.join("rebase-merge").is_dir() {
                dir.join("rebase-merge")
            } else {
                dir.join("rebase-apply")
            };
            let (now, end) = if base.ends_with("rebase-merge") {
                ("msgnum", "end")
            } else {
                ("next", "last")
            };
            match (number(&base.join(now)), number(&base.join(end))) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            }
        } else {
            None
        };
        Ok(Some(Operation {
            kind,
            conflicts: conflicts()?,
            step,
            message: first_line("MERGE_MSG"),
        }))
    }

    pub(in crate::git) fn conflicted_files(&self) -> Result<Vec<String>> {
        Ok(conflicted(&self.status()?))
    }

    /// Finishes the action in progress after all conflicts are resolved. A rebase may
    /// stop on conflicts again at the next commit.
    pub fn continue_operation(&self) -> Result<Outcome> {
        let op = self
            .operation()?
            .ok_or_else(|| refused(Refusal::NoOperation))?;
        if !op.conflicts.is_empty() {
            return Err(refused(Refusal::UnresolvedConflicts));
        }
        let verb = match op.kind {
            OperationKind::Merge => "merge",
            OperationKind::Rebase => "rebase",
            OperationKind::CherryPick => "cherry-pick",
            OperationKind::Revert => "revert",
        };
        self.keeping_local(|| self.with_conflicts(&["-c", "core.editor=true", verb, "--continue"]))
    }

    /// Aborts the action in progress; afterwards everything is as it was before.
    pub fn abort_operation(&self) -> Result<()> {
        let op = self
            .operation()?
            .ok_or_else(|| refused(Refusal::NoOperation))?;
        let verb = match op.kind {
            OperationKind::Merge => "merge",
            OperationKind::Rebase => "rebase",
            OperationKind::CherryPick => "cherry-pick",
            OperationKind::Revert => "revert",
        };
        self.keeping_local(|| self.run(&[verb, "--abort"]))?;
        Ok(())
    }
}
