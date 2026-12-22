//! Read only: details of a commit, searching the history, the history of a single
//! file and blame. Nothing here changes the repository.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

use super::{diff, log, Commit, FileDiff, GitError, Refusal, Repo, Result};

/// The maximum number of lines blame returns.
const BLAME_LINES: usize = 20_000;

/// How a file changed in a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl FileStatus {
    fn parse(letter: &str) -> Option<FileStatus> {
        Some(match letter.chars().next()? {
            'A' => FileStatus::Added,
            'M' => FileStatus::Modified,
            'D' => FileStatus::Deleted,
            'R' => FileStatus::Renamed,
            'C' => FileStatus::Copied,
            'T' => FileStatus::TypeChanged,
            _ => return None,
        })
    }
}

/// One file in a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub status: FileStatus,
    pub path: String,
    /// The old path for a rename or copy.
    pub old_path: Option<String>,
    /// Added and removed lines; `None` for a binary file.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Everything about one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetails {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Author time (seconds since 1970).
    pub time: i64,
    pub committer: String,
    pub commit_time: i64,
    pub subject: String,
    /// The message after the first line, without empty lines at the end.
    pub body: String,
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    pub is_head: bool,
    /// The files compared to the first parent (for a merge: what the merge brought in).
    pub files: Vec<FileChange>,
}

/// What to search in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    /// Message, author or file name.
    All,
    Message,
    Author,
    File,
}

/// A commit in the history of a single file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCommit {
    pub commit: Commit,
    /// The path of the file in this commit (it may have been renamed later).
    pub path: String,
    pub old_path: Option<String>,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Who last changed a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameCommit {
    pub id: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
    /// Not committed yet (lines from the working tree).
    pub uncommitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameLine {
    pub commit: String,
    pub line: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blame {
    pub lines: Vec<BlameLine>,
    /// The commits that appear in `lines`, in order of first appearance.
    pub commits: Vec<BlameCommit>,
    pub truncated: bool,
}

/// A commit id: 4 to 64 hexadecimal characters. This way an option or anything
/// other than a commit can never reach git as an argument.
pub(super) fn check_rev(rev: &str) -> Result<()> {
    let ok = (4..=64).contains(&rev.len()) && rev.chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(GitError::Refused(Refusal::BadCommit(rev.to_string())))
    }
}

/// A path inside the working tree: relative, without `..` or a drive letter.
pub(super) fn check_path(path: &str) -> Result<()> {
    let ok = !path.is_empty()
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(GitError::Refused(Refusal::BadPath(path.to_string())))
    }
}

fn check_query(query: &str) -> Result<&str> {
    let q = query.trim();
    if q.is_empty() || q.len() > 200 || q.chars().any(char::is_control) {
        return Err(GitError::Refused(Refusal::BadQuery));
    }
    Ok(q)
}

/// Characters that mean something in a glob, preceded by a backslash.
fn glob_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// One line of `--numstat`: added, removed, new path and the old path for a rename.
type Numstat = (Option<u32>, Option<u32>, String, Option<String>);

/// `a\tb\tpath` or, for a rename, `a\tb\tdir/{old => new}/x`.
fn parse_numstat(line: &str) -> Option<Numstat> {
    let mut parts = line.splitn(3, '\t');
    let added = parts.next()?;
    let removed = parts.next()?;
    let path = parts.next()?;
    let (old, new) = split_rename(path);
    Some((added.parse().ok(), removed.parse().ok(), new, old))
}

/// `dir/{old => new}/x` becomes (`dir/old/x`, `dir/new/x`); `old => new` becomes (`old`, `new`).
fn split_rename(path: &str) -> (Option<String>, String) {
    if let (Some(open), Some(close)) = (path.find('{'), path.rfind('}')) {
        if let Some((a, b)) = path[open + 1..close].split_once(" => ") {
            let (pre, post) = (&path[..open], &path[close + 1..]);
            let join = |mid: &str| format!("{pre}{mid}{post}").replace("//", "/");
            return (Some(join(a)), join(b));
        }
    }
    match path.split_once(" => ") {
        Some((a, b)) => (Some(a.to_string()), b.to_string()),
        None => (None, path.to_string()),
    }
}

impl Repo {
    /// The tree a commit is compared against: the first parent, or an empty tree
    /// for the very first commit.
    fn base_of(&self, parents: &[String]) -> Result<String> {
        match parents.first() {
            Some(p) => Ok(p.clone()),
            None => Ok(self
                .run(&["hash-object", "-t", "tree", "--stdin"])?
                .trim()
                .to_string()),
        }
    }

