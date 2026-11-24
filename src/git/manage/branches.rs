//! Removing a repository, branches and remotes.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Removing a repository

    /// What exists only in this directory: local changes, unpushed commits and stashes.
    pub fn remove_check(&self) -> Result<RemoveCheck> {
        let mut unpushed = Vec::new();
        for b in self
            .branches()?
            .into_iter()
            .filter(|b| b.kind == BranchKind::Local)
        {
            let own = format!("refs/heads/{}", b.name);
            let n = count(&self.run(&["rev-list", "--count", &own, "--not", "--remotes"])?);
            if n > 0 {
                unpushed.push((b.name, n));
            }
        }
        Ok(RemoveCheck {
            changes: self.status()?.changes.len(),
            unpushed,
            stashes: self.stashes()?.len(),
        })
    }

    // ------------------------------------------------------------- Branches

    /// Creates a branch from `start` (branch, remote branch, HEAD or commit id), without
    /// upstream. With `checkout` Tak switches to it right away.
    pub fn create_branch(&self, name: &str, start: &str, checkout: bool) -> Result<()> {
        check_branch_name(self, name)?;
        self.check_start(start)?;
        if self.local_branch_exists(name)? {
            return Err(refused(Refusal::BranchExists(name.to_string())));
        }
        self.run(&["branch", "--no-track", name, start])?;
        if checkout {
            self.run(&["switch", "--quiet", name])?;
        }
        Ok(())
    }

    /// Publishes a local branch to the remote and sets the upstream.
    pub fn publish_branch(&self, name: &str) -> Result<String> {
        check_branch_name(self, name)?;
        let remote = self.default_remote_name()?;
        self.run(&["push", "--quiet", "--set-upstream", &remote, name])?;
        Ok(format!("{remote}/{name}"))
    }

    pub(super) fn default_remote_name(&self) -> Result<String> {
        let remotes = self.remote_urls()?;
        remotes
            .iter()
            .find(|(n, _)| n == "origin")
            .or_else(|| remotes.first())
            .map(|(n, _)| n.clone())
            .ok_or_else(|| refused(Refusal::NoRemote))
    }

    /// Renames a local branch. With `on_remote` the remote gets the new name too:
    /// the new name is pushed, the old one deleted and the upstream updated.
    pub fn rename_branch(&self, old: &str, new: &str, on_remote: bool) -> Result<()> {
        if !self.local_branch_exists(old)? {
            return Err(refused(Refusal::UnknownBranch(old.to_string())));
        }
        check_branch_name(self, new)?;
        if self.local_branch_exists(new)? {
            return Err(refused(Refusal::BranchExists(new.to_string())));
        }
        let upstream = self.upstream_parts(old);
        self.run(&["branch", "--move", old, new])?;
        if let (true, Some((remote, remote_name))) = (on_remote, upstream) {
            self.run(&["push", "--quiet", "--set-upstream", &remote, new])?;
            self.run(&["push", "--quiet", &remote, "--delete", &remote_name])?;
        }
        Ok(())
    }

    /// What gets lost when a branch is deleted.
    pub fn delete_check(&self, name: &str) -> Result<DeleteCheck> {
        if !self.local_branch_exists(name)? {
            return Err(refused(Refusal::UnknownBranch(name.to_string())));
        }
        let own = format!("refs/heads/{name}");
        // With --branches the pattern goes without "refs/heads/".
        let exclude = format!("--exclude={name}");
        let only_here = self.log_of(&[&own, "--not", &exclude, "--branches", "--remotes"])?;
        Ok(DeleteCheck {
            only_here,
            is_current: self.status()?.branch.as_deref() == Some(name),
            upstream: self.upstream_of(name),
        })
    }

    /// Deletes a local branch and returns the commit it pointed to, so it
    /// can be restored. With `on_remote` also the upstream on the remote.
    pub fn delete_branch(&self, name: &str, on_remote: bool) -> Result<String> {
        let check = self.delete_check(name)?;
        if check.is_current {
            return Err(refused(Refusal::CurrentBranch(name.to_string())));
        }
        let tip = self.run(&["rev-parse", &format!("refs/heads/{name}")])?;
        let upstream = self.upstream_parts(name);
        self.run(&["branch", "--delete", "--force", name])?;
        if let (true, Some((remote, remote_name))) = (on_remote, upstream) {
            self.run(&["push", "--quiet", &remote, "--delete", &remote_name])?;
        }
        Ok(tip.trim().to_string())
    }

    /// Deletes a branch on the remote, for example `origin/feature/x`.
    pub fn delete_remote_branch(&self, full: &str) -> Result<()> {
        let branch = self
            .branches()?
            .into_iter()
            .find(|b| b.kind == BranchKind::Remote && b.name == full)
            .ok_or_else(|| refused(Refusal::UnknownBranch(full.to_string())))?;
        let (remote, name) = branch
            .name
            .split_once('/')
            .ok_or_else(|| refused(Refusal::UnknownBranch(full.to_string())))?;
        if !self.remote_urls()?.iter().any(|(n, _)| n == remote) {
            return Err(refused(Refusal::UnknownRemote(remote.to_string())));
        }
        self.run(&["push", "--quiet", remote, "--delete", name])?;
        Ok(())
    }

    // ------------------------------------------------------------- Remotes

    pub(super) fn remote_exists(&self, name: &str) -> Result<bool> {
        Ok(self.remote_urls()?.iter().any(|(n, _)| n == name))
    }

    pub(super) fn check_url(url: &str) -> Result<()> {
        if clone_url_allowed(url) {
            Ok(())
        } else {
            Err(refused(Refusal::CloneUrl))
        }
    }

    pub fn add_remote(&self, name: &str, url: &str) -> Result<()> {
        check_remote_name(name)?;
        Self::check_url(url)?;
        if self.remote_exists(name)? {
            return Err(refused(Refusal::RemoteExists(name.to_string())));
        }
        self.run(&["remote", "add", name, url])?;
        Ok(())
    }

    pub fn set_remote_url(&self, name: &str, url: &str) -> Result<()> {
        Self::check_url(url)?;
        if !self.remote_exists(name)? {
            return Err(refused(Refusal::UnknownRemote(name.to_string())));
        }
        self.run(&["remote", "set-url", name, url])?;
        Ok(())
    }

    pub fn rename_remote(&self, old: &str, new: &str) -> Result<()> {
        check_remote_name(new)?;
        if !self.remote_exists(old)? {
            return Err(refused(Refusal::UnknownRemote(old.to_string())));
        }
        if self.remote_exists(new)? {
            return Err(refused(Refusal::RemoteExists(new.to_string())));
        }
        self.run(&["remote", "rename", old, new])?;
        Ok(())
    }

    pub fn remove_remote(&self, name: &str) -> Result<()> {
        if !self.remote_exists(name)? {
            return Err(refused(Refusal::UnknownRemote(name.to_string())));
        }
        self.run(&["remote", "remove", name])?;
        Ok(())
    }
}
