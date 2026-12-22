//! Parser for `git status --porcelain=v2 --branch -z`.

use super::{GitError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// Name of the current branch; `None` for a detached HEAD.
    pub branch: Option<String>,
    /// The commit that is checked out; `None` in a repository without commits.
    pub head: Option<String>,
    /// Upstream of the current branch, for example `origin/main`.
    pub upstream: Option<String>,
    /// Number of commits ahead of the upstream.
    pub ahead: u32,
    /// Number of commits behind the upstream.
    pub behind: u32,
    pub changes: Vec<Change>,
}

impl Status {
    pub fn is_clean(&self) -> bool {
        self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// The old path for a rename or copy.
    pub original_path: Option<String>,
    /// What changed in the index (staged).
    pub staged: Option<ChangeKind>,
    /// What changed in the working tree (not staged).
    pub unstaged: Option<ChangeKind>,
    /// The file is in a merge conflict.
    pub conflicted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
}

fn kind(c: char) -> Option<ChangeKind> {
    match c {
        'A' => Some(ChangeKind::Added),
        'M' => Some(ChangeKind::Modified),
        'D' => Some(ChangeKind::Deleted),
        'R' => Some(ChangeKind::Renamed),
        'C' => Some(ChangeKind::Copied),
        'T' => Some(ChangeKind::TypeChanged),
        _ => None, // '.' = unchanged
    }
}

/// Gets the field at position `index`, where the last field (the path) may contain spaces.
fn field(record: &str, fields: usize, index: usize) -> Result<&str> {
    record
        .splitn(fields, ' ')
        .nth(index)
        .ok_or_else(|| GitError::Parse(format!("status record too short: {record:?}")))
}

fn xy(record: &str) -> Result<(char, char)> {
    let mut chars = field(record, 3, 1)?.chars();
    match (chars.next(), chars.next()) {
        (Some(x), Some(y)) => Ok((x, y)),
        _ => Err(GitError::Parse(format!(
            "status record without XY: {record:?}"
        ))),
    }
}

pub(super) fn parse(out: &str) -> Result<Status> {
    let mut status = Status::default();
    let mut records = out.split('\0').filter(|r| !r.is_empty());

    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# ") {
            if let Some(head) = header.strip_prefix("branch.head ") {
                status.branch = (head != "(detached)").then(|| head.to_string());
            } else if let Some(id) = header.strip_prefix("branch.oid ") {
                status.head = (id != "(initial)").then(|| id.to_string());
            } else if let Some(up) = header.strip_prefix("branch.upstream ") {
                status.upstream = Some(up.to_string());
            } else if let Some(ab) = header.strip_prefix("branch.ab ") {
                let mut parts = ab.split(' ');
                let num = |p: Option<&str>, sign: char| -> Result<u32> {
                    p.and_then(|v| v.strip_prefix(sign))
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(|| GitError::Parse(format!("unreadable branch.ab: {ab:?}")))
                };
                status.ahead = num(parts.next(), '+')?;
                status.behind = num(parts.next(), '-')?;
            }
            continue;
        }

        let change = match record.as_bytes()[0] {
            b'1' => {
                let (x, y) = xy(record)?;
                Change {
                    path: field(record, 9, 8)?.to_string(),
                    original_path: None,
                    staged: kind(x),
                    unstaged: kind(y),
                    conflicted: false,
                }
            }
            b'2' => {
                let (x, y) = xy(record)?;
                // With -z the old path is in the next record.
                let original = records
                    .next()
                    .ok_or_else(|| GitError::Parse("rename without original path".into()))?;
                Change {
                    path: field(record, 10, 9)?.to_string(),
                    original_path: Some(original.to_string()),
                    staged: kind(x),
                    unstaged: kind(y),
                    conflicted: false,
                }
            }
            b'u' => Change {
                path: field(record, 11, 10)?.to_string(),
                original_path: None,
                staged: None,
                unstaged: None,
                conflicted: true,
            },
            b'?' => Change {
                path: field(record, 2, 1)?.to_string(),
                original_path: None,
                staged: None,
                unstaged: Some(ChangeKind::Untracked),
                conflicted: false,
            },
            b'!' => continue, // we do not show ignored files
            _ => {
                return Err(GitError::Parse(format!(
                    "unknown status record: {record:?}"
                )))
            }
        };
        status.changes.push(change);
    }
    Ok(status)
}

#[cfg(test)]
mod tests;