    /// All details of one commit, with the changed files.
    pub fn commit_details(&self, rev: &str) -> Result<CommitDetails> {
        check_rev(rev)?;
        let out = self.run(&[
            "show",
            "-s",
            "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct%x1f%D%x1f%s%x1f%b",
            rev,
            "--",
        ])?;
        let f: Vec<&str> = out.splitn(10, '\x1f').collect();
        if f.len() != 10 {
            return Err(GitError::Parse(format!("incomplete commit: {out:?}")));
        }
        let time = |s: &str| {
            s.parse::<i64>()
                .map_err(|_| GitError::Parse(format!("unreadable time: {s:?}")))
        };
        let parents: Vec<String> = f[1].split_whitespace().map(String::from).collect();
        let (branches, tags, is_head) = log::decorations(f[7]);
        let base = self.base_of(&parents)?;
        let files = self.changed_files(&base, f[0])?;
        Ok(CommitDetails {
            id: f[0].to_string(),
            parents,
            author: f[2].to_string(),
            email: f[3].to_string(),
            time: time(f[4])?,
            committer: f[5].to_string(),
            commit_time: time(f[6])?,
            subject: f[8].to_string(),
            body: f[9].trim_end().to_string(),
            branches,
            tags,
            is_head,
            files,
        })
    }

    fn changed_files(&self, base: &str, id: &str) -> Result<Vec<FileChange>> {
        let names = self.run(&[
            "diff-tree",
            "-r",
            "-M",
            "-z",
            "--no-commit-id",
            "--name-status",
            base,
            id,
        ])?;
        let mut files = Vec::new();
        let mut parts = names.split('\0').filter(|p| !p.is_empty());
        while let Some(status) = parts.next() {
            let Some(kind) = FileStatus::parse(status) else {
                return Err(GitError::Parse(format!("unknown status {status:?}")));
            };
            let first = parts.next().unwrap_or_default().to_string();
            let (path, old_path) = if matches!(kind, FileStatus::Renamed | FileStatus::Copied) {
                (parts.next().unwrap_or_default().to_string(), Some(first))
            } else {
                (first, None)
            };
            files.push(FileChange {
                status: kind,
                path,
                old_path,
                added: None,
                removed: None,
            });
        }
        // Line counts: per new path. With -z a rename looks like "a\tb\t\0old\0new".
        let counts = self.run(&[
            "diff-tree",
            "-r",
            "-M",
            "-z",
            "--no-commit-id",
            "--numstat",
            base,
            id,
        ])?;
        let mut by_path: HashMap<String, (Option<u32>, Option<u32>)> = HashMap::new();
        let mut parts = counts.split('\0');
        while let Some(entry) = parts.next() {
            if entry.is_empty() {
                continue;
            }
            let mut cols = entry.splitn(3, '\t');
            let (a, r) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
            let mut path = cols.next().unwrap_or("").to_string();
            if path.is_empty() {
                let _old = parts.next();
                path = parts.next().unwrap_or("").to_string();
            }
            by_path.insert(path, (a.parse().ok(), r.parse().ok()));
        }
        for file in &mut files {
            if let Some((a, r)) = by_path.get(&file.path) {
                file.added = *a;
                file.removed = *r;
            }
        }
        Ok(files)
    }

