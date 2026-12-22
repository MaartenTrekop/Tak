//! Files kept local: tracked files whose local changes are never committed or
//! pushed, such as a settings file you change to debug. This is git's
//! skip-worktree bit. It lives only in this clone's index, so nothing about it is
//! shared and the file in the repository stays as it is.
//!
//! git refuses to update a kept file when a pull, a switch or a merge brings a new
//! version of it. [`Repo::keeping_local`] parks the local copies around such an
//! update and puts them back afterwards: the local version always wins in the
//! working tree, the new version is in the commit.
//!
//! Parked copies are files in `.git/tak-kept`, written before anything changes and
//! removed only after the local version is back in place. So they survive a crash, a
//! merge that waits on conflicts, and a file that was moved or deleted upstream: then
//! the copy waits there until the file is on the checked-out branch again.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};

use super::inspect::check_path;
use super::{GitError, Refusal, Repo, Result};

/// A kept file and whether its local copy differs from the version in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFile {
    pub path: String,
    pub changed: bool,
    /// Set if the local version is not in the working tree now, but saved by Tak.
    pub waiting: Option<Waiting>,
}

/// Why a local version is still parked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// A merge, rebase, cherry-pick or revert waits on conflicts; it goes back afterwards.
    Operation,
    /// The file is not on the checked-out branch (for example moved or deleted upstream).
    NotHere,
    /// The file in the working tree has other changes, or could not be written.
    Blocked,
}

/// A parked local version. `content` is `None` if the user had deleted the file.
struct Copy {
    path: String,
    content: Option<Vec<u8>>,
}

/// The repositories that are being updated now, with the thread that does it. A refresh
/// in the meantime must not put copies back halfway.
static UPDATING: Mutex<BTreeMap<PathBuf, ThreadId>> = Mutex::new(BTreeMap::new());
static UPDATED: Condvar = Condvar::new();

struct Update(PathBuf);

impl Update {
    /// Waits until no other thread updates this repository. `None` if this thread is
    /// already doing so: then the copies are parked and stay parked until that is done.
    fn begin(root: &Path) -> Option<Update> {
        let mut busy = UPDATING.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(owner) = busy.get(root) {
            if *owner == thread::current().id() {
                return None;
            }
            busy = UPDATED.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        busy.insert(root.to_path_buf(), thread::current().id());
        Some(Update(root.to_path_buf()))
    }

    /// Like `begin`, but `None` right away if anyone is updating this repository.
    fn try_begin(root: &Path) -> Option<Update> {
        let mut busy = UPDATING.lock().unwrap_or_else(|e| e.into_inner());
        if busy.contains_key(root) {
            return None;
        }
        busy.insert(root.to_path_buf(), thread::current().id());
        Some(Update(root.to_path_buf()))
    }
}

impl Drop for Update {
    fn drop(&mut self) {
        let mut busy = UPDATING.lock().unwrap_or_else(|e| e.into_inner());
        busy.remove(&self.0);
        UPDATED.notify_all();
    }
}

/// All files below `dir`, as paths with forward slashes like git uses them.
fn files_below(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut queue = vec![(dir.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = queue.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                queue.push((entry.path(), format!("{name}/")));
            } else {
                found.push(name);
            }
        }
    }
    found.sort();
    found
}

/// Writes a file so that it is either complete or not there.
fn write_whole(file: &Path, temp: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = fs::File::create(temp)?;
    out.write_all(content)?;
    out.sync_all()?;
    drop(out);
    fs::rename(temp, file)
}

