//! Parser voor `git for-each-ref` over lokale en remote branches.

use super::{GitError, Result};

/// Velden gescheiden door het unit-separator-teken (0x1f), dat niet in refnamen kan voorkomen.
pub(super) const FORMAT: &str = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(HEAD)%1f%(committerdate:unix)%1f%(subject)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
}

/// Hoe een lokale branch staat ten opzichte van zijn upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tracking {
    /// Geen upstream ingesteld.
    None,
    /// De upstream is ingesteld, maar bestaat niet meer op de remote.
    Gone,
    /// Aantal commits vooruit en achter; (0, 0) betekent gelijk.
    Counts { ahead: u32, behind: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Korte naam: `main` of `origin/main`.
    pub name: String,
    pub kind: BranchKind,
    /// Commit waar de branch naar wijst.
    pub tip: String,
    pub upstream: Option<String>,
    pub tracking: Tracking,
    /// Dit is de uitgecheckte branch.
    pub is_head: bool,
    /// Tijdstip van de laatste commit (seconden sinds 1970).
    pub last_commit_time: i64,
    pub last_commit_subject: String,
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

pub(super) fn parse(out: &str) -> Result<Vec<Branch>> {
    let mut branches = Vec::new();
    for line in out.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.splitn(7, '\x1f').collect();
        if f.len() != 7 {
            return Err(GitError::Parse(format!(
                "incomplete branch record: {line:?}"
            )));
        }
        let (name, kind) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
            (n, BranchKind::Local)
        } else if let Some(n) = f[0].strip_prefix("refs/remotes/") {
            // origin/HEAD is een verwijzing naar de standaardbranch, geen eigen branch.
            if n.ends_with("/HEAD") {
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
            last_commit_subject: f[6].to_string(),
        });
    }
    Ok(branches)
}

#[cfg(test)]
mod tests;
