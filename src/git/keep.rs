//! Files kept local: tracked files whose local changes are never committed or
//! pushed, such as a settings file you change to debug. This is git's
//! skip-worktree bit. It lives only in this clone's index, so nothing about it is
//! shared and the file in the repository stays as it is.
//!
//! git refuses to update a kept file when a pull, a switch or a merge brings a new
//! version of it. [`Repo::keeping_local`] parks the local copies around such an
//! update and puts them back afterwards: the local version always wins in the
//! working tree, the new version is in the commit.

use std::fs;

use super::inspect::check_path;
use super::{GitError, Refusal, Repo, Result};

/// A kept file and whether its local copy differs from the version in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFile {
    pub path: String,
    pub changed: bool,
}

impl Repo {
    /// Paths of the files kept local.
    pub fn kept_paths(&self) -> Result<Vec<String>> {
        let out = self.run(&["ls-files", "-v", "-z"])?;
        Ok(out
            .split('\0')
            .filter_map(|entry| entry.strip_prefix("S "))
            .map(str::to_string)
            .collect())
    }

    /// The files kept local, with whether the local copy is changed.
    pub fn kept_local(&self) -> Result<Vec<KeptFile>> {
        let mut files = Vec::new();
        for path in self.kept_paths()? {
            let committed = self.run(&["rev-parse", &format!(":{path}")])?;
            let local = self
                .run(&["--literal-pathspecs", "hash-object", "--", &path])
                .ok();
            let changed = local.is_none_or(|l| l.trim() != committed.trim());
            files.push(KeptFile { path, changed });
        }
        Ok(files)
    }

    /// Keeps the local changes of a tracked file out of every commit.
    /// Refused for a file that is not in the repository or has staged changes.
    pub fn keep_local(&self, path: &str) -> Result<()> {
        check_path(path)?;
        let tracked = self.run(&["--literal-pathspecs", "ls-files", "-z", "--", path])?;
        if tracked.split('\0').all(|p| p != path) {
            return Err(GitError::Refused(Refusal::NotTracked(path.to_string())));
        }
        let staged = self.run(&[
            "--literal-pathspecs",
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--",
            path,
        ])?;
        if !staged.is_empty() {
            return Err(GitError::Refused(Refusal::StagedChanges(path.to_string())));
        }
        self.run(&[
            "--literal-pathspecs",
            "update-index",
            "--skip-worktree",
            "--",
            path,
        ])?;
        Ok(())
    }

    /// Lets the file take part in commits again; its local changes show up as changes.
    pub fn stop_keeping_local(&self, path: &str) -> Result<()> {
        check_path(path)?;
        self.run(&[
            "--literal-pathspecs",
            "update-index",
            "--no-skip-worktree",
            "--",
            path,
        ])?;
        Ok(())
    }

    /// Runs `update` (a pull, switch or merge) with the kept files parked: each local
    /// copy is saved, the file is set back to the committed version, and afterwards the
    /// local copy is put back and kept again, also when `update` failed.
    pub(crate) fn keeping_local<T>(&self, update: impl FnOnce() -> Result<T>) -> Result<T> {
        let kept = self.kept_paths()?;
        let mut parked = Vec::new();
        for path in kept {
            let content = fs::read(self.root.join(&path)).ok();
            self.run(&[
                "--literal-pathspecs",
                "update-index",
                "--no-skip-worktree",
                "--",
                &path,
            ])?;
            parked.push((path, content));
            let path = &parked.last().expect("just pushed").0;
            if let Err(e) = self.run(&["--literal-pathspecs", "checkout", "--", path]) {
                self.put_back(parked);
                return Err(e);
            }
        }
        let result = update();
        self.put_back(parked);
        result
    }

    /// Puts parked local copies back and keeps them again (when still in the repository).
    fn put_back(&self, parked: Vec<(String, Option<Vec<u8>>)>) {
        for (path, content) in parked {
            let file = self.root.join(&path);
            let _ = match content {
                Some(bytes) => fs::write(&file, bytes),
                None => fs::remove_file(&file),
            };
            let _ = self.run(&[
                "--literal-pathspecs",
                "update-index",
                "--skip-worktree",
                "--",
                &path,
            ]);
        }
    }
}