/// Removes a copy and the folders that are empty after that.
fn remove_copy(base: &Path, path: &str) -> std::io::Result<()> {
    let file = base.join(path);
    fs::remove_file(&file)?;
    let mut dir = file.parent();
    while let Some(d) = dir {
        if d == base || fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
    Ok(())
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

    /// The files kept local, with whether the local copy is changed, and the local
    /// versions that wait to be put back.
    pub fn kept_local(&self) -> Result<Vec<KeptFile>> {
        let mut files = self.changed_kept(self.kept_paths()?)?;
        let copies = self.parked()?;
        if !copies.is_empty() {
            let busy = self.update_unfinished()?;
            let flags = self.index_flags(&copies)?;
            for copy in copies {
                let waiting = if busy {
                    Waiting::Operation
                } else if flags.contains_key(&copy.path) {
                    Waiting::Blocked
                } else {
                    Waiting::NotHere
                };
                files.push(KeptFile {
                    path: copy.path,
                    changed: true,
                    waiting: Some(waiting),
                });
            }
        }
        Ok(files)
    }

    /// Compares the kept files with the index, with two calls for all of them together.
    fn changed_kept(&self, paths: Vec<String>) -> Result<Vec<KeptFile>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["--literal-pathspecs", "ls-files", "--stage", "-z", "--"];
        args.extend(paths.iter().map(String::as_str));
        // "<mode> <id> <stage>\t<path>"
        let out = self.run(&args)?;
        let committed: HashMap<&str, &str> = out
            .split('\0')
            .filter_map(|e| {
                let (info, path) = e.split_once('\t')?;
                Some((path, info.split(' ').nth(1)?))
            })
            .collect();
        // git stops at a file it cannot read, so only the ones that are there.
        let here: Vec<&str> = paths
            .iter()
            .map(String::as_str)
            .filter(|p| self.root.join(p).is_file())
            .collect();
        let mut local: HashMap<&str, String> = HashMap::new();
        if !here.is_empty() {
            let mut args = vec!["hash-object", "--"];
            args.extend_from_slice(&here);
            // If this fails, the files simply count as changed.
            let ids = self.run(&args).unwrap_or_default();
            local = here
                .iter()
                .copied()
                .zip(ids.lines().map(String::from))
                .collect();
        }
        Ok(paths
            .iter()
            .map(|path| KeptFile {
                changed: match (local.get(path.as_str()), committed.get(path.as_str())) {
                    (Some(a), Some(b)) => a != b,
                    _ => true,
                },
                path: path.clone(),
                waiting: None,
            })
            .collect())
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
        self.mark_kept(true, &[path])
    }

    /// Lets the file take part in commits again; its local changes show up as changes.
    pub fn stop_keeping_local(&self, path: &str) -> Result<()> {
        check_path(path)?;
        self.mark_kept(false, &[path])
    }

    fn mark_kept(&self, kept: bool, paths: &[&str]) -> Result<()> {
        let flag = if kept {
            "--skip-worktree"
        } else {
            "--no-skip-worktree"
        };
        let mut args = vec!["--literal-pathspecs", "update-index", flag, "--"];
        args.extend_from_slice(paths);
        self.run(&args)?;
        Ok(())
    }

    // ------------------------------------------------------------- Parked copies

    /// Where the parked copies are. Per worktree, because the index is too.
    fn kept_dir(&self) -> Result<PathBuf> {
        Ok(self.git_dir()?.join("tak-kept"))
    }

    /// The parked copies, read from disk.
    fn parked(&self) -> Result<Vec<Copy>> {
        let dir = self.kept_dir()?;
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut copies: Vec<Copy> = Vec::new();
        for path in files_below(&dir.join("files")) {
            // An unreadable copy stays where it is; it is never treated as empty.
            if let Ok(content) = fs::read(dir.join("files").join(&path)) {
                copies.push(Copy {
                    path,
                    content: Some(content),
                });
            }
        }
        for path in files_below(&dir.join("deleted")) {
            copies.push(Copy {
                path,
                content: None,
            });
        }
        Ok(copies)
    }

    /// The parked version of a file, for showing it to the user.
    pub fn kept_copy(&self, path: &str) -> Result<PathBuf> {
        check_path(path)?;
        let file = self.kept_dir()?.join("files").join(path);
        if file.is_file() {
            // git uses forward slashes; the Windows file manager needs its own.
            Ok(file.components().collect())
        } else {
            Err(GitError::Refused(Refusal::BadPath(path.to_string())))
        }
    }

    /// Throws a parked version away for good.
    pub fn drop_kept_copy(&self, path: &str) -> Result<()> {
        check_path(path)?;
        let dir = self.kept_dir()?;
        for kind in ["files", "deleted"] {
            if dir.join(kind).join(path).is_file() {
                remove_copy(&dir.join(kind), path).map_err(GitError::Spawn)?;
            }
        }
        Ok(())
    }

    /// Saves the local version of a kept file. An older copy that is still waiting is
    /// never overwritten: it moves to `tak-kept/older`.
    fn save_copy(&self, dir: &Path, path: &str) -> std::io::Result<()> {
        let content = match fs::read(self.root.join(path)) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let saved = dir.join("files").join(path);
        if saved.is_file() && fs::read(&saved).ok() != content {
            let mut n = 1;
            while dir.join("older").join(n.to_string()).join(path).exists() {
                n += 1;
            }
            let older = dir.join("older").join(n.to_string()).join(path);
            fs::create_dir_all(older.parent().unwrap_or(dir))?;
            fs::rename(&saved, older)?;
        }
        let temp = dir.join("writing");
        fs::create_dir_all(dir)?;
        match content {
            Some(bytes) => {
                write_whole(&saved, &temp, &bytes)?;
                let _ = remove_copy(&dir.join("deleted"), path);
            }
            None => write_whole(&dir.join("deleted").join(path), &temp, b"")?,
        }
        Ok(())
    }

    /// Whether git waits on conflicts, or on finishing a merge, rebase, cherry-pick or revert.
    fn update_unfinished(&self) -> Result<bool> {
        Ok(self.operation()?.is_some() || !self.conflicted_files()?.is_empty())
    }

    /// The status letter in the index of the files that have a copy; files that are not on
    /// this branch are missing.
    fn index_flags(&self, copies: &[Copy]) -> Result<HashMap<String, char>> {
        let mut args = vec!["--literal-pathspecs", "ls-files", "-v", "-z", "--"];
        args.extend(copies.iter().map(|c| c.path.as_str()));
        let wanted: HashSet<&str> = copies.iter().map(|c| c.path.as_str()).collect();
        Ok(self
            .run(&args)?
            .split('\0')
            .filter_map(|entry| {
                let (flag, path) = entry.split_once(' ')?;
                wanted
                    .contains(path)
                    .then(|| Some((path.to_string(), flag.chars().next()?)))?
            })
            .collect())
    }

    /// Saves the local versions and sets the files back to the committed version. Returns
    /// what git wrote there, so it can be told apart from work of the user. If a copy
    /// cannot be saved, nothing has changed.
    fn park(&self) -> Result<HashMap<String, Vec<u8>>> {
        let kept = self.kept_paths()?;
        if kept.is_empty() {
            return Ok(HashMap::new());
        }
        let dir = self.kept_dir()?;
        for path in &kept {
            if self.save_copy(&dir, path).is_err() {
                // The files themselves are untouched, so the copies made so far can go.
                let _ = self.restore(&HashMap::new());
                return Err(GitError::Refused(Refusal::KeepCopy(path.clone())));
            }
        }
        let paths: Vec<&str> = kept.iter().map(String::as_str).collect();
        let mut checkout = vec!["--literal-pathspecs", "checkout", "--quiet", "--"];
        checkout.extend_from_slice(&paths);
        let back = self
            .mark_kept(false, &paths)
            .and_then(|()| self.run(&checkout));
        if let Err(e) = back {
            let _ = self.restore(&HashMap::new());
            return Err(e);
        }
        Ok(kept
            .into_iter()
            .filter_map(|p| Some((p.clone(), fs::read(self.root.join(&p)).ok()?)))
            .collect())
    }

    /// Puts the parked versions back and keeps those files again. A copy goes away only
    /// after that worked. What cannot go back now stays parked for the next time: during a
    /// merge or rebase that waits, for a file that is not on this branch, and for a file
    /// the user changed in the meantime.
    fn restore(&self, written: &HashMap<String, Vec<u8>>) -> Result<()> {
        let copies = self.parked()?;
        if copies.is_empty() || self.update_unfinished()? {
            return Ok(());
        }
        let dir = self.kept_dir()?;
        let flags = self.index_flags(&copies)?;
        for copy in copies {
            let Some(flag) = flags.get(&copy.path) else {
                continue;
            };
            let file = self.root.join(&copy.path);
            let now = fs::read(&file).ok();
            let in_place = now == copy.content;
            if *flag != 'S' {
                let untouched = in_place
                    || (now.is_some() && now.as_ref() == written.get(&copy.path))
                    || self
                        .run(&["--literal-pathspecs", "diff", "--quiet", "--", &copy.path])
                        .is_ok();
                if !untouched {
                    continue;
                }
                if !in_place {
                    let put = match &copy.content {
                        Some(bytes) => fs::write(&file, bytes),
                        None => fs::remove_file(&file),
                    };
                    if put.is_err() {
                        continue;
                    }
                }
                if self.mark_kept(true, &[&copy.path]).is_err() {
                    continue;
                }
            } else if !in_place {
                continue;
            }
            let kind = if copy.content.is_some() {
                "files"
            } else {
                "deleted"
            };
            let _ = remove_copy(&dir.join(kind), &copy.path);
        }
        Ok(())
    }

    /// Puts parked versions back if nothing stands in the way anymore, for example after a
    /// merge was finished in the terminal, or on the branch that has the file. Meant for
    /// every refresh: without parked copies it only looks whether the folder is there.
    pub fn restore_kept(&self) -> Result<()> {
        if !self.kept_dir()?.is_dir() {
            return Ok(());
        }
        match Update::try_begin(&self.root) {
            Some(_update) => self.restore(&HashMap::new()),
            None => Ok(()),
        }
    }

    /// Runs `update` (a pull, switch, merge, rebase, …) with the kept files parked: each
    /// local version is saved, the file is set back to the committed version, and
    /// afterwards the local version is put back and kept again, also when `update` failed.
    /// If `update` stops on conflicts, that happens when they are resolved or aborted.
    pub(crate) fn keeping_local<T>(&self, update: impl FnOnce() -> Result<T>) -> Result<T> {
        let Some(_update) = Update::begin(&self.root) else {
            return update();
        };
        let written = self.park()?;
        let result = update();
        // What cannot go back stays saved and shows up in the list of kept files.
        let _ = self.restore(&written);
        result
    }
}
