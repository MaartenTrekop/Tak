//! Parser for `git for-each-ref` over local and remote branches.

use super::{GitError, Result};

/// Fields separated by the unit separator character (0x1f), which cannot appear in ref names.
pub(super) const FORMAT: &str = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(HEAD)%1f%(committerdate:unix)%1f%(symref)%1f%(worktreepath)%1f%(subject)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
}

/// How a local branch relates to its upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tracking {
    /// No upstream configured.
    None,
    /// The upstream is configured, but no longer exists on the remote.
    Gone,
    /// Number of commits ahead and behind; (0, 0) means in sync.
    Counts { ahead: u32, behind: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Short name: `main` or `origin/main`.
    pub name: String,
    pub kind: BranchKind,
    /// Commit the branch points to.
    pub tip: String,
    pub upstream: Option<String>,
    pub tracking: Tracking,
    /// This is the checked-out branch.
    pub is_head: bool,
    /// Time of the last commit (seconds since 1970).
    pub last_commit_time: i64,
    pub last_commit_subject: String,
    /// The folder of another worktree that has this branch checked out. Moving the branch
    /// from here would leave that worktree with a state that no longer matches.
    pub worktree: Option<String>,
    /// A remote branch that is the default of its remote (`origin/HEAD` points to it).
    pub is_default: bool,
}

fn tracking(upstream: &str, track: &str) -> Result<Tracking> {
    if upstream.is_empty() {
        return Ok(Tracking::None);
    }
    if track == "gone" {
        return Ok(Tracking::Gone);
    }
    let (mut ahead, mut behind) = (0, 0);
    for part in track.split(", ").filter(|p| !p.is_empty()) {
        let bad = || GitError::Parse(format!("unreadable tracking info: {track:?}"));
        let (word, n) = part.split_once(' ').ok_or_else(bad)?;
        let n: u32 = n.parse().map_err(|_| bad())?;
        match word {
            "ahead" => ahead = n,
            "behind" => behind = n,
            _ => return Err(bad()),
        }
    }
    Ok(Tracking::Counts { ahead, behind })
}

/// Marks the default branch of every remote. A remote that does not say which one it is
/// (no `origin/HEAD`) is assumed to use `main` or `master`.
fn mark_defaults(branches: &mut [Branch], defaults: &[String]) {
    for b in branches.iter_mut().filter(|b| b.kind == BranchKind::Remote) {
        let Some((remote, name)) = b.name.split_once('/') else {
            continue;
        };
        let known = defaults
            .iter()
            .any(|d| d.split_once('/').is_some_and(|(r, _)| r == remote));
        b.is_default = if known {
            defaults.contains(&b.name)
        } else {
            matches!(name, "main" | "master")
        };
    }
}

pub(super) fn parse(out: &str) -> Result<Vec<Branch>> {
    let mut branches: Vec<Branch> = Vec::new();
    let mut defaults: Vec<String> = Vec::new();
    for line in out.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.splitn(9, '\x1f').collect();
        if f.len() != 9 {
            return Err(GitError::Parse(format!(
                "incomplete branch record: {line:?}"
            )));
        }
        let (name, kind) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
            (n, BranchKind::Local)
        } else if let Some(n) = f[0].strip_prefix("refs/remotes/") {
            // origin/HEAD points to the default branch, it is not a branch of its own.
            if n.ends_with("/HEAD") {
                defaults.extend(f[6].strip_prefix("refs/remotes/").map(String::from));
                continue;
            }
            (n, BranchKind::Remote)
        } else {
            continue;
        };
        branches.push(Branch {
            name: name.to_string(),
            kind,
            tip: f[1].to_string(),
            upstream: (!f[2].is_empty()).then(|| f[2].to_string()),
            tracking: tracking(f[2], f[3])?,
            is_head: f[4] == "*",
            last_commit_time: f[5].parse().unwrap_or(0),
            last_commit_subject: f[8].to_string(),
            worktree: (f[4] != "*" && !f[7].is_empty()).then(|| f[7].to_string()),
            is_default: false,
        });
    }
    mark_defaults(&mut branches, &defaults);
    Ok(branches)
}

#[cfg(test)]
mod tests;