    /// The changes in one file of a commit, compared to the first parent.
    /// For a rename `old_path` belongs to it, otherwise it looks like a new file.
    pub fn commit_diff(&self, rev: &str, path: &str, old_path: Option<&str>) -> Result<FileDiff> {
        check_rev(rev)?;
        check_path(path)?;
        if let Some(old) = old_path {
            check_path(old)?;
        }
        let parents = self.run(&["show", "-s", "--format=%P", rev, "--"])?;
        let parents: Vec<String> = parents.split_whitespace().map(String::from).collect();
        let base = self.base_of(&parents)?;
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-M",
            &base,
            rev,
            "--",
        ];
        if let Some(old) = old_path {
            args.push(old);
        }
        args.push(path);
        Ok(diff::parse_bytes(&self.run_bytes(&args)?))
    }

    /// Searches commits. Without `all_branches` only in the history of HEAD.
    /// Case-insensitive; the search text is literal, not a pattern.
    pub fn search(
        &self,
        query: &str,
        field: SearchField,
        all_branches: bool,
        limit: usize,
    ) -> Result<Vec<Commit>> {
        let q = check_query(query)?;
        let n = format!("-n{}", limit.clamp(1, 1000));
        let run = |extra: &[&str], paths: &[&str]| -> Result<Vec<Commit>> {
            let mut args = vec!["log", "--date-order", log::FORMAT, &n, "-i"];
            args.extend_from_slice(extra);
            if all_branches {
                args.extend(["--branches", "--remotes", "HEAD"]);
            } else {
                args.push("HEAD");
            }
            args.push("--");
            args.extend_from_slice(paths);
            match self.run(&args) {
                Ok(out) => log::parse(&out),
                // No commits yet: nothing found.
                Err(GitError::Failed { .. }) if self.is_unborn() => Ok(Vec::new()),
                Err(e) => Err(e),
            }
        };
        let grep = format!("--grep={q}");
        let author = format!("--author={q}");
        let glob = glob_escape(q);
        let file_spec = format!(":(icase,glob)**/*{glob}*");
        let dir_spec = format!(":(icase,glob)**/*{glob}*/**");
        let mut found = match field {
            SearchField::Message => run(&["-F", &grep], &[])?,
            SearchField::Author => run(&["-F", &author], &[])?,
            SearchField::File => run(&[], &[&file_spec, &dir_spec])?,
            SearchField::All => {
                let mut all = run(&["-F", &grep], &[])?;
                all.extend(run(&["-F", &author], &[])?);
                all.extend(run(&[], &[&file_spec, &dir_spec])?);
                all
            }
        };
        let mut seen = HashSet::new();
        found.retain(|c| seen.insert(c.id.clone()));
        found.sort_by_key(|c| std::cmp::Reverse(c.time));
        found.truncate(limit.clamp(1, 1000));
        Ok(found)
    }

    /// The commits that changed a file, newest first, including from before a rename.
    pub fn file_history(&self, path: &str, limit: usize) -> Result<Vec<FileCommit>> {
        check_path(path)?;
        let n = format!("-n{}", limit.clamp(1, 1000));
        let format = "--format=%x1e%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s";
        let out = self.run(&[
            "--literal-pathspecs",
            "log",
            "--follow",
            "-M",
            format,
            "--numstat",
            &n,
            "HEAD",
            "--",
            path,
        ]);
        let out = match out {
            Ok(out) => out,
            Err(GitError::Failed { .. }) if self.is_unborn() => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut result = Vec::new();
        for record in out.split('\x1e').filter(|r| !r.trim().is_empty()) {
            let mut lines = record.lines();
            let header = lines.next().unwrap_or_default();
            let mut commits = log::parse(&format!("{header}\x1e"))?;
            let Some(commit) = commits.pop() else {
                continue;
            };
            let numstat = lines.find(|l| !l.trim().is_empty()).and_then(parse_numstat);
            let (added, removed, file_path, old_path) = match numstat {
                Some((a, r, p, o)) => (a, r, p, o),
                // A merge without its own change to this file: the path of the newer commit.
                None => (
                    None,
                    None,
                    result
                        .last()
                        .map_or(path.to_string(), |c: &FileCommit| c.path.clone()),
                    None,
                ),
            };
            result.push(FileCommit {
                commit,
                path: file_path,
                old_path,
                added,
                removed,
            });
        }
        Ok(result)
    }

    /// For each line of a file (as it is in HEAD) the commit that last changed it.
    pub fn blame(&self, path: &str) -> Result<Blame> {
        check_path(path)?;
        let out = self.run_bytes(&["blame", "--porcelain", "HEAD", "--", path])?;
        let out = super::encoding::shown(&out);
        let mut blame = Blame::default();
        let mut known: HashMap<String, usize> = HashMap::new();
        let mut current: Option<(String, u32)> = None;
        for line in out.lines() {
            if let Some(text) = line.strip_prefix('\t') {
                let Some((commit, number)) = current.take() else {
                    continue;
                };
                if blame.lines.len() >= BLAME_LINES {
                    blame.truncated = true;
                    break;
                }
                blame.lines.push(BlameLine {
                    commit,
                    line: number,
                    text: text.trim_end_matches('\r').to_string(),
                });
                continue;
            }
            let mut words = line.split(' ');
            let first = words.next().unwrap_or_default();
            if first.len() >= 40 && first.chars().all(|c| c.is_ascii_hexdigit()) {
                let number = words.nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
                if !known.contains_key(first) {
                    known.insert(first.to_string(), blame.commits.len());
                    blame.commits.push(BlameCommit {
                        id: first.to_string(),
                        author: String::new(),
                        time: 0,
                        summary: String::new(),
                        uncommitted: first.chars().all(|c| c == '0'),
                    });
                }
                current = Some((first.to_string(), number));
                continue;
            }
            let Some((id, _)) = &current else { continue };
            let Some(&index) = known.get(id) else {
                continue;
            };
            let info = &mut blame.commits[index];
            if let Some(v) = line.strip_prefix("author ") {
                info.author = v.to_string();
            } else if let Some(v) = line.strip_prefix("author-time ") {
                info.time = v.parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("summary ") {
                info.summary = v.to_string();
            }
        }
        Ok(blame)
    }
}

#[cfg(test)]
mod tests;
